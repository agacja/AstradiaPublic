package httpapi

// Blocking, reporting and the word filter: what the App Store asks of any app
// in which people see what others wrote.

import (
	"errors"
	"log"
	"net/http"
	"strings"
	"unicode"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/store"
)

// contentNotAllowed is the code and the wording of a refusal by the filter.
const (
	contentNotAllowedCode    = "CONTENT_NOT_ALLOWED"
	contentNotAllowedMessage = "that wording is not allowed on Astradia"
)

// objectionableWords are slurs against people for who they are. Text that
// holds one is not stored where others read it: a wall comment, a nick, the
// words of a profile. This is the filter the App Store asks for; reports and
// blocks deal with the rest, and the people who run Astradia with reports.
// Whole words only, after common letter swaps are undone, so that an
// ordinary word with one inside it is never caught. Only words that are a
// slur wherever they are written: "retard" is "late" in French and "fag" a
// school subject in Danish and Norwegian, so neither is here.
var objectionableWords = map[string]bool{
	"nigger": true, "nigga": true, "faggot": true, "kike": true,
	"chink": true, "spic": true, "spick": true, "wetback": true, "gook": true,
	"tranny": true, "trannie": true, "raghead": true,
	"towelhead": true, "beaner": true, "paki": true,
}

// letterSwaps undoes the digits and signs that stand in for letters.
var letterSwaps = strings.NewReplacer(
	"0", "o", "1", "i", "3", "e", "4", "a", "5", "s", "7", "t", "@", "a", "$", "s",
)

// objectionable reports whether any of texts holds one of objectionableWords.
func objectionable(texts ...string) bool {
	for _, text := range texts {
		folded := letterSwaps.Replace(strings.ToLower(text))
		for _, word := range strings.FieldsFunc(folded, func(r rune) bool { return !unicode.IsLetter(r) }) {
			word = squeezed(word)
			if objectionableWords[word] ||
				objectionableWords[strings.TrimSuffix(word, "s")] ||
				objectionableWords[strings.TrimSuffix(word, "es")] {
				return true
			}
		}
	}
	return false
}

// squeezed shortens every run of three or more of one letter to two, so a
// word drawn out ("niggggger") reads as it is spelt.
func squeezed(word string) string {
	var out []rune
	for _, r := range word {
		if n := len(out); n >= 2 && out[n-1] == r && out[n-2] == r {
			continue
		}
		out = append(out, r)
	}
	return string(out)
}

// profileObjectionable reports whether any words of a profile are.
func profileObjectionable(p *profileDoc) bool {
	if p == nil {
		return false
	}
	texts := []string{p.Headline, p.AboutMe, p.WhoToMeet, p.Frequency}
	for _, v := range p.Interests {
		texts = append(texts, v)
	}
	return objectionable(texts...)
}

// registerSafety mounts blocking and reporting under the social group.
func registerSafety(g *gin.RouterGroup, st *store.Store) {
	g.GET("/blocks", func(c *gin.Context) {
		blocked, err := st.Blocked(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "blocks read failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "blocked": blocked})
	})

	g.POST("/blocks", func(c *gin.Context) {
		var body struct {
			UserID string `json:"userId" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil || len(body.UserID) > 64 {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "userId required")
			return
		}
		err := st.Block(c.Request.Context(), c.GetString("userId"), body.UserID)
		switch {
		case errors.Is(err, store.ErrSelfFriend):
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "that would be you")
		case errors.Is(err, store.ErrNoSuchMember):
			WriteError(c, http.StatusNotFound, "NOT_FOUND", "no such member")
		case err != nil:
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "block failed")
		default:
			WriteJSON(c, http.StatusOK, gin.H{"success": true})
		}
	})

	g.DELETE("/blocks/:id", func(c *gin.Context) {
		ok, err := st.Unblock(c.Request.Context(), c.GetString("userId"), c.Param("id"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "unblock failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": ok})
	})

	g.POST("/reports", func(c *gin.Context) {
		var body struct {
			UserID    string `json:"userId" binding:"required"`
			CommentID string `json:"commentId"`
			Reason    string `json:"reason" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil || len(body.UserID) > 64 || len(body.CommentID) > 64 ||
			!store.ReportReasons[body.Reason] {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "userId and a reason required")
			return
		}
		id, err := st.Report(c.Request.Context(), c.GetString("userId"), body.UserID, body.Reason, body.CommentID)
		switch {
		case errors.Is(err, store.ErrSelfFriend):
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "that would be you")
		case errors.Is(err, store.ErrNoSuchMember):
			WriteError(c, http.StatusNotFound, "NOT_FOUND", "no such member")
		case errors.Is(err, store.ErrTooManyReports):
			WriteError(c, http.StatusTooManyRequests, "TOO_MANY_REPORTS", "that is as many reports as one member can send in a day")
		case err != nil:
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "report failed")
		default:
			// The one line the people who run Astradia watch for. The report
			// itself, the words included, stays in the database.
			log.Printf("social: report %s received (%s)", id, body.Reason)
			WriteJSON(c, http.StatusOK, gin.H{"success": true, "id": id})
		}
	})
}

// NotBanned is the gate in front of Friends: a member it is closed for can
// change nothing there. Every request that is not a read is answered 403
// SOCIAL_BANNED before anything is stored for them; a ban that cannot be read
// answers 503 and lets nobody through.
//
// Reads are not asked about, so a page costs no more round trips than it
// did. A ban ends every friendship the member had, and without one there is
// nothing of anyone else's for them to read; since asking for one is a
// change, they stay that way.
func NotBanned(st *store.Store) gin.HandlerFunc {
	return func(c *gin.Context) {
		if c.Request.Method == http.MethodGet || c.Request.Method == http.MethodHead {
			c.Next()
			return
		}
		banned, err := st.Banned(c.Request.Context(), c.GetString("userId"))
		switch {
		case err != nil:
			writeUnavailable(c)
			c.Abort()
		case banned:
			WriteError(c, http.StatusForbidden, "SOCIAL_BANNED", "Friends is closed for this account because it broke the rules.")
			c.Abort()
		default:
			c.Next()
		}
	}
}
