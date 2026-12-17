// Social surface: dashboard prefs, friendships, friend dashboards, synastry.
// All routes JWT-gated with the same tokens the TS server mints. Privacy by
// construction: birth data is read only to be computed on — every response
// carries scores, aspect names and interpretation text, never a birth row.
package httpapi

import (
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"net/http"
	"regexp"
	"strings"
	"time"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/ephem"
	"astradia/server-go/internal/push"
	"astradia/server-go/internal/store"
	"astradia/server-go/internal/synastry"
)

// Widget is the client-owned prefs shape. Server validates types and bounds,
// stores it opaque, and filters by Shared when a friend asks.
type Widget struct {
	ID     string `json:"id"`
	Type   string `json:"type"` // asset | personal-today | transits | kabbalah-basics | pnl
	Symbol string `json:"symbol,omitempty"`
	Shared bool   `json:"shared"`
}

// profileDoc is the MySpace-style profile: headline, blurbs, interests and a
// "profile frequency" (the app's stand-in for the profile song). Plain text
// only, length-capped; shown to accepted friends.
type profileDoc struct {
	Headline  string            `json:"headline,omitempty"`
	AboutMe   string            `json:"aboutMe,omitempty"`
	WhoToMeet string            `json:"whoToMeet,omitempty"`
	Interests map[string]string `json:"interests,omitempty"`
	Frequency string            `json:"frequency,omitempty"`
}

type prefsDoc struct {
	Widgets []Widget    `json:"widgets"`
	Profile *profileDoc `json:"profile,omitempty"`
	Top8    []string    `json:"top8,omitempty"`
}

var validWidgetTypes = map[string]bool{
	"asset": true, "personal-today": true, "transits": true, "kabbalah-basics": true,
	// pnl is deliberately never surfaced to friends — see the dashboard
	// handler, which filters shared widgets down to asset tiles.
	"pnl": true,
}

// widgetSymbolRe is what a widget's symbol may look like: the tickers the app
// offers, with room for the exchange's own forms ("xyz:XYZ100", "@107").
var widgetSymbolRe = regexp.MustCompile(`^[A-Za-z0-9:_@-]{1,16}$`)

// reservedWidgetSymbols are names every JavaScript object already answers to.
// The page that shows a friend's shared tiles looks things up by symbol, and
// one of these finds a built-in instead of nothing, which broke that page for
// whoever opened it.
//
// It is everything a plain object inherits that the pattern above would
// otherwise let through. The one inherited name missing here,
// propertyIsEnumerable, is longer than a symbol may be.
var reservedWidgetSymbols = map[string]bool{
	"constructor": true, "prototype": true, "__proto__": true,
	"toString": true, "valueOf": true, "hasOwnProperty": true,
	"toLocaleString": true, "isPrototypeOf": true,
	"__defineGetter__": true, "__defineSetter__": true,
	"__lookupGetter__": true, "__lookupSetter__": true,
}

// validWidgetSymbol accepts a widget without a symbol (every tile that is not
// an asset has none) or one with a well-formed symbol that is not reserved.
func validWidgetSymbol(symbol string) bool {
	if symbol == "" {
		return true
	}
	return widgetSymbolRe.MatchString(symbol) && !reservedWidgetSymbols[symbol]
}

var validInterestKeys = map[string]bool{
	"general": true, "music": true, "movies": true, "books": true, "heroes": true,
}

func validProfile(p *profileDoc) bool {
	if p == nil {
		return true
	}
	if len(p.Headline) > 120 || len(p.AboutMe) > 2000 || len(p.WhoToMeet) > 1000 || len(p.Frequency) > 24 {
		return false
	}
	if len(p.Interests) > 5 {
		return false
	}
	for k, v := range p.Interests {
		if !validInterestKeys[k] || len(v) > 500 {
			return false
		}
	}
	return true
}

func allIn(ids []string, set map[string]bool) bool {
	for _, id := range ids {
		if !set[id] {
			return false
		}
	}
	return true
}

// acceptableTop8 decides what a prefs write may store as the caller's Top 8.
//
// Only accepted friends may be listed, because the list is resolved to nicks
// and avatars for everyone who views the profile. Two kinds of non-friend id
// can arrive, and they are not the same thing:
//
//   - an id that is not in the caller's stored list is being ADDED now. That
//     is refused (ok == false): nobody may put a stranger in their Top 8.
//   - an id that is already in the stored list was a friend when it was added
//     and is not one any more. That is DROPPED, not refused. The app sends the
//     whole prefs document on every save and offers no control to remove such
//     an entry (it only draws current friends), so refusing it would fail
//     every later save of widgets or profile text for that member.
//
// Either way nothing but a current accepted friend is ever written.
func acceptableTop8(requested []string, friends, stored map[string]bool) (kept []string, ok bool) {
	kept = make([]string, 0, len(requested))
	for _, id := range requested {
		switch {
		case friends[id]:
			kept = append(kept, id)
		case stored[id]:
			// former friend: drop
		default:
			return nil, false
		}
	}
	return kept, true
}

// RegisterSocial mounts everything under group (expected: /api/social with
// auth.RequireUser() already applied).
//
// tell is who lets a member know, on their phone, that a friend asked,
// accepted or wrote; nil when the service runs without notifications.
func RegisterSocial(g *gin.RouterGroup, st *store.Store, tell Announcer) {
	registerSafety(g, st)
	registerPush(g, st)
	// ── prefs ──────────────────────────────────────────────────────────────
	g.GET("/prefs", func(c *gin.Context) {
		raw, err := st.DashboardPrefs(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "prefs read failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "prefs": raw})
	})

	g.PUT("/prefs", func(c *gin.Context) {
		var doc prefsDoc
		if err := BindJSON(c, &doc); err != nil || len(doc.Widgets) > 24 {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid prefs")
			return
		}
		for _, w := range doc.Widgets {
			if !validWidgetTypes[w.Type] || len(w.ID) > 64 || !validWidgetSymbol(w.Symbol) {
				WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid widget")
				return
			}
		}
		if !validProfile(doc.Profile) || len(doc.Top8) > 8 {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid profile")
			return
		}
		if profileObjectionable(doc.Profile) {
			WriteError(c, http.StatusBadRequest, contentNotAllowedCode, contentNotAllowedMessage)
			return
		}
		for _, id := range doc.Top8 {
			if len(id) > 64 {
				WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid profile")
				return
			}
		}
		if len(doc.Top8) > 0 {
			me := c.GetString("userId")
			friends, err := st.AcceptedFriendIDs(c.Request.Context(), me, doc.Top8)
			if err != nil {
				WriteError(c, http.StatusInternalServerError, "DB_ERROR", "prefs write failed")
				return
			}
			// The stored list is only needed to tell a former friend from a
			// stranger, so it is read only when some id is not a friend.
			stored := map[string]bool{}
			if !allIn(doc.Top8, friends) {
				raw, err := st.DashboardPrefs(c.Request.Context(), me)
				if err != nil {
					WriteError(c, http.StatusInternalServerError, "DB_ERROR", "prefs write failed")
					return
				}
				var prev prefsDoc
				_ = json.Unmarshal(raw, &prev)
				for _, id := range prev.Top8 {
					stored[id] = true
				}
			}
			kept, ok := acceptableTop8(doc.Top8, friends, stored)
			if !ok {
				WriteError(c, http.StatusBadRequest, "TOP8_NOT_FRIENDS", "top 8 may only list your accepted friends")
				return
			}
			doc.Top8 = kept
		}
		buf, _ := json.Marshal(doc)
		if err := st.SetDashboardPrefs(c.Request.Context(), c.GetString("userId"), buf); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "prefs write failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	// ── friendships ────────────────────────────────────────────────────────
	g.GET("/friends", func(c *gin.Context) {
		f, err := st.ListFriendships(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "friends read failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "friends": f})
	})

	g.POST("/friends/request", func(c *gin.Context) {
		// By nick only. A nick is the public handle the app shows: the one a
		// member chose, or the default "seeker-xxxx" form for members who
		// never chose one. An email is NOT accepted. Resolving one told the
		// sender, through their own outgoing list, whether that address has
		// an account here and which nick belongs to it.
		var body struct {
			Nick  string  `json:"nick"`
			Email *string `json:"email"`
		}
		if err := BindJSON(c, &body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "nick required")
			return
		}
		nick := strings.TrimSpace(body.Nick)
		// An email is refused wherever it is put: in the old `email` field, or
		// typed where the nick goes ("@" can never be part of a nick). This
		// depends on the request alone, never on which accounts exist.
		if (body.Email != nil && strings.TrimSpace(*body.Email) != "") || strings.Contains(nick, "@") {
			WriteError(c, http.StatusBadRequest, "EMAIL_NOT_SUPPORTED", "friend requests go by nick — an email address cannot be used")
			return
		}
		if nick == "" {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "nick required")
			return
		}
		// A member who already has as many requests waiting as one may have
		// is told so. Without this the request was dropped and answered
		// "sent". It is decided here, before anyone is looked up and from the
		// caller's own count alone, so the answer is the same whoever was
		// asked for — a member who exists, a nick nobody has, someone already
		// asked — and gives nothing away about them. Requests that were
		// declined are on the caller's list as waiting and count like the
		// rest, so it says nothing about declines either.
		full, err := st.SentFriendRequestsFull(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "request failed")
			return
		}
		if full {
			WriteError(c, http.StatusTooManyRequests, "TOO_MANY_REQUESTS_WAITING", tooManyRequestsWaitingMessage)
			return
		}
		target, err := st.UserByNick(c.Request.Context(), nick)
		if errors.Is(err, store.ErrNoSuchUser) {
			// Nobody can be reached by this nick: no member has it, or it is
			// a default handle several members share. The member is told, so
			// a typo is not taken for a request on its way. Whether a nick is
			// in use is no secret: choosing it answers NICK_TAKEN.
			WriteError(c, http.StatusNotFound, "NO_SUCH_NICK", "no member can be found by that nick")
			return
		}
		if err != nil {
			// The lookup itself failed. Nothing was sent, so do not say so.
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "request failed")
			return
		}
		result, err := st.CreateFriendRequest(c.Request.Context(), c.GetString("userId"), target.ID)
		if err == store.ErrSelfFriend {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "that would be you")
			return
		}
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "request failed")
			return
		}
		// Always "sent", whatever the store did with it: a new request, one
		// that already existed, or one it dropped because one of the two has
		// blocked the other. A distinct answer would tell a member they are
		// blocked. That includes a request the store dropped because others
		// from this member took the last room while this one was on its way;
		// the check above is what tells a member at the limit.
		//
		// Only a request that really went out reaches the other member's
		// phone: not one that already stood, and not one a block dropped.
		if result == "created" {
			announce(tell, push.FriendRequest, c.GetString("userId"), target.ID)
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "result": "sent"})
	})

	g.POST("/friends/respond", func(c *gin.Context) {
		// accept is a pointer so that leaving it out is an error. As a plain
		// bool a missing field read as false and silently DECLINED.
		var body struct {
			RequestID string `json:"requestId" binding:"required"`
			Accept    *bool  `json:"accept" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "requestId and accept required")
			return
		}
		requester, err := st.AnswerFriendRequest(c.Request.Context(), body.RequestID, c.GetString("userId"), *body.Accept)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "respond failed")
			return
		}
		// A decline is never told: to its sender the request is still waiting.
		if requester != "" && *body.Accept {
			announce(tell, push.FriendAccepted, c.GetString("userId"), requester)
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": requester != ""})
	})

	g.DELETE("/friends/:id", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		// ?request=<requestId> cancels that one request the caller sent, and
		// only while it is still a request. Without it this route ends
		// whatever is between the two, a friendship included, which is not
		// what "Cancel" beside a sent request may do: the other member can
		// have accepted since the list was read. Naming the parameter at all
		// selects this path, so an empty or mistaken id cancels nothing
		// rather than falling through to the removal below.
		if requestID, named := c.GetQuery("request"); named {
			ok, err := st.WithdrawFriendRequest(c.Request.Context(), me, other, requestID)
			if err != nil {
				WriteError(c, http.StatusInternalServerError, "DB_ERROR", "cancel failed")
				return
			}
			WriteJSON(c, http.StatusOK, gin.H{"success": ok})
			return
		}
		ok, err := st.RemoveFriend(c.Request.Context(), me, other)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "remove failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": ok})
	})

	// ── friend dashboard (shared widgets only, computed server-side) ───────
	g.GET("/friends/:id/dashboard", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		// The friendship check and everything this page shows of the friend's
		// own row, in one statement; Top 8 is the only other read. Every
		// part is read or the page fails: a part that could not be read is
		// never sent as a part that is empty.
		friend, err := st.FriendProfile(c.Request.Context(), me, other)
		if errors.Is(err, store.ErrNotFriends) {
			WriteError(c, http.StatusForbidden, "NOT_FRIENDS", "not friends")
			return
		}
		if err != nil {
			writeUnavailable(c)
			return
		}
		var doc prefsDoc
		_ = json.Unmarshal(friend.Prefs, &doc) // a stored document that does not parse shares nothing
		shared := make([]gin.H, 0, len(doc.Widgets))
		var personal *gin.H

		for _, w := range doc.Widgets {
			if !w.Shared {
				continue
			}
			// The PnL tile is never listed, whatever its stored flag says: a
			// friend sees a member's PnL only as the figures that member
			// published on purpose (shared_pnl, below), never as a tile.
			if w.Type == "pnl" {
				continue
			}
			// A symbol that could not be saved today is not sent either: the
			// stored document may be older than the rule.
			if !validWidgetSymbol(w.Symbol) {
				continue
			}
			entry := gin.H{"id": w.ID, "type": w.Type, "symbol": w.Symbol}
			// The reading is computed once, from the birth data already read,
			// however many widgets share it.
			if sharesDayReading(w.Type) && personal == nil && friend.Birth != nil {
				reading := dayReading(ephem.Longitudes(friend.Birth.UTC), ephem.Longitudes(clock()))
				personal = &reading
			}
			shared = append(shared, entry)
		}

		// Their self-published status, if any (freshness judged client-side
		// against its date — the sharer's local day).
		var status json.RawMessage
		if len(friend.Status) > 0 && string(friend.Status) != "null" {
			status = friend.Status
		}
		// Their PnL, only when they chose to show it to friends.
		var pnl json.RawMessage
		if len(friend.Pnl) > 0 && string(friend.Pnl) != "null" {
			pnl = friend.Pnl
		}
		// Another member's picture: absent when over the cap (only its owner
		// still gets an oversized one, from GET /avatar).
		var avatar any
		if friend.Avatar != "" {
			avatar = friend.Avatar
		}

		// MySpace layer: the friend's profile blurbs and their Top 8, resolved
		// to display rows (the owner curates the list; text is length-capped
		// on write and rendered as plain text). The stored ids are filtered
		// here, on read, down to the owner's accepted friends: whatever the
		// stored document says, nobody else's nick or avatar is resolved.
		var profile *profileDoc
		top8 := []store.FriendEntry{}
		if doc.Profile != nil {
			profile = doc.Profile
		}
		if len(doc.Top8) > 0 {
			ids := doc.Top8
			if len(ids) > 8 {
				ids = ids[:8]
			}
			rows, err := st.UsersBrief(c.Request.Context(), other, ids)
			if err != nil {
				writeUnavailable(c)
				return
			}
			top8 = rows
		}

		WriteJSON(c, http.StatusOK, gin.H{
			"success": true,
			"nick":    friend.Nick,
			"widgets": shared,
			"today":   personal, // nil when nothing personal is shared
			"status":  status,   // nil when the friend shares no status
			"pnl":     pnl,      // nil when the friend does not show their PnL
			"avatar":  avatar,   // nil when the friend has no picture
			"profile": profile,  // nil when unset
			"top8":    top8,
		})
	})

	// ── unread marks ───────────────────────────────────────────────────────
	g.GET("/unread", func(c *gin.Context) {
		u, err := st.UnreadCounts(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			writeUnavailable(c)
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "unread": u})
	})

	g.POST("/seen", func(c *gin.Context) {
		var body struct {
			Scope string `json:"scope"`
		}
		// No body at all is "all", as before; a body with anything but a
		// scope is refused.
		if err := BindJSON(c, &body); err != nil && !errors.Is(err, io.EOF) {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid body")
			return
		}
		if body.Scope == "" {
			body.Scope = "all"
		}
		if err := st.MarkSeen(c.Request.Context(), c.GetString("userId"), body.Scope); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "unknown scope")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	// ── profile wall (friends write; owner or author deletes) ──────────────
	g.GET("/wall", func(c *gin.Context) {
		page, err := st.Wall(c.Request.Context(), c.GetString("userId"), 50)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "wall read failed")
			return
		}
		WriteJSON(c, http.StatusOK, wallReply(c, page))
	})

	g.GET("/friends/:id/wall", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		if !requireFriends(c, st, me, other) {
			return
		}
		page, err := st.Wall(c.Request.Context(), other, 50)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "wall read failed")
			return
		}
		WriteJSON(c, http.StatusOK, wallReply(c, page))
	})

	g.POST("/friends/:id/wall", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		if !requireFriends(c, st, me, other) {
			return
		}
		var body struct {
			Body string `json:"body" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil || len(strings.TrimSpace(body.Body)) == 0 || len(body.Body) > 500 {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "comment must be 1-500 characters")
			return
		}
		if objectionable(body.Body) {
			WriteError(c, http.StatusBadRequest, contentNotAllowedCode, contentNotAllowedMessage)
			return
		}
		id, err := st.AddWallComment(c.Request.Context(), other, me, strings.TrimSpace(body.Body))
		switch {
		case errors.Is(err, store.ErrNotFriends):
			// The friendship ended between the check above and the write.
			WriteError(c, http.StatusForbidden, "NOT_FRIENDS", "not friends")
		case errors.Is(err, store.ErrWallTooFast):
			WriteError(c, http.StatusTooManyRequests, "WALL_RATE_LIMITED", "that is a lot of comments on one wall — try again in a while")
		case errors.Is(err, store.ErrWallFull):
			WriteError(c, http.StatusTooManyRequests, "WALL_FULL", "you have reached the number of comments one wall holds from you — delete some to write more")
		case err != nil:
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "wall write failed")
		default:
			announce(tell, push.WallComment, me, other)
			WriteJSON(c, http.StatusOK, gin.H{"success": true, "id": id})
		}
	})

	g.DELETE("/wall/:commentId", func(c *gin.Context) {
		ok, err := st.DeleteWallComment(c.Request.Context(), c.Param("commentId"), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "wall delete failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": ok})
	})

	// ── synastry (double consent: friendship + explicit mutual opt-in) ─────
	// State machine per pair: none → pending (one side asked) → accepted
	// (other side accepted, or asked back) | declined. Either side can revoke;
	// removing the friendship deletes the consent too. After a decline the
	// member who declined may ask in their own turn; the member who was
	// declined waits a week and is not shown the decline (see the store).
	g.POST("/friends/:id/synastry/request", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		if !requireFriends(c, st, me, other) {
			return
		}
		// The request names no options: an empty object, or no body, and
		// nothing else.
		var none struct{}
		if err := BindJSON(c, &none); err != nil && !errors.Is(err, io.EOF) {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid body")
			return
		}
		res, err := st.RequestSynastry(c.Request.Context(), me, other)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "synastry request failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "result": res})
	})

	g.POST("/friends/:id/synastry/respond", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		if !requireFriends(c, st, me, other) {
			return
		}
		// Pointer for the same reason as /friends/respond: a missing field
		// must be a 400, not a decline of someone's consent request.
		var body struct {
			Accept *bool `json:"accept" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "accept required")
			return
		}
		ok, err := st.RespondSynastry(c.Request.Context(), me, other, *body.Accept)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "synastry respond failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": ok})
	})

	g.DELETE("/friends/:id/synastry", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		ok, err := st.RevokeSynastry(c.Request.Context(), me, other)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "synastry revoke failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": ok})
	})

	g.GET("/friends/:id/synastry", func(c *gin.Context) {
		me, other := c.GetString("userId"), c.Param("id")
		// Friendship, consent, both charts and the nick in one statement.
		pair, err := st.SynastryPair(c.Request.Context(), me, other)
		if err != nil {
			writeUnavailable(c)
			return
		}
		if !pair.Friends {
			WriteError(c, http.StatusForbidden, "NOT_FRIENDS", "not friends")
			return
		}
		if pair.Consent.Status != "accepted" {
			// A decline must not be detectable by the declined requester: to
			// them the request reads as still waiting, and as no request once
			// they have cancelled it. Only the member who declined is told
			// "declined". The store decides what each side is shown.
			status, requestedBy := "none", ""
			switch pair.Consent.SeenBy(me) {
			case "pending-out":
				status, requestedBy = "pending", "you"
			case "pending-in":
				status, requestedBy = "pending", "them"
			case "declined":
				status, requestedBy = "declined", "them"
			}
			WriteJSON(c, http.StatusForbidden, gin.H{
				"success": false,
				"error":   "synastry needs both of you to accept first",
				"code":    "SYNASTRY_NOT_GRANTED",
				"consent": gin.H{"status": status, "requestedBy": requestedBy},
			})
			return
		}
		if !haveBothCharts(c, pair) {
			return
		}
		res := synastry.Compare(
			ephem.Longitudes(pair.Mine.UTC),
			ephem.Longitudes(pair.Theirs.UTC),
			ephem.Longitudes(clock()),
		)
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "with": pair.Nick, "synastry": res})
	})

	// ── shared status (self-published daily calendar score) ────────────────
	g.GET("/status", func(c *gin.Context) {
		raw, err := st.SharedStatus(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "status read failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "status": raw})
	})

	g.PUT("/status", func(c *gin.Context) {
		var body statusDoc
		if err := BindJSON(c, &body); err != nil || !validStatus(&body) {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid status")
			return
		}
		body.UpdatedAt = time.Now().UTC().Format(time.RFC3339)
		buf, _ := json.Marshal(body)
		if err := st.SetSharedStatus(c.Request.Context(), c.GetString("userId"), buf); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "status write failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	g.DELETE("/status", func(c *gin.Context) {
		if err := st.SetSharedStatus(c.Request.Context(), c.GetString("userId"), nil); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "status clear failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	// ── shared PnL (published by its owner, read by friends) ──────────────
	g.GET("/pnl", func(c *gin.Context) {
		raw, err := st.SharedPnl(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "pnl read failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "pnl": raw})
	})

	g.PUT("/pnl", func(c *gin.Context) {
		var body pnlDoc
		if err := BindJSON(c, &body); err != nil || !validPnl(&body) {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid pnl")
			return
		}
		body.UpdatedAt = time.Now().UTC().Format(time.RFC3339)
		buf, _ := json.Marshal(body)
		if err := st.SetSharedPnl(c.Request.Context(), c.GetString("userId"), buf); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "pnl write failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	g.DELETE("/pnl", func(c *gin.Context) {
		if err := st.SetSharedPnl(c.Request.Context(), c.GetString("userId"), nil); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "pnl clear failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	// ── nick (public display name; emails never appear in social payloads) ─
	g.GET("/nick", func(c *gin.Context) {
		raw, display, err := st.Nick(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "nick read failed")
			return
		}
		var out any
		if raw != "" {
			out = raw
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "nick": out, "display": display})
	})

	g.PUT("/nick", func(c *gin.Context) {
		var body struct {
			Nick string `json:"nick" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil || !validNick(body.Nick) {
			message := "3-24 letters, numbers, dots, dashes or underscores"
			if reservedNick(body.Nick) {
				message = `nicks starting with "seeker-" are reserved`
			}
			WriteError(c, http.StatusBadRequest, "BAD_NICK", message)
			return
		}
		if objectionable(body.Nick) {
			WriteError(c, http.StatusBadRequest, contentNotAllowedCode, contentNotAllowedMessage)
			return
		}
		if err := st.SetNick(c.Request.Context(), c.GetString("userId"), body.Nick); err != nil {
			if err == store.ErrNickTaken {
				WriteError(c, http.StatusConflict, "NICK_TAKEN", "that nick is taken")
				return
			}
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "nick write failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	// ── avatar (small profile picture; any graphic within bounds) ──────────
	g.GET("/avatar", func(c *gin.Context) {
		url, err := st.Avatar(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "avatar read failed")
			return
		}
		var out any
		if url != "" {
			out = url
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true, "avatar": out})
	})

	g.PUT("/avatar", func(c *gin.Context) {
		var body struct {
			Image string `json:"image" binding:"required"`
		}
		// A picture within the cap is ~44KB of data-URL text, far inside the
		// global body limit, so this route needs no limit of its own. A body
		// that runs into the global limit can only be a picture that is too
		// large, and is answered as one.
		if err := BindJSON(c, &body); err != nil {
			var tooLarge *http.MaxBytesError
			if errors.As(err, &tooLarge) {
				WriteError(c, http.StatusBadRequest, "AVATAR_TOO_LARGE", avatarTooLargeMessage)
				return
			}
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "image required (data URL)")
			return
		}
		raw, mime, err := decodeAvatar(body.Image)
		if errors.Is(err, errAvatarTooLarge) {
			WriteError(c, http.StatusBadRequest, "AVATAR_TOO_LARGE", avatarTooLargeMessage)
			return
		}
		if err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_IMAGE", "must be a png, jpeg, webp or gif data URL")
			return
		}
		if err := st.SetAvatar(c.Request.Context(), c.GetString("userId"), raw, mime); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "avatar write failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})

	g.DELETE("/avatar", func(c *gin.Context) {
		if err := st.ClearAvatar(c.Request.Context(), c.GetString("userId")); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "avatar clear failed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})
}

var (
	errBadAvatar      = errors.New("avatar: not an accepted image")
	errAvatarTooLarge = errors.New("avatar: larger than store.MaxAvatarBytes")
)

var tooManyRequestsWaitingMessage = fmt.Sprintf("You have %d friend requests waiting. Cancel some to send more.", store.MaxSentFriendRequests)

var avatarTooLargeMessage = fmt.Sprintf("picture must be %dKB or smaller — resize it and try again", store.MaxAvatarBytes/1024)

var avatarMimes = map[string]bool{"image/png": true, "image/jpeg": true, "image/webp": true, "image/gif": true}

// decodeAvatar validates a data URL: allowed mime, at most store.MaxAvatarBytes
// decoded, and magic bytes matching the declared type — the stored mime is
// re-emitted verbatim in data URLs, so it must never be attacker-chosen free
// text. The kind of picture is judged before its size, so an unsupported type
// is reported as such rather than as "too large".
func decodeAvatar(dataURL string) ([]byte, string, error) {
	const prefix = "data:"
	i := strings.Index(dataURL, ";base64,")
	if !strings.HasPrefix(dataURL, prefix) || i < 0 {
		return nil, "", errBadAvatar
	}
	mime := dataURL[len(prefix):i]
	if !avatarMimes[mime] {
		return nil, "", errBadAvatar
	}
	b64 := dataURL[i+len(";base64,"):]
	raw, err := base64.StdEncoding.DecodeString(b64)
	if err != nil || len(raw) == 0 {
		return nil, "", errBadAvatar
	}
	if len(raw) > store.MaxAvatarBytes {
		return nil, "", errAvatarTooLarge
	}
	magicOK := false
	switch mime {
	case "image/png":
		magicOK = len(raw) > 8 && raw[0] == 0x89 && raw[1] == 'P' && raw[2] == 'N' && raw[3] == 'G'
	case "image/jpeg":
		magicOK = len(raw) > 3 && raw[0] == 0xFF && raw[1] == 0xD8 && raw[2] == 0xFF
	case "image/webp":
		magicOK = len(raw) > 12 && string(raw[0:4]) == "RIFF" && string(raw[8:12]) == "WEBP"
	case "image/gif":
		magicOK = len(raw) > 6 && (string(raw[0:6]) == "GIF87a" || string(raw[0:6]) == "GIF89a")
	}
	if !magicOK {
		return nil, "", errBadAvatar
	}
	return raw, mime, nil
}

// statusDoc is the self-published "share your status" blob: the user's own
// calendar score for today, in the focus they chose. Values come from the TS
// calendar engine client-side; the service only validates bounds and stores.
type statusDoc struct {
	Focus      string   `json:"focus"`            // daily | finances
	System     string   `json:"system,omitempty"` // western | vedic | kabbalah
	Score      int      `json:"score"`
	Label      string   `json:"label"`
	Date       string   `json:"date"` // YYYY-MM-DD, the sharer's local day
	Highlights []string `json:"highlights,omitempty"`
	UpdatedAt  string   `json:"updatedAt,omitempty"`
}

// pnlDoc is the self-published PnL: what the member's own page read from
// their trading account when they chose to show it to friends. The service
// only checks bounds and stores it; it never reads an account itself.
type pnlDoc struct {
	Open      float64 `json:"open"`     // unrealized, on open positions, USD
	Realized  float64 `json:"realized"` // closed in the last 90 days, net of fees, USD
	Trades    int     `json:"trades"`   // positions closed in those 90 days
	UpdatedAt string  `json:"updatedAt,omitempty"`
}

// A billion dollars either way is past any account this app runs; a number
// beyond it is a broken client, not a result.
const maxPnl = 1e9

func validPnl(d *pnlDoc) bool {
	for _, v := range []float64{d.Open, d.Realized} {
		if math.IsNaN(v) || math.Abs(v) > maxPnl {
			return false
		}
	}
	return d.Trades >= 0 && d.Trades <= 1_000_000
}

var validSystems = map[string]bool{"western": true, "vedic": true, "kabbalah": true}

func validStatus(d *statusDoc) bool {
	if d.Focus != "daily" && d.Focus != "finances" {
		return false
	}
	if d.System != "" && !validSystems[d.System] {
		return false
	}
	if d.Score < -100 || d.Score > 100 {
		return false
	}
	if d.Label == "" || len(d.Label) > 48 || len(d.Date) != 10 {
		return false
	}
	if len(d.Highlights) > 4 {
		return false
	}
	for _, h := range d.Highlights {
		if len(h) > 160 {
			return false
		}
	}
	return true
}

// clock is the time the readings are computed for. Tests fix it.
var clock = time.Now

// The "today" card on a friend's dashboard: a compact daily read of their
// chart. Scores and text only.
//
// How the day is read is WITHHELD FROM THE PUBLIC SOURCE: the weights are
// shared with a market model that is not published. In this source every day
// reads as neutral, with no contacts named.
func dayReading(_, _ map[string]float64) gin.H {
	return gin.H{"score": 0, "label": "Neutral day", "highlights": []string{}}
}

var nickRe = regexp.MustCompile(`^[a-zA-Z0-9._-]{3,24}$`)

// reservedNickRe: a member without a nick is shown, and can be looked up, as
// "seeker-<last 4 of their id>". If that prefix could be chosen, anyone could
// take a nick-less member's handle: the exact-nick lookup wins, so the friend
// requests meant for that member would go to the impostor instead.
var reservedNickRe = regexp.MustCompile(`(?i)^seeker-`)

func reservedNick(n string) bool { return reservedNickRe.MatchString(n) }

// validNick: well-formed and not in the reserved "seeker-" namespace. Applies
// to nicks being set now; it does not touch nicks already stored.
func validNick(n string) bool { return nickRe.MatchString(n) && !reservedNick(n) }

// sharesDayReading reports whether sharing a widget of this type shares the
// member's reading for the day. That reading names natal planets ("transiting
// Jupiter on natal Sun"), from which a chart can be narrowed down over time,
// so it goes to friends only with the widgets that are that reading. Sharing
// the Kabbalah tile shares the Kabbalah tile and nothing else.
func sharesDayReading(widgetType string) bool {
	return widgetType == "personal-today" || widgetType == "transits"
}

// wallReply is a page of a wall as a reply.
//
// Asked for with ?pictures=map, it carries each author's picture once, in
// "pictures" (author id -> data URL; an author without one is absent), and
// the comments carry none. Without it, every comment carries its author's
// picture in "authorAvatar", exactly as before: that is the form installed
// apps read. A wall where one friend wrote most of the comments is about 40
// times smaller as a map.
func wallReply(c *gin.Context, page *store.WallPage) gin.H {
	if c.Query("pictures") == "map" {
		return gin.H{"success": true, "comments": page.Comments, "pictures": page.Pictures}
	}
	return gin.H{"success": true, "comments": page.Inline()}
}

// requireFriends lets the request go on only when me and other are accepted
// friends. Otherwise it answers the request itself: 403 NOT_FRIENDS, or a 503
// when the friendship could not be checked.
func requireFriends(c *gin.Context, st *store.Store, me, other string) bool {
	friends, err := st.AreFriends(c.Request.Context(), me, other)
	if err != nil {
		writeUnavailable(c)
		return false
	}
	if !friends {
		WriteError(c, http.StatusForbidden, "NOT_FRIENDS", "not friends")
		return false
	}
	return true
}

// haveBothCharts answers the request itself, and returns false, unless both
// members of a granted pair have saved birth data.
func haveBothCharts(c *gin.Context, pair *store.SynastryPair) bool {
	switch {
	case pair.Mine == nil:
		WriteError(c, http.StatusBadRequest, "NO_BIRTH_DATA", "you have no birth data saved")
	case pair.Theirs == nil:
		WriteError(c, http.StatusBadRequest, "FRIEND_NO_BIRTH_DATA", "your friend has no birth data saved")
	default:
		return true
	}
	return false
}
