// Upcoming-day insights: which days ahead are worth acting on, for one person
// or for two.
//
// The engines already scored "today" for every user; this answers "when",
// which is the difference between a page someone visits and a thing that tells
// them something. Everything is computed from longitudes — no birth row is
// ever returned, same rule as the rest of the social surface.
package httpapi

import (
	"errors"
	"net/http"
	"strconv"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/dayscore"
	"astradia/server-go/internal/ephem"
	"astradia/server-go/internal/store"
)

func windowDays(c *gin.Context, def int) int {
	if q := c.Query("days"); q != "" {
		if n, err := strconv.Atoi(q); err == nil && n > 0 && n <= 90 {
			return n
		}
	}
	return def
}

// RegisterInsights mounts the personal alert surface on a JWT-gated group.
func RegisterInsights(g *gin.RouterGroup, st *store.Store) {
	// ── what is coming for me ──────────────────────────────────────────────
	g.GET("/insights/upcoming", func(c *gin.Context) {
		bm, err := st.BirthMoment(c.Request.Context(), c.GetString("userId"))
		if errors.Is(err, store.ErrNoBirthData) {
			WriteError(c, http.StatusBadRequest, "NO_BIRTH_DATA", "you have no birth data saved")
			return
		}
		if err != nil {
			writeUnavailable(c)
			return
		}
		days := windowDays(c, 21)
		natal := ephem.Longitudes(bm.UTC)
		all := dayscore.Range(natal, clock(), days)

		WriteJSON(c, http.StatusOK, gin.H{
			"success": true,
			"days":    days,
			"today":   all[0],
			"best":    dayscore.Best(all, 3),
			"worst":   dayscore.Worst(all, 2),
			"byArea": gin.H{
				"love":   dayscore.BestFor(all, "love", 2),
				"money":  dayscore.BestFor(all, "money", 2),
				"health": dayscore.BestFor(all, "health", 2),
			},
			"all": all,
		})
	})

	// ── the best days for the two of us ────────────────────────────────────
	// Same double-consent gate as synastry itself: friendship is not enough,
	// because this reads both birth charts.
	g.GET("/friends/:id/best-days", func(c *gin.Context) {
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
			WriteJSON(c, http.StatusForbidden, gin.H{
				"success": false,
				"error":   "shared days need the same mutual yes as synastry",
				"code":    "SYNASTRY_NOT_GRANTED",
			})
			return
		}
		if !haveBothCharts(c, pair) {
			return
		}
		bmA, bmB := pair.Mine, pair.Theirs

		days := windowDays(c, 21)
		// One instant for both, so the two windows are the same days even
		// when the request straddles midnight UTC.
		now := clock()
		mine := dayscore.Range(ephem.Longitudes(bmA.UTC), now, days)
		theirs := dayscore.Range(ephem.Longitudes(bmB.UTC), now, days)

		type shared struct {
			Date  string `json:"date"`
			Mine  int    `json:"mine"`
			Yours int    `json:"theirs"`
			// Both is the WEAKER of the two days, not the average: a day is
			// only good for the pair if it is good for the person having the
			// worse one. Averaging would let a great day for one of you hide a
			// hard day for the other.
			Both  int    `json:"both"`
			Label string `json:"label"`
		}
		rows := make([]shared, 0, len(mine))
		for i := range mine {
			if i >= len(theirs) {
				break
			}
			lo := mine[i].Score
			if theirs[i].Score < lo {
				lo = theirs[i].Score
			}
			rows = append(rows, shared{
				Date: mine[i].Date, Mine: mine[i].Score, Yours: theirs[i].Score,
				Both: lo, Label: dayscore.Label(lo),
			})
		}
		best := make([]shared, len(rows))
		copy(best, rows)
		for i := 1; i < len(best); i++ { // small n; insertion sort keeps it obvious
			for j := i; j > 0 && best[j].Both > best[j-1].Both; j-- {
				best[j], best[j-1] = best[j-1], best[j]
			}
		}
		if len(best) > 3 {
			best = best[:3]
		}
		WriteJSON(c, http.StatusOK, gin.H{
			"success": true, "with": pair.Nick, "days": days,
			"best": best, "all": rows,
		})
	})
}
