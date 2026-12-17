// Astradia social and track-record service (Go), reached through the Rust API.
// It shares PostgreSQL and session verification with the native platform.
// Legacy internal data-plane routes remain authenticated; the live trading
// worker is the separate Rust service.
package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net"
	"net/http"
	"os"
	"os/signal"
	"runtime/debug"
	"syscall"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/joho/godotenv"
	"github.com/prometheus/client_golang/prometheus/promhttp"

	"astradia/server-go/internal/auth"
	"astradia/server-go/internal/httpapi"
	"astradia/server-go/internal/push"
	"astradia/server-go/internal/store"
)

var commit = os.Getenv("RAILWAY_GIT_COMMIT_SHA")

// minSharedSecretLen is the floor the Rust API enforces on the same
// JWT_SECRET and BOT_INTERNAL_SECRET values; a shorter one would already
// have stopped that service from booting.
const minSharedSecretLen = 32

// checkEnv returns the first problem with the security configuration. The
// message names the variable and never its value.
func checkEnv(getenv func(string) string) error {
	for _, required := range []string{"DATABASE_URL", "JWT_SECRET", "BOT_INTERNAL_SECRET", "OPERATOR_API_KEY"} {
		if getenv(required) == "" {
			return fmt.Errorf("%s is required — this service refuses to boot without its full security config", required)
		}
	}
	// JWT_SECRET is the same value the Rust API already refuses to start
	// without at this length, so enforcing it here cannot stop a deploy.
	if len(getenv("JWT_SECRET")) < minSharedSecretLen {
		return fmt.Errorf("JWT_SECRET must be at least %d characters", minSharedSecretLen)
	}
	return nil
}

// legacyColumnsUnused is what /version reports under "legacyColumns" from the
// first release of this service that no longer reads, writes or needs the
// retired TEXT key column of users. The Rust API looks for exactly this value
// before it drops that column, so a copy of this service that still runs
// older code holds the drop back. Do not change or remove it.
const legacyColumnsUnused = "unused"

// versionInfo is the body of GET /version.
func versionInfo() gin.H {
	return gin.H{"commit": commit, "service": "server-go", "legacyColumns": legacyColumnsUnused}
}

// weakBotSecret reports a bot secret that is set but short. It is a warning,
// not a boot failure: this service's value cannot be checked against the other
// services from here, and a crash loop would take the social features down.
func weakBotSecret(getenv func(string) string) bool {
	return len(getenv("BOT_INTERNAL_SECRET")) < minSharedSecretLen
}

func main() {
	_ = godotenv.Load() // .env is optional

	if err := checkEnv(os.Getenv); err != nil {
		log.Fatalf("FATAL: %v", err)
	}
	if weakBotSecret(os.Getenv) {
		log.Printf("WARNING: BOT_INTERNAL_SECRET is shorter than %d characters; replace it with a long random value", minSharedSecretLen)
	}
	if soft, ok := goMemoryLimit(os.Getenv, os.ReadFile); ok {
		debug.SetMemoryLimit(soft)
		log.Printf("memory: container limit read from cgroup; Go soft limit %d MiB", soft>>20)
	}

	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	st, err := store.Open(ctx, os.Getenv("DATABASE_URL"))
	cancel()
	if err != nil {
		log.Fatalf("FATAL: %v", err)
	}
	defer st.Close()

	if err := st.Migrate(context.Background()); err != nil {
		log.Fatalf("FATAL: migrate: %v", err)
	}

	gin.SetMode(gin.ReleaseMode)
	port := os.Getenv("PORT")
	if port == "" {
		port = "8090"
	}
	// Notifications to members' phones. Without a push key, or with one that
	// cannot be read, the service runs as before and tells nobody anything.
	background, stopBackground := context.WithCancel(context.Background())
	defer stopBackground()
	tell := notifier(background, st, os.Getenv)
	go clearUnusedDevices(background, st, 24*time.Hour)
	srv := newServer(":"+port, newRouter(st, requestBudget, tell))
	ln, err := net.Listen("tcp", srv.Addr)
	if err != nil {
		log.Fatalf("FATAL: %v", err)
	}
	go func() {
		log.Printf("server-go listening on :%s", port)
		if err := srv.Serve(ln); err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Fatalf("FATAL: %v", err)
		}
	}()

	// Only once the service answers: an index build can wait a long time
	// for other transactions, and nothing waits for it.
	indexes, stopIndexes := context.WithCancel(context.Background())
	defer stopIndexes()
	go buildIndexes(indexes, st, store.DefaultIndexLimits, indexRetries)

	stop := make(chan os.Signal, 1)
	signal.Notify(stop, syscall.SIGINT, syscall.SIGTERM)
	<-stop
	stopIndexes()
	stopBackground()
	shutdownCtx, cancelShutdown := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancelShutdown()
	_ = srv.Shutdown(shutdownCtx)
}

// indexRetries: an attempt at building an index that fails (most often
// because another transaction held it off too long) is tried again after
// each of these waits; after the last, the next start tries again.
var indexRetries = []time.Duration{5 * time.Minute, 30 * time.Minute}

// buildIndexes builds, in the background, the index this service adds to
// the database itself (see store.BuildDefaultHandleIndex), and logs each
// attempt's outcome as a fixed word or code.
func buildIndexes(ctx context.Context, st *store.Store, limits store.IndexLimits, retries []time.Duration) {
	for attempt := 0; ; attempt++ {
		outcome, err := st.BuildDefaultHandleIndex(ctx, limits)
		if err == nil {
			log.Printf("index idx_users_default_handle: %s", outcome)
			return
		}
		log.Printf("index idx_users_default_handle: not built (%s)", store.IndexFailure(err))
		if attempt == len(retries) {
			return
		}
		select {
		case <-ctx.Done():
			return
		case <-time.After(retries[attempt]):
		}
	}
}

// notifier starts sending notifications when the push key is configured
// (push.FromEnv), and is nil when it is not: a missing or unreadable key never
// stops the service.
func notifier(ctx context.Context, st *store.Store, getenv func(string) string) httpapi.Announcer {
	cfg, err := push.FromEnv(getenv)
	if err != nil {
		log.Printf("push: off (%v)", err)
		return nil
	}
	if cfg == nil {
		log.Printf("push: off (no key configured)")
		return nil
	}
	n := push.NewNotifier(st, push.NewClient(*cfg))
	go n.Run(ctx)
	log.Printf("push: on")
	return n
}

// clearUnusedDevices clears, at start and then once every period, the push
// addresses of installs the app has not been opened on for a long time
// (store.PushDeviceUnusedAfter). It logs counts and fixed words only.
func clearUnusedDevices(ctx context.Context, st *store.Store, every time.Duration) {
	ticker := time.NewTicker(every)
	defer ticker.Stop()
	for {
		cleared, err := st.PurgeUnusedPushDevices(ctx, store.PushDeviceUnusedAfter)
		switch {
		case ctx.Err() != nil:
			return
		case err != nil:
			log.Printf("push: unused addresses not cleared")
		case cleared > 0:
			log.Printf("push: %d unused addresses cleared", cleared)
		}
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
		}
	}
}

// requestBudget bounds the work of one request on every route but the track
// record (httpapi.TrackRequestBudget): measured requests take milliseconds,
// so this only ends requests a stalled database is holding.
const requestBudget = 10 * time.Second

// newRouter builds every route of the service. budget bounds each request
// except the track record, which has its own. tell is who notifies members'
// phones, or nil.
func newRouter(st *store.Store, budget time.Duration, tell httpapi.Announcer) *gin.Engine {
	r := gin.New()
	// Every route gets the same body cap the Rust proxy applies.
	r.Use(gin.Recovery(), httpapi.BodyLimit(httpapi.DefaultBodyLimit))

	r.GET("/healthz", func(c *gin.Context) { httpapi.WriteJSON(c, http.StatusOK, gin.H{"ok": true}) })
	r.GET("/version", func(c *gin.Context) {
		httpapi.WriteJSON(c, http.StatusOK, versionInfo())
	})
	// Prometheus scrape endpoint — operator-gated, the same way platform-go
	// admin-gates its /metrics.
	r.GET("/metrics", auth.RequireOperator(), gin.WrapH(promhttp.Handler()))

	// Bot data plane — bot service only.
	bot := r.Group("/internal", auth.RequireBot(), httpapi.Deadline(budget))
	{
		bot.GET("/active-traders", func(c *gin.Context) {
			traders, err := st.GetActiveTraders(c.Request.Context())
			if err != nil {
				httpapi.WriteError(c, http.StatusInternalServerError, "DB_ERROR", "query failed")
				return
			}
			// No key material in this payload, by type: ActiveTrader has none.
			httpapi.WriteJSON(c, http.StatusOK, gin.H{"success": true, "traders": traders})
		})
		bot.POST("/trades", func(c *gin.Context) {
			var t struct {
				UserID   string  `json:"userId" binding:"required"`
				Coin     string  `json:"coin" binding:"required"`
				Action   string  `json:"action" binding:"required"`
				Side     string  `json:"side"`
				Size     float64 `json:"size"`
				Price    float64 `json:"price"`
				Leverage int     `json:"leverage"`
				Status   string  `json:"status" binding:"required"`
				Error    string  `json:"error"`
			}
			if err := httpapi.BindJSON(c, &t); err != nil {
				httpapi.WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid body")
				return
			}
			if err := st.RecordTrade(c.Request.Context(), t.UserID, t.Coin, t.Action, t.Side, t.Size, t.Price, t.Leverage, t.Status, t.Error); err != nil {
				httpapi.WriteError(c, http.StatusInternalServerError, "DB_ERROR", "insert failed")
				return
			}
			httpapi.WriteJSON(c, http.StatusOK, gin.H{"success": true})
		})
	}

	// Social surface — dashboard prefs, friends, synastry. JWT-gated; reached
	// in production through the Rust API's same-origin /api/social proxy.
	// Replies are per member: each GET reply carries a strong ETag and
	// Cache-Control: private, no-cache, and a matching If-None-Match is
	// answered 304 (see httpapi.Revalidate).
	social := r.Group("/api/social", auth.RequireUser(), httpapi.Deadline(budget), httpapi.NotBanned(st), httpapi.Revalidate())
	httpapi.RegisterSocial(social, st, tell)
	httpapi.RegisterInsights(social, st)

	// User surface — same JWTs the Rust API mints. The track record bounds
	// its own requests (httpapi.TrackRequestBudget).
	user := r.Group("/api", auth.RequireUser())
	httpapi.RegisterTrack(user, st)
	user.GET("/me/bot", httpapi.Deadline(budget), func(c *gin.Context) {
		// The caller's own row only (WHERE id = caller). bot is nil, and
		// is written as JSON null, when the caller has no enabled bot.
		bot, err := st.ActiveTraderFor(c.Request.Context(), c.GetString("userId"))
		if err != nil {
			httpapi.WriteError(c, http.StatusInternalServerError, "DB_ERROR", "query failed")
			return
		}
		httpapi.WriteJSON(c, http.StatusOK, gin.H{"success": true, "bot": bot})
	})
	return r
}

// newServer is the HTTP server for the router, with every timeout set.
//
// IdleTimeout is longer than the Rust proxy keeps an idle pooled connection
// (reqwest's default, 90 s). The proxy then always drops an idle connection
// before this side closes it, and never sends a request down a connection
// that is being closed, which the member would see as a failed request.
// WriteTimeout is longer than the longest request budget, so a request that
// runs out its budget is still answered.
func newServer(addr string, h http.Handler) *http.Server {
	return &http.Server{
		Addr:              addr,
		Handler:           h,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       15 * time.Second,
		WriteTimeout:      30 * time.Second,
		IdleTimeout:       2 * time.Minute,
	}
}
