package httpapi

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/jackc/pgx/v5/pgxpool"

	"astradia/server-go/internal/store"
	"astradia/server-go/internal/store/storetest"
)

// testAPI is the social surface mounted on a private schema, with the caller
// named by a header instead of a JWT (the JWT gate has its own tests).
type testAPI struct {
	t        *testing.T
	router   *gin.Engine
	fixtures *pgxpool.Pool
	store    *store.Store
	// told is what members' phones would have been told.
	told *tellings
}

// tellings records what the routes announce, in order, as "kind from>to".
type tellings struct {
	mu   sync.Mutex
	said []string
}

func (t *tellings) Announce(kind, from, to string) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.said = append(t.said, kind+" "+from+">"+to)
}

// take returns what was announced since the last call.
func (t *tellings) take() string {
	t.mu.Lock()
	defer t.mu.Unlock()
	said := strings.Join(t.said, ", ")
	t.said = nil
	return said
}

func newTestAPI(t *testing.T) *testAPI {
	t.Helper()
	dsn, fixtures := storetest.Schema(t)
	return testAPIOn(t, dsn, fixtures)
}

// testAPIOn is newTestAPI with the service's store opened on dsn.
func testAPIOn(t *testing.T, dsn string, fixtures *pgxpool.Pool) *testAPI {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)

	gin.SetMode(gin.TestMode)
	r := gin.New()
	g := r.Group("/api/social", func(c *gin.Context) {
		id := c.GetHeader("x-test-user")
		if id == "" {
			c.AbortWithStatus(http.StatusUnauthorized)
			return
		}
		c.Set("userId", id)
	}, NotBanned(st), Revalidate())
	told := &tellings{}
	RegisterSocial(g, st, told)
	RegisterInsights(g, st)
	return &testAPI{t: t, router: r, fixtures: fixtures, store: st, told: told}
}

// call performs one request as user and decodes the JSON reply.
func (a *testAPI) call(user, method, path string, body any) (int, map[string]any) {
	a.t.Helper()
	var payload []byte
	if body != nil {
		var err error
		if payload, err = json.Marshal(body); err != nil {
			a.t.Fatal(err)
		}
	}
	req := httptest.NewRequest(method, "/api/social"+path, bytes.NewReader(payload))
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("x-test-user", user)
	w := httptest.NewRecorder()
	a.router.ServeHTTP(w, req)
	out := map[string]any{}
	if w.Body.Len() > 0 {
		if err := json.Unmarshal(w.Body.Bytes(), &out); err != nil {
			a.t.Fatalf("%s %s: reply is not JSON: %q", method, path, w.Body.String())
		}
	}
	out["_raw"] = w.Body.String()
	return w.Code, out
}

func (a *testAPI) storedTop8(user string) string {
	a.t.Helper()
	var raw []byte
	if err := a.fixtures.QueryRow(context.Background(),
		`SELECT dashboard_prefs FROM users WHERE id = $1`, user).Scan(&raw); err != nil {
		a.t.Fatal(err)
	}
	var doc struct {
		Top8 []string `json:"top8"`
	}
	if raw != nil {
		if err := json.Unmarshal(raw, &doc); err != nil {
			a.t.Fatal(err)
		}
	}
	return fmt.Sprint(doc.Top8)
}

func top8IDs(reply map[string]any) string {
	ids := []string{}
	rows, _ := reply["top8"].([]any)
	for _, row := range rows {
		if m, ok := row.(map[string]any); ok {
			ids = append(ids, fmt.Sprint(m["userId"]))
		}
	}
	return fmt.Sprint(ids)
}

func TestTop8NeverShowsAnyoneButTheOwnersAcceptedFriends(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()

	storetest.AddUsers(t, api.fixtures, "me", "pal", "ex", "viewer", "stranger")
	storetest.Befriend(t, api.fixtures, "me", "pal", "accepted")
	storetest.Befriend(t, api.fixtures, "ex", "me", "accepted")
	storetest.Befriend(t, api.fixtures, "viewer", "me", "accepted")
	if _, err := api.fixtures.Exec(ctx,
		`UPDATE users SET nick = 'SecretNick', avatar = $1, avatar_mime = 'image/png' WHERE id = 'stranger'`,
		[]byte{0xde, 0xad, 0xbe, 0xef}); err != nil {
		t.Fatal(err)
	}
	const strangerAvatar = "3q2+7w==" // base64 of the stranger's picture

	widgets := []map[string]any{{"id": "w1", "type": "asset", "symbol": "BTC", "shared": true}}

	// Friends can be listed.
	if code, reply := api.call("me", http.MethodPut, "/prefs", map[string]any{"widgets": widgets, "top8": []string{"pal", "ex"}}); code != http.StatusOK {
		t.Fatalf("listing friends: %d %v", code, reply["_raw"])
	}
	if got := api.storedTop8("me"); got != "[pal ex]" {
		t.Fatalf("stored %s", got)
	}

	// Anyone else cannot be added: a stranger, the caller, a made-up id.
	for _, id := range []string{"stranger", "me", "nobody"} {
		code, reply := api.call("me", http.MethodPut, "/prefs", map[string]any{"widgets": widgets, "top8": []string{"pal", id}})
		if code != http.StatusBadRequest || reply["code"] != "TOP8_NOT_FRIENDS" {
			t.Fatalf("adding %q: %d %v", id, code, reply["_raw"])
		}
	}
	if got := api.storedTop8("me"); got != "[pal ex]" {
		t.Fatalf("a refused write changed the stored list: %s", got)
	}

	// Read side: a friend of the owner sees the owner's friends.
	code, reply := api.call("viewer", http.MethodGet, "/friends/me/dashboard", nil)
	if code != http.StatusOK || top8IDs(reply) != "[pal ex]" {
		t.Fatalf("dashboard: %d top8 %s", code, top8IDs(reply))
	}

	// The friendship ends; the id is still in the stored document, and the
	// read no longer resolves it.
	if code, _ := api.call("me", http.MethodDelete, "/friends/ex", nil); code != http.StatusOK {
		t.Fatalf("unfriend: %d", code)
	}
	if got := api.storedTop8("me"); got != "[pal ex]" {
		t.Fatalf("stored %s", got)
	}
	code, reply = api.call("viewer", http.MethodGet, "/friends/me/dashboard", nil)
	if code != http.StatusOK || top8IDs(reply) != "[pal]" {
		t.Fatalf("dashboard after unfriend: %d top8 %s", code, top8IDs(reply))
	}

	// A stored document that names a stranger (written before this rule, or
	// straight into the table) discloses nothing about them.
	if _, err := api.fixtures.Exec(ctx,
		`UPDATE users SET dashboard_prefs = '{"widgets":[],"top8":["stranger","pal","viewer"]}' WHERE id = 'me'`); err != nil {
		t.Fatal(err)
	}
	code, reply = api.call("viewer", http.MethodGet, "/friends/me/dashboard", nil)
	if code != http.StatusOK || top8IDs(reply) != "[pal viewer]" {
		t.Fatalf("dashboard with a hostile stored list: %d top8 %s", code, top8IDs(reply))
	}
	raw := fmt.Sprint(reply["_raw"])
	if strings.Contains(raw, "SecretNick") || strings.Contains(raw, strangerAvatar) || strings.Contains(raw, `"stranger"`) {
		t.Fatalf("the stranger leaked into a friend dashboard: %s", raw)
	}

	// The app resends the whole document on every save and cannot remove an
	// entry it no longer draws. A former friend already in the stored list is
	// dropped, and the save goes through; the stranger in the same stored list
	// is dropped too, never kept.
	if _, err := api.fixtures.Exec(ctx,
		`UPDATE users SET dashboard_prefs = '{"widgets":[],"top8":["pal","ex","stranger"]}' WHERE id = 'me'`); err != nil {
		t.Fatal(err)
	}
	if code, reply := api.call("me", http.MethodPut, "/prefs", map[string]any{"widgets": widgets, "top8": []string{"pal", "ex", "stranger"}}); code != http.StatusOK {
		t.Fatalf("saving with a former friend still listed: %d %v", code, reply["_raw"])
	}
	if got := api.storedTop8("me"); got != "[pal]" {
		t.Fatalf("stored %s, want only the current friend", got)
	}
	// Once dropped, it cannot be added back while not a friend.
	if code, _ := api.call("me", http.MethodPut, "/prefs", map[string]any{"widgets": widgets, "top8": []string{"pal", "ex"}}); code != http.StatusBadRequest {
		t.Fatalf("re-adding a former friend: %d", code)
	}

	// A list of nothing is always fine.
	if code, _ := api.call("me", http.MethodPut, "/prefs", map[string]any{"widgets": widgets}); code != http.StatusOK {
		t.Fatalf("empty top8: %d", code)
	}
	if got := api.storedTop8("me"); got != "[]" {
		t.Fatalf("stored %s", got)
	}
}

func (a *testAPI) scalar(sql string, args ...any) string {
	a.t.Helper()
	var v string
	if err := a.fixtures.QueryRow(context.Background(), sql, args...).Scan(&v); err != nil {
		a.t.Fatal(err)
	}
	return v
}

// A reply without `accept` is a malformed request. It must not be taken as a
// decline, and an explicit false must still decline.
func TestRespondEndpointsRequireAnExplicitAccept(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "asker", "target", "left", "right")
	storetest.Befriend(t, api.fixtures, "asker", "target", "pending")
	storetest.Befriend(t, api.fixtures, "left", "right", "accepted")
	const requestID = "fr_asker_target"
	friendship := func() string {
		return api.scalar(`SELECT status FROM friendships WHERE id = $1`, requestID)
	}

	// Friend request.
	if code, _ := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID}); code != http.StatusBadRequest {
		t.Fatalf("missing accept: %d", code)
	}
	if got := friendship(); got != "pending" {
		t.Fatalf("a malformed reply changed the request to %q", got)
	}
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("explicit decline: %d %v", code, reply["_raw"])
	}
	if got := friendship(); got != "declined" {
		t.Fatalf("explicit decline left the request %q", got)
	}

	// Synastry consent.
	if code, reply := api.call("left", http.MethodPost, "/friends/right/synastry/request", nil); code != http.StatusOK || reply["result"] != "requested" {
		t.Fatalf("synastry request: %d %v", code, reply["_raw"])
	}
	consent := func() string {
		return api.scalar(`SELECT status FROM synastry_consents WHERE requested_by = 'left'`)
	}
	if code, _ := api.call("right", http.MethodPost, "/friends/left/synastry/respond", map[string]any{}); code != http.StatusBadRequest {
		t.Fatalf("missing accept: %d", code)
	}
	if got := consent(); got != "pending" {
		t.Fatalf("a malformed reply changed the consent to %q", got)
	}
	if code, reply := api.call("right", http.MethodPost, "/friends/left/synastry/respond", map[string]any{"accept": true}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("explicit accept: %d %v", code, reply["_raw"])
	}
	if got := consent(); got != "accepted" {
		t.Fatalf("explicit accept left the consent %q", got)
	}
}

func (a *testAPI) count(sql string, args ...any) int {
	a.t.Helper()
	var n int
	if err := a.fixtures.QueryRow(context.Background(), sql, args...).Scan(&n); err != nil {
		a.t.Fatal(err)
	}
	return n
}

// rawCall is call without decoding: the exact status, content type and bytes.
func (a *testAPI) rawCall(user, method, path, body string) (int, string, string) {
	a.t.Helper()
	req := httptest.NewRequest(method, "/api/social"+path, strings.NewReader(body))
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("x-test-user", user)
	w := httptest.NewRecorder()
	a.router.ServeHTTP(w, req)
	return w.Code, w.Header().Get("Content-Type"), w.Body.String()
}

func TestFriendRequestsGoByNickOnly(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	const edges = `SELECT COUNT(*) FROM friendships WHERE requester_id = $1 AND addressee_id = $2 AND status = 'pending'`

	storetest.AddUsers(t, api.fixtures, "sender", "chosen", "user_1_00000000ab12", "bystander")
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Luna.Moon' WHERE id = 'chosen'`); err != nil {
		t.Fatal(err)
	}

	// A chosen nick works, in any letter case and with stray spaces.
	status, ctype, known := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"  luna.moon "}`)
	if status != http.StatusOK || api.count(edges, "sender", "chosen") != 1 {
		t.Fatalf("request by nick: %d %s", status, known)
	}

	// So does the default handle of a member who never chose one.
	if status, _, body := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"seeker-AB12"}`); status != http.StatusOK ||
		api.count(edges, "sender", "user_1_00000000ab12") != 1 {
		t.Fatalf("request by default handle: %d %s", status, body)
	}

	// A request that already exists is answered byte for byte like a new one.
	if s, ct, got := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"Luna.Moon"}`); s != status || ct != ctype || got != known {
		t.Fatalf("an existing request is distinguishable: %d %q %s (new one: %d %q %s)", s, ct, got, status, ctype, known)
	}
	// A nick nobody has is told so, and nothing is created.
	for _, nick := range []string{"nobody-here", "seeker-ffff"} {
		code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": nick})
		if code != http.StatusNotFound || reply["code"] != "NO_SUCH_NICK" || reply["success"] != nil {
			t.Fatalf("%s: %d %v", nick, code, reply["_raw"])
		}
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender'`); n != 2 {
		t.Fatalf("%d outgoing rows, want the 2 real ones", n)
	}

	// An email finds nobody — not even the account that owns it — and says so
	// in a way that does not depend on that account existing.
	for _, email := range []string{"bystander@example.test", "no-such-person@example.test"} {
		for _, body := range []string{`{"email":"` + email + `"}`, `{"nick":"` + email + `"}`} {
			code, reply := api.call("sender", http.MethodPost, "/friends/request", json.RawMessage(body))
			if code != http.StatusBadRequest || reply["code"] != "EMAIL_NOT_SUPPORTED" {
				t.Fatalf("%s: %d %v", body, code, reply["_raw"])
			}
		}
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE addressee_id = 'bystander'`); n != 0 {
		t.Fatal("a request by email reached its owner")
	}

	// Asking for yourself is still refused as before.
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'me-myself' WHERE id = 'sender'`); err != nil {
		t.Fatal(err)
	}
	if code, _ := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": "me-myself"}); code != http.StatusBadRequest {
		t.Fatalf("self request: %d", code)
	}
}

// entry finds the row for userID in a decoded list of objects.
func entry(t *testing.T, list any, key, userID string) map[string]any {
	t.Helper()
	rows, _ := list.([]any)
	for _, row := range rows {
		if m, ok := row.(map[string]any); ok && m[key] == userID {
			return m
		}
	}
	t.Fatalf("no row with %s=%q in %v", key, userID, list)
	return nil
}

func TestAvatarCapOnUploadAndInEveryListStyleResponse(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	limit := store.MaxAvatarBytes

	// ── upload ──────────────────────────────────────────────────────────────
	storetest.AddUsers(t, api.fixtures, "uploader")
	atCap := fakeImage(t, "image/png", limit)
	if code, reply := api.call("uploader", http.MethodPut, "/avatar", map[string]any{"image": dataURL("image/png", atCap)}); code != http.StatusOK {
		t.Fatalf("picture exactly at the cap: %d %v", code, reply["_raw"])
	}
	if n := api.count(`SELECT octet_length(avatar) FROM users WHERE id = 'uploader'`); n != limit {
		t.Fatalf("stored %d bytes, want %d", n, limit)
	}
	code, reply := api.call("uploader", http.MethodPut, "/avatar", map[string]any{"image": dataURL("image/png", fakeImage(t, "image/png", limit+1))})
	if code != http.StatusBadRequest || reply["code"] != "AVATAR_TOO_LARGE" {
		t.Fatalf("picture one byte over the cap: %d %v", code, reply["_raw"])
	}
	if n := api.count(`SELECT octet_length(avatar) FROM users WHERE id = 'uploader'`); n != limit {
		t.Fatalf("a refused upload replaced the stored picture (%d bytes)", n)
	}
	if _, reply := api.call("uploader", http.MethodGet, "/avatar", nil); reply["avatar"] != dataURL("image/png", atCap) {
		t.Fatal("own picture at the cap is not returned intact")
	}

	// ── reads ───────────────────────────────────────────────────────────────
	// "big" and "bigreq" hold pictures stored before the cap existed; "small"
	// and "smallreq" hold ordinary ones.
	storetest.AddUsers(t, api.fixtures, "me", "big", "small", "bigreq", "smallreq", "host")
	oversized := fakeImage(t, "image/png", limit+1)
	for i := 16; i < len(oversized); i++ {
		oversized[i] = 0xAB // recognisable, unlike the zero padding of the ordinary one
	}
	ordinary := fakeImage(t, "image/png", 512)
	for id, img := range map[string][]byte{"big": oversized, "bigreq": oversized, "small": ordinary, "smallreq": ordinary} {
		if _, err := api.fixtures.Exec(ctx, `UPDATE users SET avatar = $1, avatar_mime = 'image/png' WHERE id = $2`, img, id); err != nil {
			t.Fatal(err)
		}
	}
	storetest.Befriend(t, api.fixtures, "me", "big", "accepted")
	storetest.Befriend(t, api.fixtures, "small", "me", "accepted")
	storetest.Befriend(t, api.fixtures, "bigreq", "me", "pending")
	storetest.Befriend(t, api.fixtures, "smallreq", "me", "pending")
	storetest.Befriend(t, api.fixtures, "host", "me", "accepted")
	storetest.Befriend(t, api.fixtures, "host", "big", "accepted")
	storetest.Befriend(t, api.fixtures, "host", "small", "accepted")
	if code, reply := api.call("host", http.MethodPut, "/prefs", map[string]any{"widgets": []any{}, "top8": []string{"big", "small"}}); code != http.StatusOK {
		t.Fatalf("host top8: %d %v", code, reply["_raw"])
	}
	for _, author := range []string{"big", "small"} {
		if code, reply := api.call(author, http.MethodPost, "/friends/me/wall", map[string]any{"body": "hello from " + author}); code != http.StatusOK {
			t.Fatalf("%s wall post: %d %v", author, code, reply["_raw"])
		}
	}
	want := dataURL("image/png", ordinary)
	absent := func(where string, row map[string]any, field string) {
		t.Helper()
		if v, present := row[field]; present && v != nil {
			t.Errorf("%s: an oversized stored picture was sent (%d characters)", where, len(fmt.Sprint(v)))
		}
	}
	present := func(where string, row map[string]any, field string) {
		t.Helper()
		if row[field] != want {
			t.Errorf("%s: an ordinary picture is missing or altered", where)
		}
	}

	// Friends list: accepted friends. A request never carries a picture,
	// whatever its size.
	_, reply = api.call("me", http.MethodGet, "/friends", nil)
	friends, _ := reply["friends"].(map[string]any)
	absent("friends.accepted", entry(t, friends["accepted"], "userId", "big"), "avatar")
	present("friends.accepted", entry(t, friends["accepted"], "userId", "small"), "avatar")
	for _, asker := range []string{"bigreq", "smallreq"} {
		if _, has := entry(t, friends["incoming"], "userId", asker)["avatar"]; has {
			t.Errorf("friends.incoming: the request from %s carries a picture", asker)
		}
	}
	// The row itself is still there with its other fields.
	if row := entry(t, friends["accepted"], "userId", "big"); row["nick"] == "" || row["synastry"] != "none" {
		t.Errorf("friend row lost fields: %v", row)
	}
	// Outgoing requests never carried a picture and still do not.
	_, reply = api.call("smallreq", http.MethodGet, "/friends", nil)
	friends, _ = reply["friends"].(map[string]any)
	absent("friends.outgoing", entry(t, friends["outgoing"], "userId", "me"), "avatar")

	// Wall entries, on the owner's own wall and seen by a friend.
	for who, path := range map[string]string{"me": "/wall", "host": "/friends/me/wall"} {
		_, reply = api.call(who, http.MethodGet, path, nil)
		absent("wall as "+who, entry(t, reply["comments"], "authorId", "big"), "authorAvatar")
		present("wall as "+who, entry(t, reply["comments"], "authorId", "small"), "authorAvatar")
	}

	// Top 8 on a friend's profile.
	_, reply = api.call("me", http.MethodGet, "/friends/host/dashboard", nil)
	absent("dashboard.top8", entry(t, reply["top8"], "userId", "big"), "avatar")
	present("dashboard.top8", entry(t, reply["top8"], "userId", "small"), "avatar")

	// A friend's own profile picture, seen by someone else.
	_, reply = api.call("me", http.MethodGet, "/friends/big/dashboard", nil)
	absent("dashboard.avatar", reply, "avatar")
	_, reply = api.call("me", http.MethodGet, "/friends/small/dashboard", nil)
	present("dashboard.avatar", reply, "avatar")

	// No response to another member contains the oversized bytes at all.
	needle := base64.StdEncoding.EncodeToString(oversized)[64:128]
	if strings.Contains(want, needle) {
		t.Fatal("test pictures are not distinguishable")
	}
	for _, c := range [][2]string{{"me", "/friends"}, {"me", "/wall"}, {"host", "/friends/me/wall"}, {"me", "/friends/host/dashboard"}, {"me", "/friends/big/dashboard"}} {
		if _, _, body := api.rawCall(c[0], http.MethodGet, c[1], ""); strings.Contains(body, needle) {
			t.Errorf("GET %s as %s carries the oversized picture", c[1], c[0])
		}
	}

	// The owner still gets their own, to see and replace it.
	if _, reply := api.call("big", http.MethodGet, "/avatar", nil); reply["avatar"] != dataURL("image/png", oversized) {
		t.Fatal("the owner of an oversized picture can no longer read it")
	}
	// Replacing it with one inside the cap makes it visible to friends again.
	if code, reply := api.call("big", http.MethodPut, "/avatar", map[string]any{"image": dataURL("image/png", ordinary)}); code != http.StatusOK {
		t.Fatalf("replacing an oversized picture: %d %v", code, reply["_raw"])
	}
	_, reply = api.call("me", http.MethodGet, "/friends", nil)
	friends, _ = reply["friends"].(map[string]any)
	present("friends.accepted after replacing", entry(t, friends["accepted"], "userId", "big"), "avatar")
}

func widgetSymbols(reply map[string]any) string {
	out := []string{}
	rows, _ := reply["widgets"].([]any)
	for _, row := range rows {
		if m, ok := row.(map[string]any); ok {
			out = append(out, fmt.Sprint(m["id"], "=", m["symbol"]))
		}
	}
	return fmt.Sprint(out)
}

// A shared widget's symbol is used by the friend's page as a lookup key. A
// name every JavaScript object already has ("constructor", "__proto__") made
// that page fail, so such a symbol is refused on save and, for documents
// stored before the rule, left out of what a friend is sent.
func TestWidgetSymbolIsCheckedOnSaveAndOnAFriendsRead(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "owner", "viewer")
	storetest.Befriend(t, api.fixtures, "owner", "viewer", "accepted")

	good := []map[string]any{
		{"id": "a", "type": "asset", "symbol": "BTC", "shared": true},
		{"id": "b", "type": "asset", "symbol": "xyz:XYZ100", "shared": true},
		{"id": "c", "type": "asset", "symbol": "@107", "shared": true},
		{"id": "d", "type": "asset", "symbol": "k_PEPE-1", "shared": true},
		{"id": "e", "type": "transits", "shared": true}, // no symbol at all
		{"id": "f", "type": "asset", "symbol": strings.Repeat("A", 16), "shared": true},
	}
	if code, reply := api.call("owner", http.MethodPut, "/prefs", map[string]any{"widgets": good}); code != http.StatusOK {
		t.Fatalf("ordinary symbols: %d %v", code, reply["_raw"])
	}
	stored := api.scalar(`SELECT dashboard_prefs::text FROM users WHERE id = 'owner'`)

	for _, symbol := range []string{
		"constructor", "prototype", "__proto__", "toString", "valueOf", "hasOwnProperty",
		"toLocaleString", "isPrototypeOf", "__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__",
		"BTC USD", "BTC/USD", "<img>", "a.b", "é", " BTC", "BTC\n", strings.Repeat("A", 17),
	} {
		for _, kind := range []string{"asset", "transits"} {
			doc := map[string]any{"widgets": []map[string]any{
				{"id": "ok", "type": "asset", "symbol": "ETH", "shared": true},
				{"id": "bad", "type": kind, "symbol": symbol, "shared": true},
			}}
			code, reply := api.call("owner", http.MethodPut, "/prefs", doc)
			if code != http.StatusBadRequest || reply["code"] != "BAD_REQUEST" || reply["error"] != "invalid widget" {
				t.Errorf("%s widget with symbol %q: %d %v", kind, symbol, code, reply["_raw"])
			}
		}
	}
	if now := api.scalar(`SELECT dashboard_prefs::text FROM users WHERE id = 'owner'`); now != stored {
		t.Fatalf("a refused save changed the stored document:\n%s\n%s", stored, now)
	}

	code, reply := api.call("viewer", http.MethodGet, "/friends/owner/dashboard", nil)
	if want := "[a=BTC b=xyz:XYZ100 c=@107 d=k_PEPE-1 e= f=AAAAAAAAAAAAAAAA]"; code != http.StatusOK || widgetSymbols(reply) != want {
		t.Fatalf("dashboard: %d %s, want %s", code, widgetSymbols(reply), want)
	}

	// A document stored before the rule existed.
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET dashboard_prefs = $1 WHERE id = 'owner'`,
		`{"widgets":[
			{"id":"1","type":"asset","symbol":"constructor","shared":true},
			{"id":"2","type":"asset","symbol":"SOL","shared":true},
			{"id":"3","type":"asset","symbol":"__proto__","shared":true},
			{"id":"4","type":"transits","symbol":"toString","shared":true},
			{"id":"5","type":"asset","symbol":"BTC/USD","shared":true},
			{"id":"6","type":"kabbalah-basics","shared":true},
			{"id":"7","type":"asset","symbol":"AAAAAAAAAAAAAAAAA","shared":true},
			{"id":"8","type":"asset","symbol":"toLocaleString","shared":true},
			{"id":"9","type":"asset","symbol":"__lookupGetter__","shared":true}
		]}`); err != nil {
		t.Fatal(err)
	}
	code, reply = api.call("viewer", http.MethodGet, "/friends/owner/dashboard", nil)
	if want := "[2=SOL 6=]"; code != http.StatusOK || widgetSymbols(reply) != want {
		t.Fatalf("dashboard over an old document: %d %s, want %s", code, widgetSymbols(reply), want)
	}
	for _, name := range []string{"constructor", "__proto__", "toString", "BTC/USD", "toLocaleString", "__lookupGetter__"} {
		if strings.Contains(fmt.Sprint(reply["_raw"]), name) {
			t.Errorf("the friend was still sent %q", name)
		}
	}
}

// "Sent" when the lookup itself failed told the member a request went out
// when nothing was even looked up. A failed lookup is not "no such nick"
// either: the member would be told their friend has no account.
func TestFriendRequestReportsAFailedLookup(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "sender", "target")
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Target' WHERE id = 'target'`); err != nil {
		t.Fatal(err)
	}
	// Stand-in for the database failing mid-request: the nick column is gone,
	// so the lookup is an error rather than "no such member".
	if _, err := api.fixtures.Exec(ctx, `ALTER TABLE users RENAME COLUMN nick TO nick_gone`); err != nil {
		t.Fatal(err)
	}
	for _, nick := range []string{"Target", "nobody-here", "seeker-ab12"} {
		code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": nick})
		if code != http.StatusInternalServerError || reply["code"] != "DB_ERROR" || reply["success"] != nil {
			t.Errorf("%s with the lookup failing: %d %v", nick, code, reply["_raw"])
		}
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships`); n != 0 {
		t.Fatalf("%d requests were created by a failed lookup", n)
	}

	// With the database back, an unknown nick is told so and a known one
	// goes through.
	if _, err := api.fixtures.Exec(ctx, `ALTER TABLE users RENAME COLUMN nick_gone TO nick`); err != nil {
		t.Fatal(err)
	}
	for _, nick := range []string{"nobody-here", "seeker-ab12"} {
		code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": nick})
		if code != http.StatusNotFound || reply["code"] != "NO_SUCH_NICK" {
			t.Errorf("%s: %d %v", nick, code, reply["_raw"])
		}
	}
	if code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": "Target"}); code != http.StatusOK || reply["result"] != "sent" {
		t.Errorf("Target: %d %v", code, reply["_raw"])
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender' AND addressee_id = 'target'`); n != 1 {
		t.Fatalf("%d requests to the known member, want 1", n)
	}
}

// "seeker-xxxx" is the last four characters of an id, so two members without
// a nick can share one. A handle that fits more than one member reaches none
// of them, and is answered like a nick nobody has.
func TestAnAmbiguousDefaultHandleReachesNobody(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "sender", "known", "user_1_aaaa0000ab12", "user_2_bbbb1111AB12", "user_3_cccc2222ab12", "user_4_dddd3333cd34")
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Known.One' WHERE id = 'known'`); err != nil {
		t.Fatal(err)
	}
	// The third member with that ending chose a nick, so the handle is not
	// theirs: two members still share it.
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Third' WHERE id = 'user_3_cccc2222ab12'`); err != nil {
		t.Fatal(err)
	}
	status, _, known := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"Known.One"}`)
	if status != http.StatusOK || api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender'`) != 1 {
		t.Fatalf("request by nick: %d %s", status, known)
	}

	// A shared handle is answered like a nick nobody has: it reaches no one.
	for _, handle := range []string{"seeker-ab12", "seeker-AB12", "SEEKER-Ab12"} {
		code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": handle})
		if code != http.StatusNotFound || reply["code"] != "NO_SUCH_NICK" {
			t.Fatalf("%s: %d %v", handle, code, reply["_raw"])
		}
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender'`); n != 1 {
		t.Fatalf("%d requests exist, want only the one by nick: a shared handle picked a member", n)
	}

	// A handle only one member answers to still works...
	if s, _, body := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"seeker-cd34"}`); s != http.StatusOK ||
		api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender' AND addressee_id = 'user_4_dddd3333cd34'`) != 1 {
		t.Fatalf("unique handle: %d %s", s, body)
	}
	// ...and the shared one does again once only one member is left with it.
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Second' WHERE id = 'user_2_bbbb1111AB12'`); err != nil {
		t.Fatal(err)
	}
	if s, _, body := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"seeker-ab12"}`); s != http.StatusOK ||
		api.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = 'sender' AND addressee_id = 'user_1_aaaa0000ab12'`) != 1 {
		t.Fatalf("handle that became unique: %d %s", s, body)
	}
}

// proxyLimit is the most the Rust proxy in front of this service relays.
const proxyLimit = 4 << 20

// flood registers n throwaway accounts named prefix0001.., each with the
// largest picture a member may store, and has each send member a request.
// The n-th request is the newest.
func (a *testAPI) flood(prefix string, n int, member string) {
	a.t.Helper()
	ctx := context.Background()
	if _, err := a.fixtures.Exec(ctx,
		`INSERT INTO users (id, email, nick, avatar, avatar_mime)
		 SELECT $1::text || to_char(g, 'FM0000'), $1::text || g || '@example.test', $1::text || '.' || g, $3::bytea, 'image/png'
		 FROM generate_series(1, $2::int) g`, prefix, n, make([]byte, store.MaxAvatarBytes)); err != nil {
		a.t.Fatal(err)
	}
	if _, err := a.fixtures.Exec(ctx,
		`INSERT INTO friendships (id, requester_id, addressee_id, status, created_at)
		 SELECT 'fr_' || $1::text || to_char(g, 'FM0000'), $1::text || to_char(g, 'FM0000'), $3::text, 'pending',
		        NOW() - INTERVAL '1 day' + make_interval(secs => g)
		 FROM generate_series(1, $2::int) g`, prefix, n, member); err != nil {
		a.t.Fatal(err)
	}
}

// Requests are free to send. 150 accounts with full-size pictures used to make
// the friends list larger than the proxy relays, so the member got an error
// instead of the list and could not decline a single one of them.
func TestFriendsListStaysReadableUnderAFloodOfRequests(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "victim", "pal")
	storetest.Befriend(t, api.fixtures, "pal", "victim", "accepted")
	api.flood("sock", 150, "victim")

	status, _, body := api.rawCall("victim", http.MethodGet, "/friends", "")
	if status != http.StatusOK || len(body) > proxyLimit/16 {
		t.Fatalf("friends list under a flood: %d, %d bytes (the proxy relays %d)", status, len(body), proxyLimit)
	}
	if strings.Contains(body, "base64") {
		t.Fatal("a request from a stranger carries a picture")
	}
	_, reply := api.call("victim", http.MethodGet, "/friends", nil)
	friends, _ := reply["friends"].(map[string]any)
	incoming, _ := friends["incoming"].([]any)
	if len(incoming) != 100 {
		t.Fatalf("%d requests listed, want the newest 100", len(incoming))
	}
	newest, _ := incoming[0].(map[string]any)
	if newest["userId"] != "sock0150" || newest["nick"] != "sock.150" || newest["requestId"] != "fr_sock0150" {
		t.Fatalf("the first request listed is %v, want the newest", newest)
	}
	if entry(t, friends["accepted"], "userId", "pal")["nick"] == "" {
		t.Fatal("the member's real friend is missing from the list")
	}

	// What is listed can be declined, and the next ones move up.
	for _, row := range incoming {
		id := row.(map[string]any)["requestId"]
		if code, reply := api.call("victim", http.MethodPost, "/friends/respond", map[string]any{"requestId": id, "accept": false}); code != http.StatusOK || reply["success"] != true {
			t.Fatalf("declining %v: %d %v", id, code, reply["_raw"])
		}
	}
	_, reply = api.call("victim", http.MethodGet, "/friends", nil)
	friends, _ = reply["friends"].(map[string]any)
	if rest, _ := friends["incoming"].([]any); len(rest) != 50 || rest[0].(map[string]any)["userId"] != "sock0050" {
		t.Fatalf("after declining 100 of 150, %d are listed", len(rest))
	}
	// The badge still counts every request that is waiting, listed or not.
	_, reply = api.call("victim", http.MethodGet, "/unread", nil)
	if unread, _ := reply["unread"].(map[string]any); unread["friendRequests"] != float64(50) {
		t.Fatalf("unread: %v", reply["_raw"])
	}
}

// What the member who was declined can read is the same, byte for byte, as
// before the decline. The request used to drop out of their list the moment
// it was declined.
func TestADeclinedFriendRequestIsNotVisibleToItsSender(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "asker", "target", "other")
	for id, nick := range map[string]string{"target": "Target", "other": "Other"} {
		if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = $2 WHERE id = $1`, id, nick); err != nil {
			t.Fatal(err)
		}
	}
	for _, nick := range []string{"Target", "Other"} {
		if code, reply := api.call("asker", http.MethodPost, "/friends/request", map[string]any{"nick": nick}); code != http.StatusOK {
			t.Fatalf("request to %s: %d %v", nick, code, reply["_raw"])
		}
	}
	_, _, before := api.rawCall("asker", http.MethodGet, "/friends", "")
	_, _, unreadBefore := api.rawCall("asker", http.MethodGet, "/unread", "")

	requestID := api.scalar(`SELECT id FROM friendships WHERE requester_id = 'asker' AND addressee_id = 'target'`)
	if code, reply := api.call("target", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("decline: %d %v", code, reply["_raw"])
	}

	if _, _, after := api.rawCall("asker", http.MethodGet, "/friends", ""); after != before {
		t.Fatalf("the decline changed what the sender reads:\nbefore %s\nafter  %s", before, after)
	}
	if _, _, after := api.rawCall("asker", http.MethodGet, "/unread", ""); after != unreadBefore {
		t.Fatalf("the decline changed the sender's unread counts: %s → %s", unreadBefore, after)
	}
	// Sending it again is answered as before and still changes nothing.
	_, _, sent := api.rawCall("asker", http.MethodPost, "/friends/request", `{"nick":"Other"}`)
	if _, _, again := api.rawCall("asker", http.MethodPost, "/friends/request", `{"nick":"Target"}`); again != sent {
		t.Fatalf("asking a member who declined is answered %s, a member who has not answered %s", again, sent)
	}
	if _, _, after := api.rawCall("asker", http.MethodGet, "/friends", ""); after != before {
		t.Fatal("asking again changed what the sender reads")
	}
	// The member who declined is not shown the request any more.
	_, reply := api.call("target", http.MethodGet, "/friends", nil)
	friends, _ := reply["friends"].(map[string]any)
	if in, _ := friends["incoming"].([]any); len(in) != 0 {
		t.Fatalf("the declined request is still listed to the member who declined it: %v", in)
	}
	if out, _ := friends["outgoing"].([]any); len(out) != 0 {
		t.Fatalf("the member who declined has a request listed as sent: %v", out)
	}

	// Withdrawing: the same answer for the declined request and the waiting
	// one, the first time and the second, and both leave the list.
	for attempt, want := range []bool{true, false} {
		_, _, declined := api.rawCall("asker", http.MethodDelete, "/friends/target", "")
		_, _, waiting := api.rawCall("asker", http.MethodDelete, "/friends/other", "")
		if declined != waiting || declined != fmt.Sprintf(`{"success":%v}`, want) {
			t.Fatalf("withdrawal %d: declined request %s, waiting request %s", attempt+1, declined, waiting)
		}
	}
	_, reply = api.call("asker", http.MethodGet, "/friends", nil)
	friends, _ = reply["friends"].(map[string]any)
	if out, _ := friends["outgoing"].([]any); len(out) != 0 {
		t.Fatalf("withdrawn requests are still listed: %v", out)
	}
	// The wait survives the withdrawal: asking again does not reach them.
	if code, _ := api.call("asker", http.MethodPost, "/friends/request", map[string]any{"nick": "Target"}); code != http.StatusOK {
		t.Fatalf("asking again: %d", code)
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE addressee_id = 'target' AND status = 'pending'`); n != 0 {
		t.Fatal("withdrawing a declined request let it be sent again at once")
	}
	_, reply = api.call("asker", http.MethodGet, "/friends", nil)
	friends, _ = reply["friends"].(map[string]any)
	if entry(t, friends["outgoing"], "userId", "target")["requestId"] == requestID {
		t.Fatal("the request sent again is listed under the id of the one that was withdrawn")
	}
}

// atTheLimit is the whole reply to a friend request from a member who already
// has as many waiting as one member may have.
const atTheLimit = `{"error":"You have 50 friend requests waiting. Cancel some to send more.","code":"TOO_MANY_REQUESTS_WAITING"}`

// sentBy is how many requests a member has listed as sent: the waiting ones
// and the declined ones they are shown as waiting.
func (a *testAPI) sentBy(member string) int {
	a.t.Helper()
	return a.count(`SELECT COUNT(*) FROM friendships WHERE requester_id = $1 AND status IN ('pending', 'declined')`, member)
}

// A member with 50 requests waiting is told so, instead of being told "sent"
// for a request that was dropped. The answer comes from their own count
// alone, before anyone is looked up, so it is the same whoever they asked
// for and says nothing about who exists or who declined.
func TestFriendRequestAtTheLimitIsRefusedWhoeverIsAsked(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "sender", "refuser", "fresh1", "fresh2", "fresh3")
	for id, nick := range map[string]string{"sender": "Sender", "refuser": "Refuser", "fresh1": "Fresh.1", "fresh2": "Fresh.2", "fresh3": "Fresh.3"} {
		if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = $2 WHERE id = $1`, id, nick); err != nil {
			t.Fatal(err)
		}
	}
	// 48 requests waiting and one that was declined: 49 on the sender's list.
	if _, err := api.fixtures.Exec(ctx,
		`INSERT INTO users (id, email, nick)
		 SELECT 'to' || g, 'to' || g || '@example.test', 'to.' || g FROM generate_series(1, 48) g`); err != nil {
		t.Fatal(err)
	}
	if _, err := api.fixtures.Exec(ctx,
		`INSERT INTO friendships (id, requester_id, addressee_id, status)
		 SELECT 'fr_sender_to' || g, 'sender', 'to' || g, 'pending' FROM generate_series(1, 48) g`); err != nil {
		t.Fatal(err)
	}
	storetest.Befriend(t, api.fixtures, "sender", "refuser", "pending")
	if code, reply := api.call("refuser", http.MethodPost, "/friends/respond", map[string]any{"requestId": "fr_sender_refuser", "accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("decline: %d %v", code, reply["_raw"])
	}
	ask := func(nick string) string {
		t.Helper()
		status, ctype, body := api.rawCall("sender", http.MethodPost, "/friends/request", `{"nick":"`+nick+`"}`)
		return fmt.Sprint(status, " ", ctype, " ", body)
	}
	const sent = `200 application/json; charset=utf-8 {"result":"sent","success":true}`
	const refused = `429 application/json; charset=utf-8 ` + atTheLimit

	const unknown = `404 application/json; charset=utf-8 {"error":"no member can be found by that nick","code":"NO_SUCH_NICK"}`

	// One short of the limit, a member already asked and the member who
	// declined are answered "sent" as always, and a nick nobody has is told so.
	for nick, want := range map[string]string{"nobody-here": unknown, "to.7": sent, "Refuser": sent, "seeker-ffff": unknown} {
		if got := ask(nick); got != want || api.sentBy("sender") != 49 {
			t.Fatalf("at 49, asking %s: %s (%d listed)", nick, got, api.sentBy("sender"))
		}
	}
	if got := ask("Fresh.1"); got != sent || api.sentBy("sender") != 50 {
		t.Fatalf("the 50th request: %s (%d listed)", got, api.sentBy("sender"))
	}

	// At the limit the answer is one and the same for a member who exists, a
	// nick nobody has, a member already asked, the member who declined, a
	// default handle and the sender's own nick — and nothing is stored.
	rows := api.scalar(`SELECT string_agg(id || ':' || status, ',' ORDER BY id) FROM friendships`)
	for _, nick := range []string{"Fresh.2", "nobody-here", "to.7", "Fresh.1", "Refuser", "seeker-ffff", "Sender"} {
		if got := ask(nick); got != refused {
			t.Fatalf("at the limit, asking %s: %s\nwant %s", nick, got, refused)
		}
	}
	if now := api.scalar(`SELECT string_agg(id || ':' || status, ',' ORDER BY id) FROM friendships`); now != rows {
		t.Fatal("a refused request changed what is stored")
	}
	// A request that is malformed is still told so: that depends on the
	// request alone.
	if code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"email": "a@example.test"}); code != http.StatusBadRequest || reply["code"] != "EMAIL_NOT_SUPPORTED" {
		t.Fatalf("an email at the limit: %d %v", code, reply["_raw"])
	}
	if code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": "  "}); code != http.StatusBadRequest || reply["code"] != "BAD_REQUEST" {
		t.Fatalf("a blank nick at the limit: %d %v", code, reply["_raw"])
	}

	// Cancelling one makes room for one — a waiting request, or the declined
	// one, which the sender cannot tell apart.
	for _, c := range []struct{ member, requestID, next string }{
		{"to3", "fr_sender_to3", "Fresh.2"},
		{"refuser", "fr_sender_refuser", "Fresh.3"},
	} {
		if _, _, body := api.rawCall("sender", http.MethodDelete, "/friends/"+c.member+"?request="+c.requestID, ""); body != `{"success":true}` {
			t.Fatalf("cancel the request to %s: %s", c.member, body)
		}
		if got := ask("nobody-here"); got != unknown || api.sentBy("sender") != 49 {
			t.Fatalf("with room again, asking a nick nobody has: %s (%d listed)", got, api.sentBy("sender"))
		}
		if got := ask(c.next); got != sent || api.sentBy("sender") != 50 {
			t.Fatalf("with room again, asking %s: %s (%d listed)", c.next, got, api.sentBy("sender"))
		}
		if got := ask("nobody-here"); got != refused {
			t.Fatalf("full again: %s", got)
		}
	}

	// The limit is the sender's. Others can still ask the sender.
	if code, reply := api.call("fresh3", http.MethodPost, "/friends/request", map[string]any{"nick": "to.1"}); code != http.StatusOK || reply["result"] != "sent" {
		t.Fatalf("another member's request: %d %v", code, reply["_raw"])
	}

	// If the count itself cannot be read, that is an error, not "sent" and
	// not "too many".
	if _, err := api.fixtures.Exec(ctx, `ALTER TABLE friendships RENAME TO friendships_gone`); err != nil {
		t.Fatal(err)
	}
	if code, reply := api.call("sender", http.MethodPost, "/friends/request", map[string]any{"nick": "nobody-here"}); code != http.StatusInternalServerError || reply["code"] != "DB_ERROR" {
		t.Fatalf("with the count failing: %d %v", code, reply["_raw"])
	}
}

// Many requests at once from a member five short of the limit: five are
// stored, never more. Each is answered "sent" or told the limit is reached,
// and none fails.
func TestSimultaneousFriendRequestsCannotPassTheLimit(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "sender")
	if _, err := api.fixtures.Exec(ctx,
		`INSERT INTO users (id, email, nick)
		 SELECT 'to' || g, 'to' || g || '@example.test', 'to.' || g FROM generate_series(1, 70) g`); err != nil {
		t.Fatal(err)
	}
	if _, err := api.fixtures.Exec(ctx,
		`INSERT INTO friendships (id, requester_id, addressee_id, status)
		 SELECT 'fr_sender_to' || g, 'sender', 'to' || g, 'pending' FROM generate_series(1, 45) g`); err != nil {
		t.Fatal(err)
	}
	const callers = 20
	codes := make([]int, callers)
	bodies := make([]string, callers)
	start := make(chan struct{})
	var wg sync.WaitGroup
	for i := 0; i < callers; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			req := httptest.NewRequest(http.MethodPost, "/api/social/friends/request", strings.NewReader(fmt.Sprintf(`{"nick":"to.%d"}`, 46+i)))
			req.Header.Set("Content-Type", "application/json")
			req.Header.Set("x-test-user", "sender")
			w := httptest.NewRecorder()
			<-start
			api.router.ServeHTTP(w, req)
			codes[i], bodies[i] = w.Code, w.Body.String()
		}(i)
	}
	close(start)
	wg.Wait()
	for i := range codes {
		ok := codes[i] == http.StatusOK && bodies[i] == `{"result":"sent","success":true}`
		limited := codes[i] == http.StatusTooManyRequests && bodies[i] == atTheLimit
		if !ok && !limited {
			t.Fatalf("caller %d: %d %s", i, codes[i], bodies[i])
		}
	}
	if n := api.sentBy("sender"); n != 50 {
		t.Fatalf("%d requests listed after %d at once from 45, want exactly 50", n, callers)
	}
}

// Everything the member whose chart-comparison request was declined can read
// stays, byte for byte, what it was while the request was waiting; and every
// step they can take is answered as it is for a request that is waiting.
func TestADeclinedSynastryRequestIsNotVisibleToItsSender(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "asker", "decliner", "silent")
	storetest.Befriend(t, api.fixtures, "asker", "decliner", "accepted")
	storetest.Befriend(t, api.fixtures, "silent", "asker", "accepted")
	// reads is everything the asker can fetch about the friend.
	reads := func(friend string) string {
		t.Helper()
		_, _, state := api.rawCall("asker", http.MethodGet, "/friends/"+friend+"/synastry", "")
		_, reply := api.call("asker", http.MethodGet, "/friends", nil)
		friends, _ := reply["friends"].(map[string]any)
		_, _, unread := api.rawCall("asker", http.MethodGet, "/unread", "")
		_, _, days := api.rawCall("asker", http.MethodGet, "/friends/"+friend+"/best-days", "")
		return fmt.Sprint(state, " | ", entry(t, friends["accepted"], "userId", friend)["synastry"], " | ", unread, " | ", days)
	}
	// same takes one step against both friends and requires the same answer
	// and the same readable state afterwards.
	same := func(step, method, path string) {
		t.Helper()
		_, _, declined := api.rawCall("asker", method, "/friends/decliner"+path, "{}")
		_, _, waiting := api.rawCall("asker", method, "/friends/silent"+path, "{}")
		if declined != waiting {
			t.Fatalf("%s: answered %s for the declined request and %s for the waiting one", step, declined, waiting)
		}
		if d, w := reads("decliner"), reads("silent"); d != w {
			t.Fatalf("after %s the declined request reads\n%s\nand the waiting one\n%s", step, d, w)
		}
	}

	same("the first request", http.MethodPost, "/synastry/request")
	before := reads("decliner")
	if !strings.Contains(before, `"consent":{"requestedBy":"you","status":"pending"}`) || !strings.Contains(before, "pending-out") {
		t.Fatalf("a waiting request reads %s", before)
	}

	if code, reply := api.call("decliner", http.MethodPost, "/friends/asker/synastry/respond", map[string]any{"accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("decline: %d %v", code, reply["_raw"])
	}
	if after := reads("decliner"); after != before {
		t.Fatalf("the decline changed what the sender reads:\nbefore %s\nafter  %s", before, after)
	}
	// The member who declined is shown their own decline, as before.
	_, reply := api.call("decliner", http.MethodGet, "/friends/asker/synastry", nil)
	if consent, _ := reply["consent"].(map[string]any); consent["status"] != "declined" || consent["requestedBy"] != "them" {
		t.Fatalf("the member who declined reads %v", reply["_raw"])
	}
	_, reply = api.call("decliner", http.MethodGet, "/friends", nil)
	friends, _ := reply["friends"].(map[string]any)
	if got := entry(t, friends["accepted"], "userId", "asker")["synastry"]; got != "declined" {
		t.Fatalf("the member who declined is listed %v", got)
	}

	same("asking again", http.MethodPost, "/synastry/request")
	same("cancelling", http.MethodDelete, "/synastry")
	if got := reads("decliner"); !strings.Contains(got, `"consent":{"requestedBy":"","status":"none"}`) {
		t.Fatalf("after cancelling the sender reads %s", got)
	}
	same("cancelling again", http.MethodDelete, "/synastry")
	same("asking after cancelling", http.MethodPost, "/synastry/request")
	if after := reads("decliner"); after != before {
		t.Fatalf("asking again after cancelling reads\n%s\nwant what a waiting request read\n%s", after, before)
	}

	// None of it reached the member who declined, whose "no" still stands.
	if n := api.count(`SELECT COUNT(*) FROM synastry_consents WHERE requested_by = 'asker' AND status = 'pending' AND user_lo IN ('asker','decliner') AND user_hi IN ('asker','decliner')`); n != 0 {
		t.Fatal("the member who declined was asked again inside the wait")
	}
	_, reply = api.call("decliner", http.MethodGet, "/unread", nil)
	if unread, _ := reply["unread"].(map[string]any); unread["synastryRequests"] != float64(0) {
		t.Fatalf("the member who declined has unread requests: %v", reply["_raw"])
	}
	_, reply = api.call("decliner", http.MethodGet, "/friends/asker/synastry", nil)
	if consent, _ := reply["consent"].(map[string]any); consent["status"] != "declined" || consent["requestedBy"] != "them" {
		t.Fatalf("the member who declined now reads %v", reply["_raw"])
	}
}

func wallAuthors(reply map[string]any) string {
	out := []string{}
	rows, _ := reply["comments"].([]any)
	for _, row := range rows {
		if m, ok := row.(map[string]any); ok {
			out = append(out, fmt.Sprint(m["authorId"], ":", m["body"]))
		}
	}
	return fmt.Sprint(out)
}

// A wall shows each comment with its author's CURRENT nick and picture. After
// a friendship ended, the comments stayed, so each of the two could go on
// watching the other's name and face change on their own wall.
func TestUnfriendingTakesThePairsCommentsOffBothWalls(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "ann", "bob", "cyd")
	storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")
	storetest.Befriend(t, api.fixtures, "cyd", "ann", "accepted")
	storetest.Befriend(t, api.fixtures, "bob", "cyd", "accepted")
	post := func(author, wall, body string) {
		t.Helper()
		if code, reply := api.call(author, http.MethodPost, "/friends/"+wall+"/wall", map[string]any{"body": body}); code != http.StatusOK {
			t.Fatalf("%s on %s's wall: %d %v", author, wall, code, reply["_raw"])
		}
	}
	post("bob", "ann", "bob-on-ann")
	post("cyd", "ann", "cyd-on-ann")
	post("ann", "bob", "ann-on-bob")
	post("cyd", "bob", "cyd-on-bob")
	post("ann", "cyd", "ann-on-cyd")
	post("bob", "cyd", "bob-on-cyd")

	if code, reply := api.call("bob", http.MethodDelete, "/friends/ann", nil); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("unfriend: %d %v", code, reply["_raw"])
	}
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'BobsNewName', avatar = $1, avatar_mime = 'image/png' WHERE id = 'bob'`, []byte{1, 2, 3}); err != nil {
		t.Fatal(err)
	}

	// Each one's own wall no longer has anything of the other.
	for owner, want := range map[string]string{"ann": "[cyd:cyd-on-ann]", "bob": "[cyd:cyd-on-bob]"} {
		code, reply := api.call(owner, http.MethodGet, "/wall", nil)
		if code != http.StatusOK || wallAuthors(reply) != want {
			t.Fatalf("%s's wall after the friendship ended: %d %s, want %s", owner, code, wallAuthors(reply), want)
		}
		if raw := fmt.Sprint(reply["_raw"]); strings.Contains(raw, "BobsNewName") || strings.Contains(raw, "AQID") {
			t.Fatalf("%s's wall still follows bob: %s", owner, raw)
		}
	}
	// Their friend in common sees the same on both walls, and keeps both of
	// their comments on its own.
	for wall, want := range map[string]string{"ann": "[cyd:cyd-on-ann]", "bob": "[cyd:cyd-on-bob]"} {
		if _, reply := api.call("cyd", http.MethodGet, "/friends/"+wall+"/wall", nil); wallAuthors(reply) != want {
			t.Fatalf("%s's wall as cyd sees it: %s, want %s", wall, wallAuthors(reply), want)
		}
	}
	if _, reply := api.call("cyd", http.MethodGet, "/wall", nil); wallAuthors(reply) != "[bob:bob-on-cyd ann:ann-on-cyd]" {
		t.Fatalf("cyd's own wall: %s", wallAuthors(reply))
	}
	// The comments are gone, not hidden: nothing of the pair is stored.
	if n := api.count(`SELECT COUNT(*) FROM profile_comments
	                   WHERE (profile_id = 'ann' AND author_id = 'bob') OR (profile_id = 'bob' AND author_id = 'ann')`); n != 0 {
		t.Fatalf("%d comments between the two are still stored", n)
	}
	if n := api.count(`SELECT COUNT(*) FROM profile_comments`); n != 4 {
		t.Fatalf("%d comments left in all, want the 4 that involve cyd", n)
	}
}

// One author on one wall: 20 comments in any hour and 200 in all.
func TestWallCommentsByOneAuthorAreLimited(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "owner", "writer", "other", "second")
	storetest.Befriend(t, api.fixtures, "owner", "writer", "accepted")
	storetest.Befriend(t, api.fixtures, "other", "owner", "accepted")
	storetest.Befriend(t, api.fixtures, "second", "writer", "accepted")
	post := func(author, wall string) (int, map[string]any) {
		t.Helper()
		return api.call(author, http.MethodPost, "/friends/"+wall+"/wall", map[string]any{"body": "hello"})
	}
	stored := func() int {
		return api.count(`SELECT COUNT(*) FROM profile_comments WHERE profile_id = 'owner' AND author_id = 'writer'`)
	}

	for n := 1; n <= 20; n++ {
		if code, reply := post("writer", "owner"); code != http.StatusOK || reply["id"] == nil {
			t.Fatalf("comment %d: %d %v", n, code, reply["_raw"])
		}
	}
	code, reply := post("writer", "owner")
	if code != http.StatusTooManyRequests || reply["code"] != "WALL_RATE_LIMITED" || reply["error"] == "" || stored() != 20 {
		t.Fatalf("comment 21 within the hour: %d %v, %d stored", code, reply["_raw"], stored())
	}
	// The limit is per author and per wall.
	if code, reply := post("other", "owner"); code != http.StatusOK {
		t.Fatalf("another author on the same wall: %d %v", code, reply["_raw"])
	}
	if code, reply := post("writer", "second"); code != http.StatusOK {
		t.Fatalf("the same author on another wall: %d %v", code, reply["_raw"])
	}
	// It is a rolling hour: when the oldest comment is over an hour old,
	// there is room for one more.
	if _, err := api.fixtures.Exec(ctx,
		`UPDATE profile_comments SET created_at = NOW() - INTERVAL '61 minutes'
		 WHERE id = (SELECT id FROM profile_comments WHERE profile_id = 'owner' AND author_id = 'writer' ORDER BY created_at LIMIT 1)`); err != nil {
		t.Fatal(err)
	}
	if code, reply := post("writer", "owner"); code != http.StatusOK {
		t.Fatalf("after the oldest comment left the hour: %d %v", code, reply["_raw"])
	}
	if code, _ := post("writer", "owner"); code != http.StatusTooManyRequests {
		t.Fatalf("and the one after that: %d", code)
	}

	// 200 in all, however slowly they were written.
	if _, err := api.fixtures.Exec(ctx, `UPDATE profile_comments SET created_at = NOW() - INTERVAL '2 days' WHERE author_id = 'writer' AND profile_id = 'owner'`); err != nil {
		t.Fatal(err)
	}
	if _, err := api.fixtures.Exec(ctx,
		`INSERT INTO profile_comments (id, profile_id, author_id, body, created_at)
		 SELECT 'old_' || g, 'owner', 'writer', 'old', NOW() - INTERVAL '3 days' FROM generate_series(1, $1::int) g`, 200-stored()); err != nil {
		t.Fatal(err)
	}
	code, reply = post("writer", "owner")
	if code != http.StatusTooManyRequests || reply["code"] != "WALL_FULL" || reply["error"] == "" || stored() != 200 {
		t.Fatalf("comment 201: %d %v, %d stored", code, reply["_raw"], stored())
	}
	// Deleting one makes room for one.
	if code, reply := api.call("writer", http.MethodDelete, "/wall/old_1", nil); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("delete: %d %v", code, reply["_raw"])
	}
	if code, reply := post("writer", "owner"); code != http.StatusOK || stored() != 200 {
		t.Fatalf("after deleting one: %d %v, %d stored", code, reply["_raw"], stored())
	}
}

// pairState is everything stored between two members: the friendship rows,
// the consent row and the comments on each other's walls.
func (a *testAPI) pairState(x, y string) string {
	a.t.Helper()
	rows := a.scalar(`SELECT COALESCE(string_agg(id || ':' || requester_id || '>' || addressee_id || ':' || status, ',' ORDER BY id), 'none')
	                  FROM friendships
	                  WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)`, x, y)
	consent := a.scalar(`SELECT COALESCE(MAX(status), 'none') FROM synastry_consents
	                     WHERE (user_lo = $1 AND user_hi = $2) OR (user_lo = $2 AND user_hi = $1)`, x, y)
	comments := a.count(`SELECT COUNT(*) FROM profile_comments
	                     WHERE (profile_id = $1 AND author_id = $2) OR (profile_id = $2 AND author_id = $1)`, x, y)
	return fmt.Sprintf("rows[%s] consent[%s] comments[%d]", rows, consent, comments)
}

// "Cancel" beside a request the member sent names that request. If the other
// member has accepted it in the meantime, there is no request left to cancel,
// and the friendship that came of it — with its chart comparison and its wall
// comments — must not be what gets removed instead.
func TestCancellingASentRequestNeverRemovesAFriendship(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob")
	if _, err := api.fixtures.Exec(context.Background(), `UPDATE users SET nick = 'Bob' WHERE id = 'bob'`); err != nil {
		t.Fatal(err)
	}
	if code, reply := api.call("ann", http.MethodPost, "/friends/request", map[string]any{"nick": "Bob"}); code != http.StatusOK {
		t.Fatalf("request: %d %v", code, reply["_raw"])
	}
	// Ann's page now holds this id beside a Cancel control.
	requestID := api.scalar(`SELECT id FROM friendships WHERE requester_id = 'ann' AND addressee_id = 'bob'`)

	// Meanwhile Bob accepts, and the two of them use the friendship.
	if code, reply := api.call("bob", http.MethodPost, "/friends/respond", map[string]any{"requestId": requestID, "accept": true}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("accept: %d %v", code, reply["_raw"])
	}
	if code, reply := api.call("bob", http.MethodPost, "/friends/ann/synastry/request", nil); code != http.StatusOK || reply["result"] != "requested" {
		t.Fatalf("synastry request: %d %v", code, reply["_raw"])
	}
	if code, reply := api.call("ann", http.MethodPost, "/friends/bob/synastry/request", nil); code != http.StatusOK || reply["result"] != "accepted" {
		t.Fatalf("synastry accept: %d %v", code, reply["_raw"])
	}
	for author, wall := range map[string]string{"ann": "bob", "bob": "ann"} {
		if code, reply := api.call(author, http.MethodPost, "/friends/"+wall+"/wall", map[string]any{"body": "hello"}); code != http.StatusOK {
			t.Fatalf("%s on %s's wall: %d %v", author, wall, code, reply["_raw"])
		}
	}
	before := api.pairState("ann", "bob")
	if want := "rows[" + requestID + ":ann>bob:accepted] consent[accepted] comments[2]"; before != want {
		t.Fatalf("setup: %s, want %s", before, want)
	}

	// Ann, whose list still shows the request as waiting, presses Cancel.
	status, _, body := api.rawCall("ann", http.MethodDelete, "/friends/bob?request="+requestID, "")
	if status != http.StatusOK || body != `{"success":false}` {
		t.Fatalf("cancelling a request that was accepted meanwhile: %d %s", status, body)
	}
	if after := api.pairState("ann", "bob"); after != before {
		t.Fatalf("Cancel on an accepted request changed what is stored:\nbefore %s\nafter  %s", before, after)
	}
	// Neither does it for Bob, for whom this id was never a request he sent.
	if _, _, body := api.rawCall("bob", http.MethodDelete, "/friends/ann?request="+requestID, ""); body != `{"success":false}` || api.pairState("ann", "bob") != before {
		t.Fatalf("the addressee cancelling by the request's id: %s, %s", body, api.pairState("ann", "bob"))
	}
	// An id that is named but empty is still a cancel, of nothing — never a
	// fall back to removing the friend.
	for _, query := range []string{"?request=", "?request=fr_0_nothing", "?request=" + requestID + "x", "?request=" + strings.Repeat("9", 300)} {
		if _, _, body := api.rawCall("ann", http.MethodDelete, "/friends/bob"+query, ""); body != `{"success":false}` || api.pairState("ann", "bob") != before {
			t.Fatalf("DELETE /friends/bob%s: %s, %s", query, body, api.pairState("ann", "bob"))
		}
	}

	// Without the query the route is the unfriend it always was.
	if _, _, body := api.rawCall("ann", http.MethodDelete, "/friends/bob", ""); body != `{"success":true}` {
		t.Fatalf("unfriend: %s", body)
	}
	if after := api.pairState("ann", "bob"); after != "rows[none] consent[none] comments[0]" {
		t.Fatalf("after an unfriend: %s", after)
	}
}

// What Cancel does do: remove a request that is waiting, and withdraw one that
// was declined (which the sender cannot tell from a waiting one) while keeping
// its wait. It acts on the one request named, sent by the caller to that
// member, and on nothing else.
func TestCancellingASentRequestByItsID(t *testing.T) {
	api := newTestAPI(t)
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "ann", "waiting", "declined", "asker", "other")
	storetest.Befriend(t, api.fixtures, "ann", "waiting", "pending")
	storetest.Befriend(t, api.fixtures, "ann", "declined", "pending")
	storetest.Befriend(t, api.fixtures, "asker", "ann", "pending") // a request ann RECEIVED
	storetest.Befriend(t, api.fixtures, "ann", "other", "pending")
	if code, reply := api.call("declined", http.MethodPost, "/friends/respond", map[string]any{"requestId": "fr_ann_declined", "accept": false}); code != http.StatusOK || reply["success"] != true {
		t.Fatalf("decline: %d %v", code, reply["_raw"])
	}
	declinedAt := api.scalar(`SELECT responded_at::text FROM friendships WHERE id = 'fr_ann_declined'`)
	cancel := func(member, requestID string) string {
		t.Helper()
		status, _, body := api.rawCall("ann", http.MethodDelete, "/friends/"+member+"?request="+requestID, "")
		if status != http.StatusOK {
			t.Fatalf("cancel %s to %s: %d %s", requestID, member, status, body)
		}
		return body
	}
	everything := func() string {
		return api.scalar(`SELECT string_agg(id || ':' || status, ',' ORDER BY id) FROM friendships`)
	}
	start := everything()

	// Nothing happens for an id that is not a request ann sent to that member:
	for name, try := range map[string][2]string{
		"an id that does not exist":                  {"waiting", "fr_ann_nobody"},
		"her request to someone else":                {"waiting", "fr_ann_other"},
		"a request she received, from its sender":    {"asker", "fr_asker_ann"},
		"a request she received, under another name": {"waiting", "fr_asker_ann"},
		"a member she has nothing with":              {"nobody", "fr_ann_waiting"},
		"herself":                                    {"ann", "fr_ann_waiting"},
	} {
		if body := cancel(try[0], try[1]); body != `{"success":false}` || everything() != start {
			t.Fatalf("%s: %s, rows now %s", name, body, everything())
		}
	}

	// The waiting request and the declined one answer alike, twice over.
	for attempt, want := range []string{`{"success":true}`, `{"success":false}`} {
		if w, d := cancel("waiting", "fr_ann_waiting"), cancel("declined", "fr_ann_declined"); w != want || d != want {
			t.Fatalf("cancel %d: waiting request %s, declined request %s, want %s for both", attempt+1, w, d, want)
		}
	}
	if got := everything(); got != "fr_ann_declined:withdrawn,fr_ann_other:pending,fr_asker_ann:pending" {
		t.Fatalf("rows after cancelling: %s", got)
	}
	// The declined one keeps the time of its decline, and with it the wait.
	if at := api.scalar(`SELECT responded_at::text FROM friendships WHERE id = 'fr_ann_declined'`); at != declinedAt {
		t.Fatalf("the decline moved from %s to %s", declinedAt, at)
	}
	_, reply := api.call("ann", http.MethodGet, "/friends", nil)
	friends, _ := reply["friends"].(map[string]any)
	if out, _ := friends["outgoing"].([]any); len(out) != 1 || out[0].(map[string]any)["userId"] != "other" {
		t.Fatalf("ann's sent requests after cancelling two of three: %v", out)
	}
	if _, err := api.fixtures.Exec(ctx, `UPDATE users SET nick = 'Declined' WHERE id = 'declined'`); err != nil {
		t.Fatal(err)
	}
	if code, _ := api.call("ann", http.MethodPost, "/friends/request", map[string]any{"nick": "Declined"}); code != http.StatusOK {
		t.Fatalf("asking again: %d", code)
	}
	if n := api.count(`SELECT COUNT(*) FROM friendships WHERE addressee_id = 'declined' AND status = 'pending'`); n != 0 {
		t.Fatal("cancelling a declined request by its id let it be sent again at once")
	}
}
