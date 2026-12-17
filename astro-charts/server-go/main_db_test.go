package main

import (
	"bytes"
	"context"
	"log"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/golang-jwt/jwt/v5"
	"github.com/jackc/pgx/v5"

	"astradia/server-go/internal/auth"
	"astradia/server-go/internal/httpapi"
	"astradia/server-go/internal/store"
	"astradia/server-go/internal/store/storetest"
)

func TestServerTimeoutsOutlastTheProxyAndTheBudgets(t *testing.T) {
	srv := newServer(":0", http.NotFoundHandler())
	// The Rust proxy (reqwest) keeps an idle pooled connection 90 s; this
	// side must keep it open longer, or the proxy can send a request down a
	// connection that is being closed.
	if srv.IdleTimeout <= 90*time.Second {
		t.Fatalf("IdleTimeout %v is not longer than the proxy's 90 s", srv.IdleTimeout)
	}
	for name, budget := range map[string]time.Duration{"request": requestBudget, "track record": httpapi.TrackRequestBudget} {
		if srv.WriteTimeout <= budget {
			t.Fatalf("WriteTimeout %v would cut a %s request answered at its budget %v", srv.WriteTimeout, name, budget)
		}
	}
	if srv.ReadHeaderTimeout <= 0 || srv.ReadTimeout <= 0 {
		t.Fatal("read timeouts unset")
	}
}

// A database that stalls fails a request within its budget, on every group
// of routes, instead of holding it until the lock is gone (or the proxy in
// front gives up after 30 s).
func TestEveryRouteGroupIsBoundedByItsBudget(t *testing.T) {
	dsn, fx := storetest.Schema(t)
	ctx := context.Background()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)
	storetest.AddUsers(t, fx, "me")

	secret := strings.Repeat("k", 32)
	t.Setenv("JWT_SECRET", secret)
	t.Setenv("BOT_INTERNAL_SECRET", strings.Repeat("b", 32))
	token, err := jwt.NewWithClaims(jwt.SigningMethodHS256, auth.Claims{
		UserID:           "me",
		RegisteredClaims: jwt.RegisteredClaims{ExpiresAt: jwt.NewNumericDate(time.Now().Add(time.Hour))},
	}).SignedString([]byte(secret))
	if err != nil {
		t.Fatal(err)
	}
	const budget = 300 * time.Millisecond
	router := newRouter(st, budget, nil)

	// Hold every reader of users off until the test lets go.
	tx, err := fx.Begin(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := tx.Exec(ctx, `LOCK TABLE users IN ACCESS EXCLUSIVE MODE`); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = tx.Rollback(context.Background()) })

	for _, path := range []string{"/api/social/friends", "/api/social/prefs", "/api/me/bot", "/internal/active-traders"} {
		req := httptest.NewRequest(http.MethodGet, path, nil)
		req.Header.Set("Authorization", "Bearer "+token)
		req.Header.Set("x-bot-secret", strings.Repeat("b", 32))
		w := httptest.NewRecorder()
		start := time.Now()
		router.ServeHTTP(w, req)
		took := time.Since(start)
		if w.Code < 500 || took > budget+2*time.Second {
			t.Errorf("GET %s with the database stalled: %d after %v, want a 5xx soon after %v", path, w.Code, took, budget)
		}
	}
	// Once the database answers again, so do the routes.
	if err := tx.Rollback(ctx); err != nil {
		t.Fatal(err)
	}
	req := httptest.NewRequest(http.MethodGet, "/api/social/friends", nil)
	req.Header.Set("Authorization", "Bearer "+token)
	w := httptest.NewRecorder()
	router.ServeHTTP(w, req)
	if w.Code != http.StatusOK {
		t.Fatalf("after the stall: %d %s", w.Code, w.Body.String())
	}
}

// The bot data plane's one write takes the fields it declares and nothing
// else.
func TestTheTradeRecordRefusesUnexpectedFields(t *testing.T) {
	dsn, fx := storetest.Schema(t)
	storetest.BotTrades(t, fx)
	ctx := context.Background()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)
	secret := strings.Repeat("b", 32)
	t.Setenv("BOT_INTERNAL_SECRET", secret)
	router := newRouter(st, requestBudget, nil)
	post := func(body string) (int, string) {
		req := httptest.NewRequest(http.MethodPost, "/internal/trades", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		req.Header.Set("x-bot-secret", secret)
		w := httptest.NewRecorder()
		router.ServeHTTP(w, req)
		return w.Code, w.Body.String()
	}
	const today = `{"userId":"u1","coin":"BTC","action":"OPEN/INCREASE","side":"LONG","size":0.5,"price":65000,"leverage":3,"status":"executed","error":""}`
	if code, body := post(`{"unexpectedField":1,` + today[1:]); code != http.StatusBadRequest || !strings.Contains(body, `"BAD_REQUEST"`) || strings.Contains(body, "unexpectedField") {
		t.Fatalf("with an unexpected field: %d %s", code, body)
	}
	if code, body := post(today); code != http.StatusOK {
		t.Fatalf("today's body: %d %s", code, body)
	}
	var n int
	if err := fx.QueryRow(ctx, `SELECT COUNT(*) FROM bot_trades`).Scan(&n); err != nil || n != 1 {
		t.Fatalf("%d rows, %v", n, err)
	}
}

// Starting does not wait for the default-handle index. With a transaction
// holding an old snapshot open, which a CONCURRENTLY build has to wait for,
// the migrations finish at once and leave the schema at version 11, the
// health check answers throughout, and the build in the background gives up
// at its limit and logs a fixed code. Once the snapshot is gone the next
// attempt builds the index.
func TestAnOpenSnapshotHoldsUpNeitherTheStartNorTheHealthCheck(t *testing.T) {
	// A database of its own: the snapshot held open here would hold up the
	// index builds of other packages' tests running at the same time.
	dsn, fx := storetest.Database(t, false)
	ctx := context.Background()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)
	var logged bytes.Buffer
	log.SetOutput(&logged)
	t.Cleanup(func() { log.SetOutput(os.Stderr) })

	tx, err := fx.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = tx.Rollback(context.Background()) })
	// The snapshot alone, holding no lock on any table: the migrations of a
	// fresh schema need users itself, which a reader of it would hold up.
	if _, err := tx.Exec(ctx, `SELECT 1`); err != nil {
		t.Fatal(err)
	}

	start := time.Now()
	if err := st.Migrate(ctx); err != nil {
		t.Fatal(err)
	}
	if took := time.Since(start); took > 5*time.Second {
		t.Fatalf("migrations took %v behind an open snapshot", took)
	}
	var version int
	if err := fx.QueryRow(ctx, `SELECT version FROM schema_migrations`).Scan(&version); err != nil || version != 11 {
		t.Fatalf("schema version %d %v, want 11", version, err)
	}

	srv := httptest.NewServer(newRouter(st, requestBudget, nil))
	t.Cleanup(srv.Close)
	done := make(chan struct{})
	go func() {
		buildIndexes(ctx, st, store.IndexLimits{Lock: 2 * time.Second, Statement: 30 * time.Second}, nil)
		close(done)
	}()
	for i := 0; i < 4; i++ {
		asked := time.Now()
		resp, err := http.Get(srv.URL + "/healthz")
		if err != nil {
			t.Fatal(err)
		}
		_ = resp.Body.Close()
		if resp.StatusCode != http.StatusOK || time.Since(asked) > time.Second {
			t.Fatalf("health check during the build: %d after %v", resp.StatusCode, time.Since(asked))
		}
		time.Sleep(200 * time.Millisecond)
	}
	select {
	case <-done:
	case <-time.After(20 * time.Second):
		t.Fatal("the build did not give up at its limit")
	}
	out := logged.String()
	if !strings.Contains(out, "index idx_users_default_handle: not built (sqlstate_55P03)") &&
		!strings.Contains(out, "index idx_users_default_handle: not built (sqlstate_57014)") {
		t.Fatalf("log: %q", out)
	}
	if strings.Contains(out, "canceling") || strings.Contains(out, "timeout ") {
		t.Fatalf("the log carries the database's own text: %q", out)
	}

	if err := tx.Rollback(ctx); err != nil {
		t.Fatal(err)
	}
	logged.Reset()
	buildIndexes(ctx, st, store.DefaultIndexLimits, nil)
	if out := logged.String(); !strings.Contains(out, "index idx_users_default_handle: rebuilt") &&
		!strings.Contains(out, "index idx_users_default_handle: built") {
		t.Fatalf("log: %q", out)
	}
	var valid bool
	if err := fx.QueryRow(ctx, `SELECT indisvalid FROM pg_index WHERE indexrelid = to_regclass('idx_users_default_handle')`).Scan(&valid); err != nil || !valid {
		t.Fatalf("index valid %v %v", valid, err)
	}
	if err := fx.QueryRow(ctx, `SELECT version FROM schema_migrations`).Scan(&version); err != nil || version != 11 {
		t.Fatalf("schema version %d %v after the build, want 11", version, err)
	}
}
