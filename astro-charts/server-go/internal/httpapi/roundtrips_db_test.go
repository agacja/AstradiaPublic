package httpapi

import (
	"context"
	"io"
	"net"
	"net/http"
	"net/url"
	"strings"
	"sync/atomic"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

// countingProxy relays the service's database connections and counts what
// the service sends. Once a connection has its statements prepared, pgx sends
// each statement in one write, so the count is the number of round trips.
type countingProxy struct {
	ln     net.Listener
	target string
	writes atomic.Int64
}

func newCountingProxy(t *testing.T, target string) *countingProxy {
	t.Helper()
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	p := &countingProxy{ln: ln, target: target}
	go func() {
		for {
			client, err := ln.Accept()
			if err != nil {
				return
			}
			go p.relay(client)
		}
	}()
	t.Cleanup(func() { _ = ln.Close() })
	return p
}

func (p *countingProxy) relay(client net.Conn) {
	server, err := net.Dial("tcp", p.target)
	if err != nil {
		_ = client.Close()
		return
	}
	go func() { _, _ = io.Copy(client, server); _ = client.Close() }()
	buf := make([]byte, 64<<10)
	for {
		n, err := client.Read(buf)
		if n > 0 {
			p.writes.Add(1)
			if _, werr := server.Write(buf[:n]); werr != nil {
				_ = client.Close()
				return
			}
		}
		if err != nil {
			_ = server.Close()
			return
		}
	}
}

// The number of database round trips one request costs. The pages that used
// to ask one question per round trip now ask them together: a friend's
// dashboard 7 → 2 (1 without a Top 8, however many widgets share the day's
// reading), unread counts 4 → 1, synastry and shared best days 5 → 1.
func TestSocialPagesTakeFewDatabaseRoundTrips(t *testing.T) {
	dsn, fx := storetest.Schema(t)
	u, err := url.Parse(dsn)
	if err != nil {
		t.Fatal(err)
	}
	proxy := newCountingProxy(t, u.Host)
	u.Host = proxy.ln.Addr().String()
	api := testAPIOn(t, u.String(), fx)

	storetest.AddUsers(t, fx, "me", "friend", "pal", "plain", "chartless")
	storetest.Befriend(t, fx, "me", "friend", "accepted")
	storetest.Befriend(t, fx, "friend", "pal", "accepted")
	storetest.Befriend(t, fx, "plain", "me", "accepted")
	storetest.Befriend(t, fx, "chartless", "me", "accepted")
	dayWidgets := make([]string, 24)
	for i := range dayWidgets {
		dayWidgets[i] = `{"id":"t` + string(rune('a'+i)) + `","type":"transits","shared":true}`
	}
	for _, sql := range []string{
		`UPDATE users SET birth_date = '1990-05-17', birth_time = '14:30', birth_timezone_offset = 2 WHERE id IN ('me', 'friend', 'plain')`,
		`UPDATE users SET dashboard_prefs = '{"widgets":[{"id":"p","type":"personal-today","shared":true},{"id":"b","type":"asset","symbol":"BTC","shared":true}],
		                                      "profile":{"headline":"hi"},"top8":["pal"]}',
		                  shared_status = '{"focus":"daily","score":5,"label":"Fine","date":"2026-11-24"}'
		 WHERE id = 'friend'`,
		`UPDATE users SET dashboard_prefs = '{"widgets":[{"id":"p","type":"personal-today","shared":true}]}' WHERE id = 'plain'`,
		`UPDATE users SET dashboard_prefs = '{"widgets":[` + strings.Join(dayWidgets, ",") + `]}' WHERE id = 'chartless'`,
		`INSERT INTO synastry_consents (id, user_lo, user_hi, requested_by, status) VALUES ('sy', 'friend', 'me', 'me', 'accepted')`,
		`INSERT INTO social_seen (user_id, friends_seen_at, wall_seen_at) VALUES ('me', NOW(), NOW())`,
	} {
		if _, err := fx.Exec(context.Background(), sql); err != nil {
			t.Fatal(err)
		}
	}

	for _, c := range []struct {
		path string
		want int64
	}{
		{"/friends/friend/dashboard", 2},
		{"/friends/plain/dashboard", 1},
		{"/friends/chartless/dashboard", 1},
		{"/unread", 1},
		{"/friends/friend/synastry", 1},
		{"/friends/friend/best-days", 1},
		{"/friends", 1},
		{"/wall", 1},
	} {
		// The fewest of a few tries: a connection that sat idle for over a
		// second is pinged first, which a slow machine can cause.
		best := int64(-1)
		for try := 0; try < 3 && best != c.want; try++ {
			for i := 0; i < 3; i++ { // statements prepared on the connection
				if code, reply := api.call("me", http.MethodGet, c.path, nil); code != http.StatusOK {
					t.Fatalf("GET %s: %d %v", c.path, code, reply["_raw"])
				}
			}
			before := proxy.writes.Load()
			api.call("me", http.MethodGet, c.path, nil)
			if n := proxy.writes.Load() - before; best < 0 || n < best {
				best = n
			}
		}
		if best != c.want {
			t.Errorf("GET %s: %d round trips, want %d", c.path, best, c.want)
		}
	}
}
