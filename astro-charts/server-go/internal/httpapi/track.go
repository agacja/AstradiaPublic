// Track record: what the bot and the user's own hands actually earned.
//
// Realized PnL is read from Hyperliquid's own fill history for the user's
// wallet — the exchange's record, not ours — and attributed by internal/track.
// The bot's decision log (bot_trades) rides along so a number can be read
// next to the reasoning that produced it.
package httpapi

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net/http"
	"runtime/debug"
	"strconv"
	"sync"
	"time"

	"github.com/gin-gonic/gin"
	"golang.org/x/sync/singleflight"

	"astradia/server-go/internal/hlinfo"
	"astradia/server-go/internal/store"
	"astradia/server-go/internal/track"
)

// Fills rarely change between page loads and the upstream is rate-limited, so
// a short per-address cache keeps a polling dashboard cheap.
type trackCacheEntry struct {
	at  time.Time
	rep *track.Report
	ttl time.Duration // how long it stands: trackTTL, or trackPartialTTL
}

const (
	trackTTL = 60 * time.Second
	// trackPartialTTL is how long a report stands when the read behind it was
	// cut short by the rate budget. It is partial, and says so; the next read
	// after this, with the budget refilled, can get the whole window.
	trackPartialTTL = 10 * time.Second
	// trackFetchTimeout bounds one shared read of a fill history, every page
	// of it. It sits inside the server's 30-second write deadline, so a caller
	// is answered before its connection is cut.
	trackFetchTimeout = 25 * time.Second
	// trackFailureHold is how long a failed read stands for its address and
	// window. A dashboard polls; without this, every poll during an upstream
	// outage or rate limit starts another multi-page read against it.
	trackFailureHold = 5 * time.Second
	// trackLimitHold is how long a failed read stands when the exchange said
	// this IP is over its rate limit, or this process's share of it is spent:
	// a minute, the window the exchange counts in.
	trackLimitHold = time.Minute
	// TrackRequestBudget bounds one request for a track record. It is longer
	// than other routes' budget because it may wait for a whole shared read
	// (trackFetchTimeout), and shorter than the server's write timeout, so
	// the member is answered before the connection is cut.
	TrackRequestBudget = trackFetchTimeout + 3*time.Second
)

// errUpstreamHeld answers a request made while a failed read still stands.
var errUpstreamHeld = errors.New("track record: upstream read failed a moment ago")

// trackReports answers "this address's record over this window" from the
// cache, or from ONE upstream read shared by everyone asking at that moment.
// Without the sharing, a dashboard that opens in several tabs, or retries
// while the first answer is still on its way, starts a multi-page read per
// request against an upstream that rate-limits by IP.
type trackReports struct {
	info       *hlinfo.Client
	origins    *track.Origins
	ttl        time.Duration
	partialTTL time.Duration
	timeout    time.Duration
	hold       time.Duration
	limitHold  time.Duration

	mu      sync.Mutex
	cache   map[string]trackCacheEntry
	failed  map[string]time.Time // key -> until when its failure stands
	flights singleflight.Group
}

func newTrackReports(info *hlinfo.Client, origins *track.Origins) *trackReports {
	return &trackReports{
		info:       info,
		origins:    origins,
		ttl:        trackTTL,
		partialTTL: trackPartialTTL,
		timeout:    trackFetchTimeout,
		hold:       trackFailureHold,
		limitHold:  trackLimitHold,
		cache:      map[string]trackCacheEntry{},
		failed:     map[string]time.Time{},
	}
}

// get returns the report for one address and window. It gives up when ctx
// ends, which fails only this caller: the read it was waiting on carries on
// for whoever else is waiting, and for the cache.
func (t *trackReports) get(ctx context.Context, addr string, days int) (*track.Report, error) {
	// The key is the whole identity of a read: fills are public data keyed by
	// address, and days comes from a fixed set, so two members can only share
	// an entry or a flight by having the same wallet.
	key := addr + ":" + strconv.Itoa(days)
	if rep, ok := t.cached(key); ok {
		return rep, nil
	}
	if t.held(key) {
		return nil, errUpstreamHeld
	}
	// DoChan, not Do: the read runs on a goroutine and a context of its own,
	// so the request that happened to start it can go away without failing
	// everyone who joined it.
	flight := t.flights.DoChan(key, func() (any, error) { return t.fetch(key, addr, days) })
	select {
	case res := <-flight:
		if res.Err != nil {
			return nil, res.Err
		}
		return res.Val.(*track.Report), nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

// fetch is the body of one flight. It belongs to no single request, so it is
// bounded by its own timeout rather than by a caller's context.
func (t *trackReports) fetch(key, addr string, days int) (rep *track.Report, err error) {
	// singleflight re-raises a panic from a shared call on a goroutine of its
	// own, out of reach of gin's recovery, which would take the whole service
	// down with it. Fail this flight instead.
	defer func() {
		if r := recover(); r != nil {
			log.Printf("track record: panic while building a report: %v\n%s", r, debug.Stack())
			rep, err = nil, fmt.Errorf("track record: panic: %v", r)
		}
	}()

	// A flight that landed between a caller's cache miss and its arrival here
	// has already stored the answer.
	if rep, ok := t.cached(key); ok {
		return rep, nil
	}

	ctx, cancel := context.WithTimeout(context.Background(), t.timeout)
	defer cancel()
	since := time.Now().AddDate(0, 0, -days).UnixMilli()
	fills, cut, err := t.info.UserFillsByTime(ctx, addr, since)
	if err != nil {
		// No report is stored. The failure itself stands briefly, so a
		// polling page does not turn an outage into a stream of reads; for
		// a minute when the rate limit is the cause.
		hold := t.hold
		if errors.Is(err, hlinfo.ErrRateLimited) || errors.Is(err, hlinfo.ErrBudgetSpent) {
			hold = t.limitHold
		}
		t.fail(key, hold)
		log.Printf("track record: upstream read failed: %s", hlinfo.Kind(err))
		return nil, err
	}
	rep = track.Build(fills, 25, t.origins)
	ttl := t.ttl
	switch cut {
	case hlinfo.CutAtPageCap:
		rep.Truncated = true
		log.Printf("track record: a %d-day fill history was longer than one read; the newest fills are not included", days)
	case hlinfo.CutByBudget:
		// Never kept as if it were the whole window: it says it is partial
		// and stands only briefly, so the next read can get further.
		rep.Truncated = true
		ttl = t.partialTTL
		log.Printf("track record: a %d-day read was cut short by the rate budget; the newest fills are not included", days)
	}
	t.store(key, rep, ttl)
	return rep, nil
}

// held reports whether a failed read for key still stands.
func (t *trackReports) held(key string) bool {
	t.mu.Lock()
	defer t.mu.Unlock()
	until, ok := t.failed[key]
	return ok && time.Now().Before(until)
}

func (t *trackReports) fail(key string, hold time.Duration) {
	if hold <= 0 {
		return
	}
	now := time.Now()
	t.mu.Lock()
	defer t.mu.Unlock()
	for k, until := range t.failed {
		if !now.Before(until) {
			delete(t.failed, k)
		}
	}
	t.failed[key] = now.Add(hold)
}

func (t *trackReports) cached(key string) (*track.Report, bool) {
	t.mu.Lock()
	defer t.mu.Unlock()
	hit, ok := t.cache[key]
	if !ok || time.Since(hit.at) >= hit.ttl {
		return nil, false
	}
	return hit.rep, true
}

func (t *trackReports) store(key string, rep *track.Report, ttl time.Duration) {
	now := time.Now()
	t.mu.Lock()
	defer t.mu.Unlock()
	// Drop anything stale before inserting; the map is otherwise unbounded in
	// a long-lived process.
	for k, v := range t.cache {
		if now.Sub(v.at) > v.ttl {
			delete(t.cache, k)
		}
	}
	t.cache[key] = trackCacheEntry{at: now, rep: rep, ttl: ttl}
}

// RegisterTrack mounts the track record under a JWT-gated group, each
// request bounded by TrackRequestBudget.
func RegisterTrack(g *gin.RouterGroup, st *store.Store) {
	registerTrack(g, st, newTrackReports(hlinfo.New(), track.OriginsFromEnv()), TrackRequestBudget)
}

// registerTrack is RegisterTrack with the fill reads and the budget given, so
// tests can stand in for the exchange.
func registerTrack(g *gin.RouterGroup, st *store.Store, reports *trackReports, budget time.Duration) {
	g.GET("/track-record", Deadline(budget), func(c *gin.Context) {
		userID := c.GetString("userId")

		// A fixed set of windows, not an arbitrary integer: each distinct
		// value is a separate cache entry AND a separate multi-page fetch
		// upstream, so a free-form parameter is a fan-out lever.
		days := 90
		switch c.Query("days") {
		case "30":
			days = 30
		case "365":
			days = 365
		case "", "90":
			days = 90
		default:
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "days must be 30, 90 or 365")
			return
		}

		addr, err := st.TradingAddress(c.Request.Context(), userID)
		if err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "lookup failed")
			return
		}
		if addr == "" {
			// Not an error: plenty of subscribers never connect a wallet.
			WriteJSON(c, http.StatusOK, gin.H{
				"success": true, "hasWallet": false, "days": days,
				"report": nil, "botLog": []store.BotTradeRow{},
			})
			return
		}

		rep, err := reports.get(c.Request.Context(), addr, days)
		if err != nil {
			WriteError(c, http.StatusBadGateway, "HL_UNAVAILABLE", "could not read your fill history from Hyperliquid")
			return
		}

		botLog, err := st.RecentBotTrades(c.Request.Context(), userID, 25)
		if err != nil {
			botLog = []store.BotTradeRow{} // the log is a bonus, not the answer
		}

		WriteJSON(c, http.StatusOK, gin.H{
			"success":   true,
			"hasWallet": true,
			"days":      days,
			"report":    rep,
			"botLog":    botLog,
		})
	})
}
