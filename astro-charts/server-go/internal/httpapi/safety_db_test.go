package httpapi

import (
	"context"
	"fmt"
	"net/http"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

func (a *testAPI) exec(sql string, args ...any) {
	a.t.Helper()
	if _, err := a.fixtures.Exec(context.Background(), sql, args...); err != nil {
		a.t.Fatal(err)
	}
}

const pairEdges = `SELECT count(*) FROM friendships
	WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)`

// A block ends everything between the two, keeps either from asking the other
// again without either learning of it, and lasts until the blocker lifts it.
func TestABlockEndsWhatIsBetweenTwoAndStopsNewRequests(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "pest", "pal")
	api.exec(`UPDATE users SET nick = id`)
	storetest.Befriend(t, api.fixtures, "pest", "me", "accepted")
	storetest.Befriend(t, api.fixtures, "pal", "me", "accepted")
	api.exec(`INSERT INTO profile_comments (id, profile_id, author_id, body)
		VALUES ('c1', 'me', 'pest', 'hi'), ('c2', 'pest', 'me', 'hey'), ('c3', 'me', 'pal', 'yo')`)
	api.exec(`INSERT INTO synastry_consents (id, user_lo, user_hi, requested_by, status)
		VALUES ('s1', 'me', 'pest', 'me', 'accepted')`)

	if code, reply := api.call("me", http.MethodPost, "/blocks", map[string]any{"userId": "pest"}); code != http.StatusOK {
		t.Fatalf("block: %d %v", code, reply["_raw"])
	}
	if n := api.count(pairEdges, "me", "pest"); n != 0 {
		t.Fatalf("%d friendship rows left", n)
	}
	if n := api.count(`SELECT count(*) FROM profile_comments WHERE author_id = 'pest' OR profile_id = 'pest'`); n != 0 {
		t.Fatalf("%d comments between the two left", n)
	}
	if n := api.count(`SELECT count(*) FROM synastry_consents`); n != 0 {
		t.Fatalf("%d consents left", n)
	}
	// Everyone else is untouched.
	if n := api.count(`SELECT count(*) FROM profile_comments WHERE id = 'c3'`); n != 1 {
		t.Fatal("a friend's comment went too")
	}
	if code, _ := api.call("pest", http.MethodGet, "/friends/me/wall", nil); code != http.StatusForbidden {
		t.Fatalf("the blocked member still reads the wall: %d", code)
	}

	// A request either way is answered as sent, and nothing is stored.
	for _, ask := range [][2]string{{"pest", "me"}, {"me", "pest"}} {
		code, reply := api.call(ask[0], http.MethodPost, "/friends/request", map[string]any{"nick": ask[1]})
		if code != http.StatusOK || reply["result"] != "sent" {
			t.Fatalf("%s asking %s: %d %v", ask[0], ask[1], code, reply["_raw"])
		}
		if n := api.count(pairEdges, "me", "pest"); n != 0 {
			t.Fatalf("%s asking %s stored a request", ask[0], ask[1])
		}
	}

	code, reply := api.call("me", http.MethodGet, "/blocks", nil)
	blocked, _ := reply["blocked"].([]any)
	if code != http.StatusOK || len(blocked) != 1 || blocked[0].(map[string]any)["nick"] != "pest" {
		t.Fatalf("blocks: %d %v", code, reply["_raw"])
	}
	// The blocked member sees nothing of it.
	if _, reply := api.call("pest", http.MethodGet, "/blocks", nil); len(reply["blocked"].([]any)) != 0 {
		t.Fatalf("the blocked member's own list: %v", reply["_raw"])
	}

	// Lifted, the two are strangers who may ask again.
	if code, reply := api.call("me", http.MethodDelete, "/blocks/pest", nil); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("unblock: %d %v", code, reply["_raw"])
	}
	if code, _ := api.call("pest", http.MethodPost, "/friends/request", map[string]any{"nick": "me"}); code != http.StatusOK {
		t.Fatal("request after unblocking failed")
	}
	if n := api.count(pairEdges, "me", "pest"); n != 1 {
		t.Fatalf("a request after unblocking was not stored: %d rows", n)
	}

	// A session whose account was deleted stores nothing.
	if code, _ := api.call("ghost", http.MethodPost, "/blocks", map[string]any{"userId": "pal"}); code != http.StatusNotFound {
		t.Fatalf("a deleted account blocked someone: %d", code)
	}
	if code, _ := api.call("ghost", http.MethodPost, "/reports", map[string]any{"userId": "pal", "reason": "spam"}); code != http.StatusNotFound {
		t.Fatalf("a deleted account reported someone: %d", code)
	}
	if n := api.count(`SELECT (SELECT count(*) FROM social_blocks WHERE blocker_id = 'ghost') +
		(SELECT count(*) FROM social_reports WHERE reporter_id = 'ghost')`); n != 0 {
		t.Fatalf("%d rows were stored for a deleted account", n)
	}

	for _, tc := range []struct {
		body any
		want int
	}{
		{map[string]any{"userId": "me"}, http.StatusBadRequest},
		{map[string]any{"userId": "nobody"}, http.StatusNotFound},
		{map[string]any{"userId": "pest", "why": "x"}, http.StatusBadRequest},
		{map[string]any{}, http.StatusBadRequest},
	} {
		if code, reply := api.call("me", http.MethodPost, "/blocks", tc.body); code != tc.want {
			t.Fatalf("block %v: %d %v", tc.body, code, reply["_raw"])
		}
	}
}

// A report keeps the comment's words as they read when it was sent, and one
// member's reports are bounded.
func TestAReportKeepsTheCommentAsItRead(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "pest")
	storetest.Befriend(t, api.fixtures, "pest", "me", "accepted")
	api.exec(`INSERT INTO profile_comments (id, profile_id, author_id, body) VALUES ('c1', 'me', 'pest', 'rude words')`)

	code, reply := api.call("me", http.MethodPost, "/reports",
		map[string]any{"userId": "pest", "commentId": "c1", "reason": "harassment"})
	if code != http.StatusOK || reply["id"] == nil {
		t.Fatalf("report: %d %v", code, reply["_raw"])
	}
	// The author removes it; the report still holds what it said.
	api.exec(`DELETE FROM profile_comments WHERE id = 'c1'`)
	if n := api.count(`SELECT count(*) FROM social_reports
		WHERE id = $1 AND reporter_id = 'me' AND reported_id = 'pest' AND comment_id = 'c1'
		AND comment_body = 'rude words' AND reason = 'harassment' AND resolved_at IS NULL`, reply["id"]); n != 1 {
		t.Fatal("the report was not kept as sent")
	}
	// A member may be reported without a comment.
	if code, reply := api.call("me", http.MethodPost, "/reports", map[string]any{"userId": "pest", "reason": "spam"}); code != http.StatusOK {
		t.Fatalf("report without a comment: %d %v", code, reply["_raw"])
	}

	for _, tc := range []struct {
		body any
		want int
	}{
		{map[string]any{"userId": "pest", "reason": "boring"}, http.StatusBadRequest},
		{map[string]any{"userId": "pest"}, http.StatusBadRequest},
		{map[string]any{"userId": "pest", "reason": "spam", "note": "x"}, http.StatusBadRequest},
		{map[string]any{"userId": "me", "reason": "spam"}, http.StatusBadRequest},
		{map[string]any{"userId": "nobody", "reason": "spam"}, http.StatusNotFound},
	} {
		if code, reply := api.call("me", http.MethodPost, "/reports", tc.body); code != tc.want {
			t.Fatalf("report %v: %d %v", tc.body, code, reply["_raw"])
		}
	}

	for i := api.count(`SELECT count(*) FROM social_reports WHERE reporter_id = 'me'`); i < 20; i++ {
		if code, reply := api.call("me", http.MethodPost, "/reports", map[string]any{"userId": "pest", "reason": "other"}); code != http.StatusOK {
			t.Fatalf("report %d: %d %v", i+1, code, reply["_raw"])
		}
	}
	code, reply = api.call("me", http.MethodPost, "/reports", map[string]any{"userId": "pest", "reason": "other"})
	if code != http.StatusTooManyRequests || reply["code"] != "TOO_MANY_REPORTS" {
		t.Fatalf("report 21: %d %v", code, reply["_raw"])
	}
}

// Slurs are not stored where others read them; ordinary words that contain
// one are.
func TestTheFilterRefusesSlursWhereOthersReadThem(t *testing.T) {
	for text, want := range map[string]bool{
		"hello there":           false,
		"Scunthorpe snigger":    false,
		"niggle, spice, gooky":  false,
		"you N1GGER":            true,
		"f4gg0ts everywhere":    true,
		"what a fagggggot":      true,
		"je suis en retard":     false,
		"mit bedste fag":        false,
		"so-called_wetback":     true,
		"Kikes.":                true,
		"a towelhead's opinion": true,
	} {
		if got := objectionable(text); got != want {
			t.Errorf("objectionable(%q) = %v, want %v", text, got, want)
		}
	}

	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "pal")
	storetest.Befriend(t, api.fixtures, "pal", "me", "accepted")
	for _, tc := range []struct {
		method, path string
		body         any
	}{
		{http.MethodPost, "/friends/me/wall", map[string]any{"body": "hey ch1nk"}},
		{http.MethodPut, "/nick", map[string]any{"nick": "spic_99"}},
		{http.MethodPut, "/prefs", map[string]any{"widgets": []any{}, "profile": map[string]any{"headline": "gook"}}},
		{http.MethodPut, "/prefs", map[string]any{"widgets": []any{}, "profile": map[string]any{"interests": map[string]any{"music": "wetbacks"}}}},
	} {
		code, reply := api.call("pal", tc.method, tc.path, tc.body)
		if code != http.StatusBadRequest || reply["code"] != contentNotAllowedCode {
			t.Fatalf("%s %s: %d %v", tc.method, tc.path, code, reply["_raw"])
		}
	}
	if n := api.count(`SELECT count(*) FROM profile_comments`); n != 0 {
		t.Fatalf("%d comments were stored", n)
	}
	// The same routes take ordinary words.
	for _, tc := range []struct {
		method, path string
		body         any
	}{
		{http.MethodPost, "/friends/me/wall", map[string]any{"body": "happy birthday"}},
		{http.MethodPut, "/nick", map[string]any{"nick": "pal_99"}},
		{http.MethodPut, "/prefs", map[string]any{"widgets": []any{}, "profile": map[string]any{"headline": "stargazer"}}},
	} {
		if code, reply := api.call("pal", tc.method, tc.path, tc.body); code != http.StatusOK {
			t.Fatalf("%s %s: %d %v", tc.method, tc.path, code, fmt.Sprint(reply["_raw"]))
		}
	}
}

// A banned member can change nothing in Friends, by whichever of the two the
// ban names: the sign-in identity or the e-mail address. Their own page still
// reads (empty: a ban ends their friendships), and everyone else is answered
// as before.
func TestFriendsIsClosedForABannedMember(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "byIdentity", "byMail", "pal")
	api.exec(`UPDATE users SET alchemy_id = 'did:privy:' || id`)
	storetest.Befriend(t, api.fixtures, "pal", "me", "accepted")
	api.exec(`INSERT INTO social_bans (identity, reason) VALUES ('did:privy:byIdentity', 'hate'), ('bymail@example.test', 'spam')`)

	for _, who := range []string{"byIdentity", "byMail"} {
		for _, call := range []struct {
			method, path string
			body         any
		}{
			{http.MethodPost, "/friends/request", map[string]any{"nick": "pal"}},
			{http.MethodPost, "/friends/respond", map[string]any{"requestId": "fr_x", "accept": true}},
			{http.MethodPut, "/nick", map[string]any{"nick": "back_again"}},
			{http.MethodPut, "/prefs", map[string]any{"widgets": []any{}}},
			{http.MethodPost, "/blocks", map[string]any{"userId": "pal"}},
			{http.MethodDelete, "/friends/pal", nil},
		} {
			code, reply := api.call(who, call.method, call.path, call.body)
			if code != http.StatusForbidden || reply["code"] != "SOCIAL_BANNED" {
				t.Fatalf("%s %s %s: %d %v", who, call.method, call.path, code, reply["_raw"])
			}
		}
	}
	if n := api.count(`SELECT (SELECT count(*) FROM friendships WHERE requester_id IN ('byIdentity', 'byMail')) +
		(SELECT count(*) FROM social_blocks) + (SELECT count(*) FROM users WHERE nick IS NOT NULL)`); n != 0 {
		t.Fatalf("%d rows were stored for a banned member", n)
	}
	// Reads are answered for everyone; changes for everyone who is not banned.
	for _, who := range []string{"me", "pal", "byIdentity", "byMail"} {
		if code, reply := api.call(who, http.MethodGet, "/friends", nil); code != http.StatusOK {
			t.Fatalf("%s: %d %v", who, code, reply["_raw"])
		}
	}
	if code, reply := api.call("pal", http.MethodPut, "/nick", map[string]any{"nick": "pal_ok"}); code != http.StatusOK {
		t.Fatalf("a member who is not banned: %d %v", code, reply["_raw"])
	}
	api.exec(`UPDATE users SET nick = NULL`)
	// Lifted, the member is answered again.
	api.exec(`DELETE FROM social_bans WHERE identity = 'did:privy:byIdentity'`)
	if code, reply := api.call("byIdentity", http.MethodPut, "/nick", map[string]any{"nick": "back_again"}); code != http.StatusOK {
		t.Fatalf("after the ban was lifted: %d %v", code, reply["_raw"])
	}
}
