package httpapi

import (
	"bytes"
	"context"
	"encoding/json"
	"log"
	"net/http"
	"os"
	"strings"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

// strictCase is one route that takes a JSON body: the body today's web app
// sends, which must keep working, and the code the route answers a body it
// does not accept with.
type strictCase struct {
	name, method, path string
	body               string
	code               string // the route's usual 400 code
}

// withField adds one field the service does not expect to a JSON object.
func withField(t *testing.T, body string) string {
	t.Helper()
	if !strings.HasPrefix(body, "{") {
		t.Fatalf("not an object: %s", body)
	}
	if body == "{}" {
		return `{"unexpectedField":1}`
	}
	return `{"unexpectedField":1,` + body[1:]
}

func strictFixture(t *testing.T) (*testAPI, []strictCase) {
	t.Helper()
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "me", "pal", "asker", "chosen")
	storetest.Befriend(t, api.fixtures, "me", "pal", "accepted")
	storetest.Befriend(t, api.fixtures, "asker", "me", "pending")
	if _, err := api.fixtures.Exec(context.Background(), `UPDATE users SET nick = 'luna.moon' WHERE id = 'chosen'`); err != nil {
		t.Fatal(err)
	}
	picture, _ := json.Marshal(dataURL("image/png", fakeImage(t, "image/png", 256)))
	return api, []strictCase{
		{"prefs", http.MethodPut, "/prefs",
			`{"widgets":[{"id":"w1","type":"asset","symbol":"BTC","shared":true},{"id":"w2","type":"transits","shared":false}],` +
				`"profile":{"headline":"hi","aboutMe":"me","whoToMeet":"you","interests":{"music":"jazz"},"frequency":"432Hz"},"top8":["pal"]}`,
			"BAD_REQUEST"},
		{"friend request", http.MethodPost, "/friends/request", `{"nick":"luna.moon"}`, "BAD_REQUEST"},
		{"friend answer", http.MethodPost, "/friends/respond", `{"requestId":"fr_asker_me","accept":false}`, "BAD_REQUEST"},
		{"seen", http.MethodPost, "/seen", `{"scope":"wall"}`, "BAD_REQUEST"},
		{"wall comment", http.MethodPost, "/friends/pal/wall", `{"body":"hello"}`, "BAD_REQUEST"},
		{"synastry request", http.MethodPost, "/friends/pal/synastry/request", `{}`, "BAD_REQUEST"},
		{"synastry answer", http.MethodPost, "/friends/pal/synastry/respond", `{"accept":false}`, "BAD_REQUEST"},
		{"status", http.MethodPut, "/status", `{"focus":"daily","score":12,"label":"Good day","date":"2026-11-24","system":"western"}`, "BAD_REQUEST"},
		{"pnl", http.MethodPut, "/pnl", `{"open":12.5,"realized":-3.25,"trades":4}`, "BAD_REQUEST"},
		{"nick", http.MethodPut, "/nick", `{"nick":"annie"}`, "BAD_NICK"},
		{"picture", http.MethodPut, "/avatar", `{"image":` + string(picture) + `}`, "BAD_REQUEST"},
	}
}

// Every route that takes a JSON body refuses a field it does not expect,
// with its usual 400, and says nothing about the field: not in the reply,
// not in the log. The same body without that field is accepted, as today.
func TestRequestBodiesWithUnexpectedFieldsAreRefused(t *testing.T) {
	var logged bytes.Buffer
	log.SetOutput(&logged)
	t.Cleanup(func() { log.SetOutput(os.Stderr) })

	api, cases := strictFixture(t)
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			refused := []string{withField(t, c.body), c.body + ` {"another":"value"}`}
			if c.name == "prefs" {
				refused = append(refused,
					strings.Replace(c.body, `"shared":true}`, `"shared":true,"unexpectedField":1}`, 1),
					strings.Replace(c.body, `"frequency":"432Hz"}`, `"frequency":"432Hz","unexpectedField":1}`, 1))
			}
			for _, body := range refused {
				status, _, reply := api.rawCall("me", c.method, c.path, body)
				var e ErrorResponse
				_ = json.Unmarshal([]byte(reply), &e)
				if status != http.StatusBadRequest || e.Code != c.code {
					t.Fatalf("%s %s with %s: %d %s, want 400 %s", c.method, c.path, body, status, reply, c.code)
				}
				if strings.Contains(reply, "unexpectedField") || strings.Contains(reply, "another") {
					t.Fatalf("the reply names what was sent: %s", reply)
				}
			}
			if status, _, reply := api.rawCall("me", c.method, c.path, c.body); status != http.StatusOK {
				t.Fatalf("%s %s with today's body: %d %s", c.method, c.path, status, reply)
			}
		})
	}
	if strings.Contains(logged.String(), "unexpectedField") {
		t.Fatalf("the log names a refused field: %s", logged.String())
	}
}

// A refused body changes nothing.
func TestARefusedBodyChangesNothing(t *testing.T) {
	api, _ := strictFixture(t)
	if status, _, _ := api.rawCall("me", http.MethodPut, "/nick", `{"nick":"annie","unexpectedField":1}`); status != http.StatusBadRequest {
		t.Fatalf("status %d", status)
	}
	if status, _, _ := api.rawCall("me", http.MethodPut, "/prefs", `{"widgets":[{"id":"w","type":"asset","symbol":"ETH","shared":true,"color":"red"}]}`); status != http.StatusBadRequest {
		t.Fatalf("status %d", status)
	}
	if n := api.count(`SELECT COUNT(*) FROM users WHERE id = 'me' AND (nick IS NOT NULL OR dashboard_prefs IS NOT NULL)`); n != 0 {
		t.Fatal("a refused body was stored")
	}
}

// The routes whose body is optional still take none at all.
func TestOptionalBodiesMayBeLeftOut(t *testing.T) {
	api, _ := strictFixture(t)
	for _, path := range []string{"/seen", "/friends/pal/synastry/request"} {
		if status, _, reply := api.rawCall("me", http.MethodPost, path, ""); status != http.StatusOK {
			t.Fatalf("POST %s without a body: %d %s", path, status, reply)
		}
	}
}
