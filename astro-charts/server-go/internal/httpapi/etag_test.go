package httpapi

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/store/storetest"
)

// WriteJSON sends the bytes and content type c.JSON sent, for the kinds of
// value the handlers reply with.
func TestWriteJSONSendsWhatCJSONSent(t *testing.T) {
	gin.SetMode(gin.TestMode)
	payloads := []any{
		gin.H{"success": true, "friends": []string{"<b>&amp;</b>", "Zoë", " "}},
		gin.H{"status": json.RawMessage(`{"a": 1,  "b": "<x>"}`), "none": nil, "n": 1.5e-7},
		[]int{},
		ErrorResponse{Error: "e", Code: "C"},
	}
	for i, payload := range payloads {
		reply := func(write func(*gin.Context)) *httptest.ResponseRecorder {
			w := httptest.NewRecorder()
			c, _ := gin.CreateTestContext(w)
			c.Request = httptest.NewRequest(http.MethodGet, "/", nil)
			write(c)
			return w
		}
		was := reply(func(c *gin.Context) { c.JSON(http.StatusOK, payload) })
		now := reply(func(c *gin.Context) { WriteJSON(c, http.StatusOK, payload) })
		if was.Body.String() != now.Body.String() || was.Header().Get("Content-Type") != now.Header().Get("Content-Type") {
			t.Fatalf("payload %d: was %q (%s), now %q (%s)", i, was.Body, was.Header().Get("Content-Type"),
				now.Body, now.Header().Get("Content-Type"))
		}
		if now.Header().Get("ETag") != "" {
			t.Fatalf("payload %d: an ETag outside Revalidate", i)
		}
	}
}

func TestNoneMatchComparesTheWayRFC9110Says(t *testing.T) {
	tag := `"abc"`
	for _, c := range []struct {
		fields []string
		want   bool
	}{
		{nil, false},
		{[]string{`"abc"`}, true},
		{[]string{`W/"abc"`}, true},
		{[]string{`"xyz", "abc"`}, true},
		{[]string{`"xyz"`, `W/"abc"`}, true},
		{[]string{`*`}, true},
		{[]string{`"xyz"`}, false},
		{[]string{`abc`}, false},
		{[]string{`"abc`}, false},
		{[]string{``}, false},
	} {
		if got := noneMatch(c.fields, tag); got != c.want {
			t.Errorf("If-None-Match %q: %v, want %v", c.fields, got, c.want)
		}
	}
}

// get is a GET as the member's browser makes it, with If-None-Match when a
// tag is given.
func (a *testAPI) get(user, path string, ifNoneMatch ...string) *httptest.ResponseRecorder {
	a.t.Helper()
	req := httptest.NewRequest(http.MethodGet, "/api/social"+path, nil)
	req.Header.Set("x-test-user", user)
	for _, v := range ifNoneMatch {
		req.Header.Add("If-None-Match", v)
	}
	w := httptest.NewRecorder()
	a.router.ServeHTTP(w, req)
	return w
}

// A social GET carries a strong ETag of its body and may be revalidated; an
// unchanged reply is a 304 with no body, a changed one is sent in full.
func TestSocialRepliesCanBeRevalidated(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob", "cyd")
	storetest.Befriend(t, api.fixtures, "ann", "bob", "accepted")

	first := api.get("ann", "/friends")
	tag := first.Header().Get("ETag")
	if first.Code != http.StatusOK || !strings.HasPrefix(tag, `"`) || strings.HasPrefix(tag, "W/") || len(tag) < 20 {
		t.Fatalf("first read: %d, ETag %q", first.Code, tag)
	}
	if cc := first.Header().Get("Cache-Control"); cc != "private, no-cache" {
		t.Fatalf("Cache-Control %q", cc)
	}
	if entityTag(first.Body.Bytes()) != tag {
		t.Fatal("the ETag is not the hash of the body")
	}
	for _, v := range [][]string{{tag}, {"W/" + tag}, {`"other", ` + tag}, {`"other"`, tag}, {"*"}} {
		again := api.get("ann", "/friends", v...)
		if again.Code != http.StatusNotModified || again.Body.Len() != 0 ||
			again.Header().Get("ETag") != tag || again.Header().Get("Cache-Control") != "private, no-cache" {
			t.Fatalf("If-None-Match %q: %d, %d bytes, ETag %q", v, again.Code, again.Body.Len(), again.Header().Get("ETag"))
		}
	}
	if other := api.get("ann", "/friends", `"other"`); other.Code != http.StatusOK || other.Body.String() != first.Body.String() {
		t.Fatalf("a tag that does not match: %d", other.Code)
	}

	// The list changes; the old tag no longer matches.
	storetest.Befriend(t, api.fixtures, "cyd", "ann", "accepted")
	changed := api.get("ann", "/friends", tag)
	if changed.Code != http.StatusOK || changed.Header().Get("ETag") == tag || !strings.Contains(changed.Body.String(), `"cyd"`) {
		t.Fatalf("after a change: %d, ETag %q", changed.Code, changed.Header().Get("ETag"))
	}

	// Another member's reply is never "unchanged" for a tag of ann's: bob's
	// list is not ann's.
	if b := api.get("bob", "/friends", tag); b.Code != http.StatusOK || b.Body.Len() == 0 {
		t.Fatalf("bob with ann's tag: %d", b.Code)
	}
}

// Only successful GETs are tagged: refusals, errors and writes never are,
// whatever If-None-Match says.
func TestOnlySuccessfulGetsAreTagged(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "ann", "bob")
	if w := api.get("ann", "/friends/bob/dashboard", "*"); w.Code != http.StatusForbidden || w.Header().Get("ETag") != "" {
		t.Fatalf("a refusal: %d, ETag %q", w.Code, w.Header().Get("ETag"))
	}
	req := httptest.NewRequest(http.MethodPut, "/api/social/nick", strings.NewReader(`{"nick":"annie"}`))
	req.Header.Set("x-test-user", "ann")
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("If-None-Match", "*")
	w := httptest.NewRecorder()
	api.router.ServeHTTP(w, req)
	if w.Code != http.StatusOK || w.Header().Get("ETag") != "" {
		t.Fatalf("a write with If-None-Match: %d, ETag %q", w.Code, w.Header().Get("ETag"))
	}
	if _, err := api.fixtures.Exec(context.Background(), `ALTER TABLE friendships RENAME TO friendships_gone`); err != nil {
		t.Fatal(err)
	}
	if w := api.get("ann", "/friends", "*"); w.Code != http.StatusInternalServerError || w.Header().Get("ETag") != "" {
		t.Fatalf("a failed read: %d, ETag %q", w.Code, w.Header().Get("ETag"))
	}
}
