package httpapi

import (
	"context"
	"net/http"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

// A read that fails is not an answer. Before, a database error came back to
// the member as "you are not friends", "no consent", "everything is unread",
// "you have no birth data", or a dashboard with its parts missing. Now it is
// a 503 in the usual error shape, code DB_ERROR, and the member can try again.

func (a *testAPI) wantUnavailable(user, method, path string, body any) {
	a.t.Helper()
	code, reply := a.call(user, method, path, body)
	if code != http.StatusServiceUnavailable || reply["code"] != "DB_ERROR" {
		a.t.Errorf("%s %s with a failing database: %d %v, want 503 DB_ERROR", method, path, code, reply["_raw"])
	}
}

// break_ runs DDL on the test schema that makes some reads fail.
func (a *testAPI) break_(ddl string) {
	a.t.Helper()
	if _, err := a.fixtures.Exec(context.Background(), ddl); err != nil {
		a.t.Fatal(err)
	}
}

func TestAFailedFriendshipCheckIsNotNotFriends(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob")
	storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")
	api.store.Close() // every read now fails
	for _, r := range []struct {
		method, path string
		body         any
	}{
		{http.MethodGet, "/friends/bob/dashboard", nil},
		{http.MethodGet, "/friends/bob/wall", nil},
		{http.MethodPost, "/friends/bob/wall", map[string]any{"body": "hi"}},
		{http.MethodPost, "/friends/bob/synastry/request", nil},
		{http.MethodPost, "/friends/bob/synastry/respond", map[string]any{"accept": true}},
		{http.MethodGet, "/friends/bob/synastry", nil},
		{http.MethodGet, "/friends/bob/best-days", nil},
		{http.MethodGet, "/unread", nil},
		{http.MethodGet, "/insights/upcoming", nil},
	} {
		api.wantUnavailable("ann", r.method, r.path, r.body)
	}
}

// The marks of what was last seen cannot be read: that is not "never
// looked", which counted everything as new.
func TestAFailedSeenReadIsNotEverythingUnread(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob")
	storetest.Befriend(t, api.fixtures, "bob", "ann", "pending")
	if code, _ := api.call("ann", http.MethodPost, "/seen", map[string]any{"scope": "all"}); code != http.StatusOK {
		t.Fatal(code)
	}
	if _, reply := api.call("ann", http.MethodGet, "/unread", nil); reply["unread"].(map[string]any)["total"] != float64(0) {
		t.Fatalf("after marking all seen: %v", reply["_raw"])
	}
	api.break_(`ALTER TABLE social_seen RENAME TO social_seen_gone`)
	api.wantUnavailable("ann", http.MethodGet, "/unread", nil)
}

// The consent cannot be read: that is not "no consent".
func TestAFailedConsentReadIsNotNoConsent(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob")
	storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")
	api.break_(`ALTER TABLE synastry_consents RENAME TO synastry_consents_gone`)
	api.wantUnavailable("ann", http.MethodGet, "/friends/bob/synastry", nil)
	api.wantUnavailable("ann", http.MethodGet, "/friends/bob/best-days", nil)
}

// Each part of a friend's dashboard that cannot be read fails the page,
// instead of leaving that part out of a reply that looks complete.
func TestAFailedDashboardReadIsNotABlankDashboard(t *testing.T) {
	for _, column := range []string{"nick", "dashboard_prefs", "shared_status", "avatar", "birth_date"} {
		t.Run(column, func(t *testing.T) {
			api := newTestAPI(t)
			storetest.AddUsers(t, api.fixtures, "ann", "bob", "cyd")
			storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")
			storetest.Befriend(t, api.fixtures, "bob", "cyd", "accepted")
			api.break_(`UPDATE users SET birth_date = '1990-05-17', birth_time = '14:30', birth_timezone_offset = 2,
				dashboard_prefs = '{"widgets":[{"id":"t","type":"transits","shared":true}],"top8":["cyd"]}',
				shared_status = '{"focus":"daily","score":5,"label":"Fine","date":"2026-11-24"}'
				WHERE id = 'bob'`)
			if code, reply := api.call("ann", http.MethodGet, "/friends/bob/dashboard", nil); code != http.StatusOK {
				t.Fatalf("intact dashboard: %d %v", code, reply["_raw"])
			}
			api.break_(`ALTER TABLE users RENAME COLUMN ` + column + ` TO ` + column + `_gone`)
			api.wantUnavailable("ann", http.MethodGet, "/friends/bob/dashboard", nil)
		})
	}
}

// Birth data that cannot be read is not "you have no birth data", and the
// name of the friend a comparison is with is not left out.
func TestFailedChartReadsAreNotMissingBirthData(t *testing.T) {
	setup := func(t *testing.T) *testAPI {
		api := newTestAPI(t)
		storetest.AddUsers(t, api.fixtures, "ann", "bob")
		storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")
		api.break_(`UPDATE users SET birth_date = '1990-05-17', birth_time = '14:30', birth_timezone_offset = 2`)
		api.break_(`INSERT INTO synastry_consents (id, user_lo, user_hi, requested_by, status) VALUES ('sy', 'ann', 'bob', 'ann', 'accepted')`)
		for _, path := range []string{"/friends/bob/synastry", "/friends/bob/best-days", "/insights/upcoming"} {
			if code, reply := api.call("ann", http.MethodGet, path, nil); code != http.StatusOK {
				t.Fatalf("intact %s: %d %v", path, code, reply["_raw"])
			}
		}
		return api
	}
	t.Run("birth data", func(t *testing.T) {
		api := setup(t)
		api.break_(`ALTER TABLE users RENAME COLUMN birth_date TO birth_date_gone`)
		for _, path := range []string{"/friends/bob/synastry", "/friends/bob/best-days", "/insights/upcoming"} {
			api.wantUnavailable("ann", http.MethodGet, path, nil)
		}
	})
	t.Run("nick", func(t *testing.T) {
		api := setup(t)
		api.break_(`ALTER TABLE users RENAME COLUMN nick TO nick_gone`)
		for _, path := range []string{"/friends/bob/synastry", "/friends/bob/best-days"} {
			api.wantUnavailable("ann", http.MethodGet, path, nil)
		}
	})
}
