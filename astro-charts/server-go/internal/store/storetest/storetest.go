// Package storetest gives database-backed tests a private, disposable copy of
// the schema the service runs against. It is imported by tests only.
//
// Each call creates a randomly named schema on the database named by
// PLATFORM_TEST_DATABASE_URL, builds a minimal `users` table (the columns this
// service reads; the Rust API owns the real one) and applies the embedded
// migrations on top, exactly as they ship. The schema is dropped when the test
// ends. Nothing outside that schema is read or written, and the database must
// be a loopback one on a port other than 5432, so a developer's own Postgres
// can never be the target by accident.
package storetest

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"io/fs"
	"net/url"
	"os"
	"regexp"
	"sort"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"

	"astradia/server-go/migrations"
)

// baseUsers is the part of the platform's `users` table this service touches,
// with the column types of the platform schema. Columns the migrations add
// (hl_key_cipher, dashboard_prefs, avatar, nick, ...) are deliberately absent.
// So is the retired TEXT key column that hl_key_cipher replaced: this service
// no longer names it, and every test here runs without it.
const baseUsers = `
CREATE TABLE users (
  id VARCHAR(64) PRIMARY KEY,
  email VARCHAR(255) UNIQUE NOT NULL,
  alchemy_id VARCHAR(255),
  wallet_address VARCHAR(255),
  trading_bot_enabled BOOLEAN DEFAULT false,
  bot_enabled_coins TEXT[] DEFAULT ARRAY['BTC'],
  birth_date VARCHAR(10),
  birth_time VARCHAR(5),
  birth_latitude DECIMAL(10, 7),
  birth_longitude DECIMAL(10, 7),
  birth_timezone_offset INTEGER,
  ignore_personal_luck BOOLEAN DEFAULT false,
  privy_agent_address VARCHAR(255),
  privy_agent_registered BOOLEAN DEFAULT false
);`

// Schema returns a DSN whose connections see only a fresh schema, and a pool
// on that schema for arranging fixtures. The test is skipped when no
// disposable database is configured.
func Schema(t *testing.T) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	return schema(t, true)
}

func schema(t *testing.T, migrated bool) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	raw := os.Getenv("PLATFORM_TEST_DATABASE_URL")
	if raw == "" {
		t.Skip("requires a disposable local PostgreSQL database (PLATFORM_TEST_DATABASE_URL)")
	}
	u, err := url.Parse(raw)
	if err != nil || u.Hostname() != "127.0.0.1" || u.Port() == "" || u.Port() == "5432" {
		t.Fatal("test database must use loopback and a nonstandard port")
	}

	suffix := make([]byte, 6)
	if _, err := rand.Read(suffix); err != nil {
		t.Fatal(err)
	}
	// Hex only, so the name is safe to place in DDL without quoting.
	schema := "storetest_" + hex.EncodeToString(suffix)

	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()

	admin, err := pgxpool.New(ctx, raw)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := admin.Exec(ctx, "CREATE SCHEMA "+schema); err != nil {
		admin.Close()
		t.Fatal(err)
	}
	t.Cleanup(func() {
		ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
		defer cancel()
		if _, err := admin.Exec(ctx, "DROP SCHEMA "+schema+" CASCADE"); err != nil {
			t.Errorf("storetest: drop %s: %v", schema, err)
		}
		admin.Close()
	})

	q := u.Query()
	q.Set("search_path", schema)
	u.RawQuery = q.Encode()
	dsn = u.String()

	cfg, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		t.Fatal(err)
	}
	cfg.MaxConns = 4
	pool, err = pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		t.Fatal(err)
	}
	// Registered after the schema drop, so it runs first: no connection of
	// this pool is still using the schema when it is dropped.
	t.Cleanup(pool.Close)

	if !migrated {
		if _, err := pool.Exec(ctx, baseUsers); err != nil {
			t.Fatalf("storetest: base users: %v", err)
		}
		return dsn, pool
	}
	build(ctx, t, pool)
	return dsn, pool
}

// BareSchema is Schema with the base users table only: no migration has run,
// for tests of the migration runner itself.
func BareSchema(t *testing.T) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	return schema(t, false)
}

// build creates the base users table and applies every migration, in order.
func build(ctx context.Context, t *testing.T, pool *pgxpool.Pool) {
	t.Helper()
	if _, err := pool.Exec(ctx, baseUsers); err != nil {
		t.Fatalf("storetest: base users: %v", err)
	}
	migrate(ctx, t, pool)
}

func migrate(ctx context.Context, t *testing.T, pool *pgxpool.Pool) {
	t.Helper()
	names, err := fs.Glob(migrations.FS, "*.up.sql")
	if err != nil {
		t.Fatal(err)
	}
	sort.Strings(names)
	for _, name := range names {
		sql, err := fs.ReadFile(migrations.FS, name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := pool.Exec(ctx, string(sql)); err != nil {
			t.Fatalf("storetest: %s: %v", name, err)
		}
	}
}

// CollatedSchema is Schema in a database of its own whose default collation
// is the ICU locale given ("en-US"), the way a managed server is usually set
// up, rather than the byte order a test server initialised with C has. The
// database is dropped when the test ends. The test is skipped when the server
// cannot create one (no ICU, or no right to create databases).
func CollatedSchema(t *testing.T, icuLocale string) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	if !localeRe.MatchString(icuLocale) {
		t.Fatalf("storetest: not a locale name: %q", icuLocale)
	}
	return database(t, "LOCALE_PROVIDER icu ICU_LOCALE '"+icuLocale+"' LOCALE 'C'", true)
}

// Database is Schema in a database of its own, for tests that must not be
// affected by other packages' tests running at the same time: an index built
// CONCURRENTLY waits for every older transaction in its database. migrated
// false leaves the base users table only, as BareSchema does.
func Database(t *testing.T, migrated bool) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	return database(t, "LOCALE 'C'", migrated)
}

func database(t *testing.T, options string, migrated bool) (dsn string, pool *pgxpool.Pool) {
	t.Helper()
	raw := os.Getenv("PLATFORM_TEST_DATABASE_URL")
	if raw == "" {
		t.Skip("requires a disposable local PostgreSQL database (PLATFORM_TEST_DATABASE_URL)")
	}
	u, err := url.Parse(raw)
	if err != nil || u.Hostname() != "127.0.0.1" || u.Port() == "" || u.Port() == "5432" {
		t.Fatal("test database must use loopback and a nonstandard port")
	}
	suffix := make([]byte, 6)
	if _, err := rand.Read(suffix); err != nil {
		t.Fatal(err)
	}
	name := "storetest_" + hex.EncodeToString(suffix)

	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	admin, err := pgxpool.New(ctx, raw)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := admin.Exec(ctx, "CREATE DATABASE "+name+" TEMPLATE template0 ENCODING 'UTF8' "+options); err != nil {
		admin.Close()
		t.Skipf("storetest: cannot create a database (%s): %v", options, err)
	}
	t.Cleanup(func() {
		ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
		defer cancel()
		if _, err := admin.Exec(ctx, "DROP DATABASE "+name+" WITH (FORCE)"); err != nil {
			t.Errorf("storetest: drop database %s: %v", name, err)
		}
		admin.Close()
	})

	u.Path = "/" + name
	dsn = u.String()
	cfg, err := pgxpool.ParseConfig(dsn)
	if err != nil {
		t.Fatal(err)
	}
	cfg.MaxConns = 4
	pool, err = pgxpool.NewWithConfig(ctx, cfg)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(pool.Close)
	if !migrated {
		if _, err := pool.Exec(ctx, baseUsers); err != nil {
			t.Fatalf("storetest: base users: %v", err)
		}
		return dsn, pool
	}
	build(ctx, t, pool)
	return dsn, pool
}

var localeRe = regexp.MustCompile(`^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$`)

// AddUsers inserts bare accounts with the given ids.
func AddUsers(t *testing.T, pool *pgxpool.Pool, ids ...string) {
	t.Helper()
	for _, id := range ids {
		if _, err := pool.Exec(context.Background(),
			`INSERT INTO users (id, email) VALUES ($1, $2)`, id, strings.ToLower(id)+"@example.test"); err != nil {
			t.Fatalf("storetest: add user %s: %v", id, err)
		}
	}
}

// Befriend records a friendship edge from requester to addressee in the given
// status ("accepted", "pending" or "declined").
func Befriend(t *testing.T, pool *pgxpool.Pool, requester, addressee, status string) {
	t.Helper()
	if _, err := pool.Exec(context.Background(),
		`INSERT INTO friendships (id, requester_id, addressee_id, status) VALUES ($1, $2, $3, $4)`,
		"fr_"+requester+"_"+addressee, requester, addressee, status); err != nil {
		t.Fatalf("storetest: befriend %s→%s: %v", requester, addressee, err)
	}
}

// botTrades is the bot's decision log exactly as the platform schema defines
// it (server-rust/schema/legacy.sql), with its indexes. The Rust worker writes
// it in the format store.RecordTrade writes.
const botTrades = `
CREATE TABLE bot_trades (
  id SERIAL PRIMARY KEY,
  user_id VARCHAR(64) NOT NULL,
  coin VARCHAR(20) NOT NULL,
  action VARCHAR(20) NOT NULL,
  side VARCHAR(10) NOT NULL,
  size DECIMAL(20, 10),
  price DECIMAL(20, 2),
  leverage INTEGER DEFAULT 1,
  status VARCHAR(20) NOT NULL,
  error TEXT,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_bot_trades_user ON bot_trades(user_id);
CREATE INDEX idx_bot_trades_created ON bot_trades(created_at);
CREATE INDEX idx_bot_trades_user_created ON bot_trades(user_id, created_at DESC);`

// BotTrades adds the bot_trades table to a schema from Schema.
func BotTrades(t *testing.T, pool *pgxpool.Pool) {
	t.Helper()
	if _, err := pool.Exec(context.Background(), botTrades); err != nil {
		t.Fatalf("storetest: bot_trades: %v", err)
	}
}
