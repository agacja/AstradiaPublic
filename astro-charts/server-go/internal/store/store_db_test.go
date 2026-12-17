package store

import (
	"context"
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"astradia/server-go/internal/store/storetest"
)

// A value in the form the retired TEXT key column held. It is one of the
// vectors the Rust vault is tested against (server-rust/tests/fixtures/
// vault.json); no real secret is involved.
const testLegacyIV16 = "42424242424242424242424242424242:cc8237997139d3eaeaee6ba1c2b2e00f:1f0e4c28cf2818cfb11c6078e35ecd18463c7ced1e9a23"

// storeKey gives an account a trading key the way the Rust API does: bytes
// in hl_key_cipher. This service cannot open them and only sees that they
// are there.
func storeKey(t *testing.T, fx *pgxpool.Pool, userID string) {
	t.Helper()
	if _, err := fx.Exec(context.Background(), `UPDATE users SET hl_key_cipher = $1 WHERE id = $2`, []byte("sealed-by-the-rust-api"), userID); err != nil {
		t.Fatal(err)
	}
}

// retiredKeyColumn is the TEXT column hl_key_cipher replaced. The service no
// longer names it; the tests name it to prove that.
const retiredKeyColumn = "hyperliquid_api_key_encrypted"

// newTestStore opens the real Store (same pool settings as production) on a
// private schema. Skips when no disposable database is configured.
func newTestStore(t *testing.T) (*Store, *pgxpool.Pool) {
	t.Helper()
	dsn, fixtures := storetest.Schema(t)
	return openTestStore(t, dsn), fixtures
}

// openTestStore opens the real Store on a test database.
func openTestStore(t *testing.T, dsn string) *Store {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	s, err := Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(s.Close)
	return s
}

// The Store's sessions have the API's limits: a statement stops after 15 s and
// a transaction left idle ends after a minute. Checked on connections held at
// the same time, so each one is a different session.
func TestPoolSessionsHaveStatementAndIdleTransactionTimeouts(t *testing.T) {
	s, _ := newTestStore(t)
	ctx := context.Background()
	var conns []*pgxpool.Conn
	t.Cleanup(func() {
		for _, c := range conns {
			c.Release()
		}
	})
	for range 3 {
		c, err := s.pool.Acquire(ctx)
		if err != nil {
			t.Fatal(err)
		}
		conns = append(conns, c)
	}
	sessions := map[uint32]bool{}
	for _, c := range conns {
		var statement, idle string
		if err := c.QueryRow(ctx, `SELECT current_setting('statement_timeout'),
		                                  current_setting('idle_in_transaction_session_timeout')`).
			Scan(&statement, &idle); err != nil {
			t.Fatal(err)
		}
		if statement != "15s" || idle != "1min" {
			t.Fatalf("session timeouts = %q, %q; want 15s, 1min", statement, idle)
		}
		sessions[c.Conn().PgConn().PID()] = true
	}
	if len(sessions) != len(conns) {
		t.Fatalf("checked %d sessions, want %d", len(sessions), len(conns))
	}
}

// A connection is pinged on its way out of the pool only after half a minute
// unused, not after pgx's one second.
func TestPoolPingsOnlyConnectionsIdleForHalfAMinute(t *testing.T) {
	cfg, err := poolConfig("postgres://user@127.0.0.1:1/db")
	if err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	for idle, want := range map[time.Duration]bool{
		0:                                false,
		2 * time.Second:                  false,
		pingAfterIdle:                    false,
		pingAfterIdle + time.Millisecond: true,
		time.Hour:                        true,
	} {
		if got := cfg.ShouldPing(ctx, pgxpool.ShouldPingParams{IdleDuration: idle}); got != want {
			t.Errorf("idle %v: ping = %v, want %v", idle, got, want)
		}
	}
}

// hasColumn reports whether the test schema's users table has a column.
func hasColumn(t *testing.T, pool *pgxpool.Pool, column string) bool {
	t.Helper()
	var found bool
	if err := pool.QueryRow(context.Background(), `
		SELECT EXISTS (SELECT 1 FROM information_schema.columns
		               WHERE table_schema = current_schema() AND table_name = 'users' AND column_name = $1)`,
		column).Scan(&found); err != nil {
		t.Fatal(err)
	}
	return found
}

// The database as it is once the retired TEXT key column has been dropped:
// the trader reads work without it and report which accounts hold a key.
func TestTraderReadsWorkWithoutTheRetiredKeyColumn(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	if hasColumn(t, fx, retiredKeyColumn) {
		t.Fatal("the test schema must not have the retired key column")
	}
	storetest.AddUsers(t, fx, "keyed", "nokey")
	if _, err := fx.Exec(ctx, `UPDATE users SET trading_bot_enabled = true, wallet_address = '0xaaaa'`); err != nil {
		t.Fatal(err)
	}

	storeKey(t, fx, "keyed")

	keyed, err := s.ActiveTraderFor(ctx, "keyed")
	if err != nil || keyed == nil || !keyed.HasLegacyKey || keyed.WalletAddress != "0xaaaa" {
		t.Fatalf("account with a key: %+v %v", keyed, err)
	}
	nokey, err := s.ActiveTraderFor(ctx, "nokey")
	if err != nil || nokey == nil || nokey.HasLegacyKey {
		t.Fatalf("account without a key: %+v %v", nokey, err)
	}
	all, err := s.GetActiveTraders(ctx)
	if err != nil || len(all) != 2 {
		t.Fatalf("all traders: %d rows, %v", len(all), err)
	}
	for _, row := range all {
		if row.HasLegacyKey != (row.UserID == "keyed") {
			t.Fatalf("all traders: %+v", row)
		}
	}
}

// A database that still has the retired TEXT key column: a value in it is not
// a key, and a key stored the present way leaves it as it was.
func TestRetiredKeyColumnIsNotReadWhileItExists(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	if _, err := fx.Exec(ctx, `ALTER TABLE users ADD COLUMN `+retiredKeyColumn+` TEXT`); err != nil {
		t.Fatal(err)
	}
	storetest.AddUsers(t, fx, "stale")
	// A value the earlier code would have opened with this vault key.
	if _, err := fx.Exec(ctx,
		`UPDATE users SET trading_bot_enabled = true, `+retiredKeyColumn+` = $1 WHERE id = 'stale'`,
		testLegacyIV16); err != nil {
		t.Fatal(err)
	}
	retired := func() string {
		t.Helper()
		var value *string
		if err := fx.QueryRow(ctx, `SELECT `+retiredKeyColumn+` FROM users WHERE id = 'stale'`).Scan(&value); err != nil {
			t.Fatal(err)
		}
		if value == nil {
			return ""
		}
		return *value
	}

	trader, err := s.ActiveTraderFor(ctx, "stale")
	if err != nil || trader == nil || trader.HasLegacyKey {
		t.Fatalf("a value in the retired column counted as a key: %+v %v", trader, err)
	}

	storeKey(t, fx, "stale")
	trader, err = s.ActiveTraderFor(ctx, "stale")
	if err != nil || trader == nil || !trader.HasLegacyKey {
		t.Fatalf("stored key is not reported: %+v %v", trader, err)
	}
	if got := retired(); got != testLegacyIV16 {
		t.Fatalf("the retired column was changed to %q", got)
	}
}

// "My bot" reads the caller's own row and nobody else's.
func TestActiveTraderForReadsOnlyTheCallersRow(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "trader", "other", "off", "plain")
	for _, q := range []string{
		`UPDATE users SET trading_bot_enabled = true, wallet_address = '0xaaaa', privy_agent_address = '0xbbbb',
		        privy_agent_registered = true, bot_enabled_coins = ARRAY['BTC','ETH'], ignore_personal_luck = true
		 WHERE id = 'trader'`,
		`UPDATE users SET trading_bot_enabled = true, wallet_address = '0xcccc',
		        hl_key_cipher = '\x01020304' WHERE id = 'other'`,
		`UPDATE users SET trading_bot_enabled = false, wallet_address = '0xdddd' WHERE id = 'off'`,
	} {
		if _, err := fx.Exec(ctx, q); err != nil {
			t.Fatal(err)
		}
	}

	mine, err := s.ActiveTraderFor(ctx, "trader")
	if err != nil || mine == nil {
		t.Fatalf("own row: %+v %v", mine, err)
	}
	want := ActiveTrader{
		UserID: "trader", WalletAddress: "0xaaaa", PrivyAgentWallet: "0xbbbb", PrivyRegistered: true,
		Coins: []string{"BTC", "ETH"}, IgnoreLuck: true, HasLegacyKey: false,
	}
	if !reflect.DeepEqual(*mine, want) {
		t.Fatalf("own row: %+v, want %+v", *mine, want)
	}

	// Same content as the row the all-traders read returns for that member.
	all, err := s.GetActiveTraders(ctx)
	if err != nil || len(all) != 2 {
		t.Fatalf("all traders: %d rows, %v", len(all), err)
	}
	found := false
	for _, row := range all {
		if row.UserID == "trader" {
			found = reflect.DeepEqual(row, *mine)
		}
	}
	if !found {
		t.Fatal("single-row read differs from the all-traders read")
	}

	theirs, err := s.ActiveTraderFor(ctx, "other")
	if err != nil || theirs == nil || theirs.UserID != "other" || theirs.WalletAddress != "0xcccc" || !theirs.HasLegacyKey {
		t.Fatalf("other member's own read: %+v %v", theirs, err)
	}

	// No enabled bot → nil, which the handler writes as JSON null.
	for _, id := range []string{"off", "plain", "no-such-account", ""} {
		got, err := s.ActiveTraderFor(ctx, id)
		if err != nil || got != nil {
			t.Fatalf("%q: %+v %v", id, got, err)
		}
	}
	body, err := json.Marshal(map[string]any{"success": true, "bot": (*ActiveTrader)(nil)})
	if err != nil || string(body) != `{"bot":null,"success":true}` {
		t.Fatalf("nil bot marshals as %s (%v)", body, err)
	}
}

// The bot's decision log, written the way RecordTrade writes it (which is
// the format the Rust worker writes again), reads back newest first with
// every field the track record shows.
func TestRecentBotTradesReadsRowsWrittenTheRecordTradeWay(t *testing.T) {
	s, fx := newTestStore(t)
	storetest.BotTrades(t, fx)
	ctx := context.Background()
	record := func(user, coin, action, side string, size, price float64, leverage int, status, errMsg string) {
		t.Helper()
		if err := s.RecordTrade(ctx, user, coin, action, side, size, price, leverage, status, errMsg); err != nil {
			t.Fatal(err)
		}
	}
	record("trader", "BTC", "OPEN/INCREASE", "LONG", 0.0123456789, 65000.12, 3, "executed", "")
	record("trader", "ETH", "CLOSE", "SHORT", 1.5, 3000.5, 2, "failed", "not enough margin")
	record("trader", "SOL", "OPEN/INCREASE", "LONG", 20, 150, 1, "executed", "")
	record("someone-else", "DOGE", "OPEN/INCREASE", "LONG", 1000, 0.1, 1, "executed", "")
	// The first one is moved to the newest moment, after the other two, so
	// the order can only come from the timestamps, not from the order the
	// rows went in.
	if _, err := fx.Exec(ctx, `UPDATE bot_trades SET created_at = created_at + INTERVAL '1 hour' WHERE coin = 'BTC'`); err != nil {
		t.Fatal(err)
	}
	rows, err := s.RecentBotTrades(ctx, "trader", 25)
	if err != nil {
		t.Fatal(err)
	}
	var coins []string
	for _, r := range rows {
		coins = append(coins, r.Coin)
	}
	if got := fmt.Sprint(coins); got != "[BTC SOL ETH]" {
		t.Fatalf("order %s, want newest first [BTC SOL ETH]", got)
	}
	btc := rows[0]
	if btc.Action != "OPEN/INCREASE" || btc.Side != "LONG" || btc.Size != 0.0123456789 || btc.Price != 65000.12 ||
		btc.Leverage != 3 || btc.Status != "executed" || len(btc.CreatedAt) < len("2006-01-02 15:04:05") {
		t.Fatalf("fields read back wrong: %+v", btc)
	}
	if rows[2].Status != "failed" || rows[2].Price != 3000.5 {
		t.Fatalf("fields read back wrong: %+v", rows[2])
	}
	// The limit holds.
	if rows, err := s.RecentBotTrades(ctx, "trader", 2); err != nil || len(rows) != 2 || rows[0].Coin != "BTC" {
		t.Fatalf("limit 2: %v %v", rows, err)
	}
}

// Rows written in one transaction share their timestamp. They are listed
// newest insert first, the same way on every read.
func TestRecentBotTradesOrdersRowsOfOneMomentByInsertOrder(t *testing.T) {
	s, fx := newTestStore(t)
	storetest.BotTrades(t, fx)
	ctx := context.Background()
	tx, err := fx.Begin(ctx)
	if err != nil {
		t.Fatal(err)
	}
	for _, coin := range []string{"A", "B", "C", "D", "E"} {
		if _, err := tx.Exec(ctx, `
			INSERT INTO bot_trades (user_id, coin, action, side, size, price, leverage, status, error)
			VALUES ($1,$2,$3,$4,$5,$6,$7,$8,NULLIF($9,''))`,
			"trader", coin, "OPEN/INCREASE", "LONG", 1.0, 1.0, 1, "executed", ""); err != nil {
			t.Fatal(err)
		}
	}
	if err := tx.Commit(ctx); err != nil {
		t.Fatal(err)
	}
	for i := 0; i < 20; i++ {
		rows, err := s.RecentBotTrades(ctx, "trader", 25)
		if err != nil {
			t.Fatal(err)
		}
		var coins []string
		for _, r := range rows {
			coins = append(coins, r.Coin)
		}
		if got := fmt.Sprint(coins); got != "[E D C B A]" {
			t.Fatalf("read %d: %s, want [E D C B A]", i, got)
		}
	}
}

// The order is the one the (user_id, created_at DESC) index already holds:
// no sort of every row the member has. ORDER BY created_at used to name the
// text column of the reply, which no index can supply.
func TestRecentBotTradesTakesItsOrderFromTheIndex(t *testing.T) {
	_, fx := newTestStore(t)
	storetest.BotTrades(t, fx)
	ctx := context.Background()
	if _, err := fx.Exec(ctx, `
		INSERT INTO bot_trades (user_id, coin, action, side, size, price, status, created_at)
		SELECT 'u' || (i % 40), 'BTC', 'OPEN/INCREASE', 'LONG', 1, 1, 'executed', now() - i * interval '1 minute'
		FROM generate_series(1, 4000) i;
		ANALYZE bot_trades`); err != nil {
		t.Fatal(err)
	}
	tx, err := fx.Begin(ctx)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = tx.Rollback(ctx) }()
	rows, err := tx.Query(ctx, `EXPLAIN (COSTS OFF) `+recentBotTradesSQL, "u7", 25)
	if err != nil {
		t.Fatal(err)
	}
	var plan []string
	for rows.Next() {
		var line string
		if err := rows.Scan(&line); err != nil {
			t.Fatal(err)
		}
		plan = append(plan, line)
	}
	if err := rows.Err(); err != nil {
		t.Fatal(err)
	}
	text := strings.Join(plan, "\n")
	if !strings.Contains(text, "idx_bot_trades_user_created") || strings.Contains(text, "(created_at)::text") {
		t.Fatalf("the bot log is not read in index order:\n%s", text)
	}
}
