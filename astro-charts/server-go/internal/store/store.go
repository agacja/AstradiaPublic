// Package store owns Postgres. pgx with a connection pool, parameterized
// queries only, and a statement timeout at the pool level. This service
// holds no key that opens a secret column and never reads one: whether an
// account has a trading key is all it learns.
package store

import (
	"context"
	"errors"
	"fmt"
	"io/fs"
	"log"
	"net/url"
	"time"

	"github.com/golang-migrate/migrate/v4"
	migratepgx "github.com/golang-migrate/migrate/v4/database/pgx/v5"
	"github.com/golang-migrate/migrate/v4/source"
	"github.com/golang-migrate/migrate/v4/source/iofs"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"

	"astradia/server-go/migrations"
)

type Store struct {
	pool *pgxpool.Pool
	dsn  string
}

func Open(ctx context.Context, databaseURL string) (*Store, error) {
	cfg, err := poolConfig(databaseURL)
	if err != nil {
		return nil, err
	}

	pool, err := pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		return nil, err
	}
	if err := pool.Ping(ctx); err != nil {
		pool.Close()
		return nil, fmt.Errorf("store: ping: %w", err)
	}
	return &Store{pool: pool, dsn: databaseURL}, nil
}

// pingAfterIdle is how long a pooled connection may sit unused before it is
// pinged on its way out of the pool. pgx's own rule pings after one second,
// which costs most requests a round trip. A connection that dies within this
// window fails one query instead of being replaced unseen, and the pool then
// closes it.
const pingAfterIdle = 30 * time.Second

// poolConfig is the pool every Store uses.
func poolConfig(databaseURL string) (*pgxpool.Config, error) {
	cfg, err := pgxpool.ParseConfig(databaseURL)
	if err != nil {
		return nil, fmt.Errorf("store: parse DATABASE_URL: %w", err)
	}
	cfg.MaxConns = 15
	cfg.MinConns = 2
	cfg.MaxConnLifetime = 30 * time.Minute
	cfg.ConnConfig.RuntimeParams["statement_timeout"] = "15000"
	// A session left idle inside a transaction keeps its locks and its pool
	// connection; PostgreSQL ends it after a minute, as it does for the API.
	cfg.ConnConfig.RuntimeParams["idle_in_transaction_session_timeout"] = "60000"
	cfg.ConnConfig.RuntimeParams["application_name"] = "astradia-server-go"
	cfg.ShouldPing = func(_ context.Context, p pgxpool.ShouldPingParams) bool {
		return p.IdleDuration > pingAfterIdle
	}
	return cfg, nil
}

func (s *Store) Close() { s.pool.Close() }

// Migrate runs the embedded golang-migrate migrations (iofs source, pgx v5
// driver). Safe to run on every boot: an already-migrated DB is ErrNoChange,
// and the SQL itself uses IF NOT EXISTS so a column the TS server's own
// migration already added is tolerated too.
//
// A database whose recorded version is newer than this build's newest
// migration, and clean, was migrated by a newer release, so this build is the
// one being rolled back to. It starts without migrating and says so: refusing
// to start would make every rollback across a migration impossible. A newer
// version left dirty still stops the start, as does any dirty version.
func (s *Store) Migrate(_ context.Context) error {
	src, err := iofs.New(migrations.FS, ".")
	if err != nil {
		return fmt.Errorf("store: iofs new: %w", err)
	}
	newest, err := newestMigration(src)
	if err != nil {
		return fmt.Errorf("store: read migrations: %w", err)
	}
	migrateDSN, err := normalizeMigrationDSN(s.dsn)
	if err != nil {
		return err
	}
	m, err := migrate.NewWithSourceInstance("iofs", src, migrateDSN)
	if err != nil {
		return fmt.Errorf("store: migrate new: %w", err)
	}
	defer m.Close()
	_ = migratepgx.Postgres{} // anchor — keep driver linked
	if version, dirty, err := m.Version(); err == nil && !dirty && version > newest {
		log.Printf("store: the database schema is at version %d, newer than this build's %d; starting without migrating", version, newest)
		return nil
	}
	if err := m.Up(); err != nil && !errors.Is(err, migrate.ErrNoChange) {
		return fmt.Errorf("store: migrate up: %w", err)
	}
	return nil
}

// newestMigration is the highest version among the embedded migrations.
func newestMigration(src source.Driver) (uint, error) {
	version, err := src.First()
	if err != nil {
		return 0, err
	}
	for {
		next, err := src.Next(version)
		if errors.Is(err, fs.ErrNotExist) {
			return version, nil
		}
		if err != nil {
			return 0, err
		}
		version = next
	}
}

func normalizeMigrationDSN(dsn string) (string, error) {
	u, err := url.Parse(dsn)
	if err != nil {
		return "", fmt.Errorf("store: parse dsn: %w", err)
	}
	switch u.Scheme {
	case "postgres", "postgresql":
		u.Scheme = "pgx5"
		return u.String(), nil
	case "pgx5":
		return dsn, nil
	default:
		return "", fmt.Errorf("store: unsupported DSN scheme %q", u.Scheme)
	}
}

// ActiveTrader is what the bot needs to trade for a user. Note there is no
// key material here at all: the Go architecture keeps the trader in-process,
// so decrypted keys never cross a network boundary (the class of leak the
// TS /active-traders endpoint had by design).
type ActiveTrader struct {
	UserID           string   `json:"userId"`
	WalletAddress    string   `json:"walletAddress"`
	PrivyAgentWallet string   `json:"privyAgentAddress"`
	PrivyRegistered  bool     `json:"privyAgentRegistered"`
	Coins            []string `json:"coins"`
	IgnoreLuck       bool     `json:"ignorePersonalLuck"`
	// HasLegacyKey reports a stored trading key. The name is what the JSON
	// consumers already read; the key itself is in hl_key_cipher only.
	HasLegacyKey bool `json:"hasLegacyKey"`
}

// activeTraderColumns is the one column list both trader reads share, so the
// single-row read can never drift from the all-traders one. A compile-time
// constant: no request data is ever concatenated into SQL.
const activeTraderColumns = `id, COALESCE(wallet_address,''), COALESCE(privy_agent_address,''),
	       COALESCE(privy_agent_registered,false), COALESCE(bot_enabled_coins,'{}'),
	       COALESCE(ignore_personal_luck,false),
	       (hl_key_cipher IS NOT NULL)`

func (t *ActiveTrader) scanTargets() []any {
	return []any{&t.UserID, &t.WalletAddress, &t.PrivyAgentWallet,
		&t.PrivyRegistered, &t.Coins, &t.IgnoreLuck, &t.HasLegacyKey}
}

func (s *Store) GetActiveTraders(ctx context.Context) ([]ActiveTrader, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT `+activeTraderColumns+` FROM users WHERE trading_bot_enabled = true`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	var out []ActiveTrader
	for rows.Next() {
		var t ActiveTrader
		if err := rows.Scan(t.scanTargets()...); err != nil {
			return nil, err
		}
		out = append(out, t)
	}
	return out, rows.Err()
}

// ActiveTraderFor returns one member's own bot row, or nil when that member
// has no enabled bot. It reads exactly that row by primary key; the caller's
// "my bot" endpoint used to load every enabled trader to pick one out.
func (s *Store) ActiveTraderFor(ctx context.Context, userID string) (*ActiveTrader, error) {
	var t ActiveTrader
	err := s.pool.QueryRow(ctx,
		`SELECT `+activeTraderColumns+` FROM users WHERE id = $1 AND trading_bot_enabled = true`,
		userID).Scan(t.scanTargets()...)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return &t, nil
}

// RecordTrade appends to bot_trades (same table the TS bot writes).
func (s *Store) RecordTrade(ctx context.Context, userID, coin, action, side string, size, price float64, leverage int, status, errMsg string) error {
	_, err := s.pool.Exec(ctx, `
		INSERT INTO bot_trades (user_id, coin, action, side, size, price, leverage, status, error)
		VALUES ($1,$2,$3,$4,$5,$6,$7,$8,NULLIF($9,''))`,
		userID, coin, action, side, size, price, leverage, status, errMsg)
	return err
}

// ── track record ─────────────────────────────────────────────────────────────

// TradingAddress returns the master wallet that holds the user's Hyperliquid
// positions. The Privy agent wallet only signs; balances and fills live on the
// master, so that is the address a track record must be read against.
func (s *Store) TradingAddress(ctx context.Context, userID string) (string, error) {
	var addr string
	err := s.pool.QueryRow(ctx,
		`SELECT COALESCE(wallet_address,'') FROM users WHERE id = $1`, userID).Scan(&addr)
	return addr, err
}

// BotTradeRow is one decision the bot recorded — its own log, independent of
// what the exchange later filled.
type BotTradeRow struct {
	Coin      string  `json:"coin"`
	Action    string  `json:"action"`
	Side      string  `json:"side"`
	Size      float64 `json:"size"`
	Price     float64 `json:"price"`
	Leverage  int     `json:"leverage"`
	Status    string  `json:"status"`
	CreatedAt string  `json:"createdAt"`
}

// recentBotTradesSQL reads one member's newest decisions. The ORDER BY names
// the table's column: a bare created_at would name the reply's text column
// of the same name, which no index can supply, so every row the member has
// was read and sorted as text. Rows written in one transaction share their
// timestamp; the id puts them newest insert first, the same on every read.
const recentBotTradesSQL = `
		SELECT coin, action, COALESCE(side,''), COALESCE(size,0), COALESCE(price,0),
		       COALESCE(leverage,0), COALESCE(status,''), COALESCE(created_at::text,'')
		FROM bot_trades WHERE user_id = $1
		ORDER BY bot_trades.created_at DESC, bot_trades.id DESC LIMIT $2`

// RecentBotTrades reads back what the bot recorded, newest first. The rows
// are the ones RecordTrade writes, a format the Rust worker writes too.
func (s *Store) RecentBotTrades(ctx context.Context, userID string, limit int) ([]BotTradeRow, error) {
	if limit <= 0 || limit > 200 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, recentBotTradesSQL, userID, limit)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := []BotTradeRow{}
	for rows.Next() {
		var r BotTradeRow
		if err := rows.Scan(&r.Coin, &r.Action, &r.Side, &r.Size, &r.Price,
			&r.Leverage, &r.Status, &r.CreatedAt); err != nil {
			return nil, err
		}
		out = append(out, r)
	}
	return out, rows.Err()
}
