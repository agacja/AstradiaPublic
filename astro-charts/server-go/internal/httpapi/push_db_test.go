package httpapi

import (
	"net/http"
	"strings"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

// hexAddress is a 32-byte push address as the app sends it.
func hexAddress(first string) string {
	return first + strings.Repeat("0", 64-len(first))
}

const devicesOf = `SELECT count(*) FROM push_devices WHERE user_id = $1`

func TestAnInstallSaysWhereAMembersNotificationsGo(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "other", "closed")

	if code, reply := api.call("me", http.MethodPut, "/push/device", map[string]any{"token": hexAddress("ab"), "sandbox": true}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("register: %d %v", code, reply["_raw"])
	}
	// Upper-case hex is the same address, and the push service may be left out.
	if code, reply := api.call("me", http.MethodPut, "/push/device", map[string]any{"token": strings.ToUpper(hexAddress("ab"))}); code != http.StatusOK {
		t.Fatalf("register again: %d %v", code, reply["_raw"])
	}
	if got := api.scalar(`SELECT encode(token, 'hex') || ' ' || sandbox::text FROM push_devices WHERE user_id = 'me'`); got != hexAddress("ab")+" false" {
		t.Fatalf("stored %q", got)
	}

	// Anything that cannot be an address is refused before the database.
	for name, body := range map[string]string{
		"too short":        `{"token":"` + strings.Repeat("ab", 31) + `"}`,
		"too long":         `{"token":"` + strings.Repeat("ab", 101) + `"}`,
		"not hex":          `{"token":"` + strings.Repeat("zz", 32) + `"}`,
		"odd length":       `{"token":"` + strings.Repeat("ab", 32) + `a"}`,
		"no token":         `{"sandbox":true}`,
		"empty":            `{"token":""}`,
		"a field too many": `{"token":"` + hexAddress("cd") + `","userId":"other"}`,
		"not an object":    `"` + hexAddress("cd") + `"`,
	} {
		for _, method := range []string{http.MethodPut, http.MethodDelete} {
			if code, _, raw := api.rawCall("me", method, "/push/device", body); code != http.StatusBadRequest || !strings.Contains(raw, "BAD_REQUEST") {
				t.Errorf("%s %s: %d %s", method, name, code, raw)
			}
		}
	}
	if n := api.count(devicesOf, "me"); n != 1 {
		t.Fatalf("%d addresses after the refusals", n)
	}

	// A session whose account is gone stores nothing.
	if code, reply := api.call("ghost", http.MethodPut, "/push/device", map[string]any{"token": hexAddress("ee")}); code != http.StatusNotFound || reply["code"] != "NOT_FOUND" {
		t.Fatalf("ghost: %d %v", code, reply["_raw"])
	}
	// Nor does a member Friends is closed for.
	api.exec(`INSERT INTO social_bans (identity) VALUES ('closed@example.test')`)
	if code, reply := api.call("closed", http.MethodPut, "/push/device", map[string]any{"token": hexAddress("ef")}); code != http.StatusForbidden || reply["code"] != "SOCIAL_BANNED" {
		t.Fatalf("closed: %d %v", code, reply["_raw"])
	}
	if n := api.count(`SELECT count(*) FROM push_devices`); n != 1 {
		t.Fatalf("%d addresses stored", n)
	}

	// Signing out removes the caller's own address, and only theirs.
	if code, _ := api.call("other", http.MethodDelete, "/push/device", map[string]any{"token": hexAddress("ab")}); code != http.StatusOK || api.count(devicesOf, "me") != 1 {
		t.Fatalf("another member removed it: %d", code)
	}
	if code, _ := api.call("me", http.MethodDelete, "/push/device", map[string]any{"token": hexAddress("ab")}); code != http.StatusOK || api.count(devicesOf, "me") != 0 {
		t.Fatalf("sign out: %d, %d left", code, api.count(devicesOf, "me"))
	}
	// Removing what is not there is no error: a sign-out is never refused.
	if code, _ := api.call("me", http.MethodDelete, "/push/device", map[string]any{"token": hexAddress("ab")}); code != http.StatusOK {
		t.Fatalf("second sign out: %d", code)
	}
	if said := api.told.take(); said != "" {
		t.Fatalf("registering told someone something: %s", said)
	}
}

// A member's phone hears of a request that reached them, of their own request
// being accepted and of a comment on their wall, and of nothing else.
func TestAPhoneIsToldOnlyWhatReallyReachedItsMember(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "asker", "target", "blocker", "friend")
	api.exec(`UPDATE users SET nick = id`)
	ask := func(from, nick string) {
		t.Helper()
		if code, reply := api.call(from, http.MethodPost, "/friends/request", map[string]any{"nick": nick}); code != http.StatusOK {
			t.Fatalf("%s asks %s: %d %v", from, nick, code, reply["_raw"])
		}
	}

	ask("asker", "target")
	if said := api.told.take(); said != "friend_request asker>target" {
		t.Fatalf("a new request: %q", said)
	}
	// Asking again while it waits reaches nobody.
	ask("asker", "target")
	// A nick nobody has reaches nobody.
	if code, _ := api.call("asker", http.MethodPost, "/friends/request", map[string]any{"nick": "nobody-here"}); code != http.StatusNotFound {
		t.Fatalf("unknown nick: %d", code)
	}
	// A request to someone who blocked the asker is dropped, and so is its
	// notification: the phone would give the block away as surely as the
	// answer would.
	api.exec(`INSERT INTO social_blocks (blocker_id, blocked_id) VALUES ('blocker', 'asker')`)
	ask("asker", "blocker")
	// Asking oneself is refused.
	if code, _ := api.call("asker", http.MethodPost, "/friends/request", map[string]any{"nick": "asker"}); code != http.StatusBadRequest {
		t.Fatalf("self: %d", code)
	}
	if said := api.told.take(); said != "" {
		t.Fatalf("told about requests that reached nobody: %q", said)
	}

	// Answering: only the addressee can, a decline is never told, and an
	// acceptance is told to the one who asked.
	requestID := api.scalar(`SELECT id FROM friendships WHERE requester_id = 'asker' AND addressee_id = 'target'`)
	if code, reply := api.call("friend", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": true}); code != http.StatusOK || reply["success"] != false {
		t.Fatalf("someone else's answer: %d %v", code, reply["_raw"])
	}
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": "fr_none", "accept": true}); code != http.StatusOK || reply["success"] != false {
		t.Fatalf("no such request: %d %v", code, reply["_raw"])
	}
	storetest.Befriend(t, api.fixtures, "friend", "target", "pending")
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": "fr_friend_target", "accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("decline: %d %v", code, reply["_raw"])
	}
	if said := api.told.take(); said != "" {
		t.Fatalf("told about answers that changed nothing, or a decline: %q", said)
	}
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": true}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("accept: %d %v", code, reply["_raw"])
	}
	// Accepting twice is one acceptance.
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": true}); code != http.StatusOK || reply["success"] != false {
		t.Fatalf("accept again: %d %v", code, reply["_raw"])
	}
	if said := api.told.take(); said != "friend_accepted target>asker" {
		t.Fatalf("an acceptance: %q", said)
	}

	// A comment that was stored is told to the wall's owner; one that was
	// refused is not.
	if code, reply := api.call("asker", http.MethodPost, "/friends/target/wall", map[string]any{"body": "hello there"}); code != http.StatusOK {
		t.Fatalf("comment: %d %v", code, reply["_raw"])
	}
	if said := api.told.take(); said != "wall_comment asker>target" {
		t.Fatalf("a comment: %q", said)
	}
	for name, attempt := range map[string]struct {
		author, wall string
		body         any
		status       int
	}{
		"not friends": {"friend", "asker", "hi", http.StatusForbidden},
		"empty":       {"asker", "target", "   ", http.StatusBadRequest},
		"a slur":      {"asker", "target", "you f4ggot", http.StatusBadRequest},
	} {
		if code, reply := api.call(attempt.author, http.MethodPost, "/friends/"+attempt.wall+"/wall", map[string]any{"body": attempt.body}); code != attempt.status {
			t.Fatalf("%s: %d %v", name, code, reply["_raw"])
		}
	}
	if said := api.told.take(); said != "" {
		t.Fatalf("told about comments that were refused: %q", said)
	}
}
