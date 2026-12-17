package httpapi

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestAcceptableTop8(t *testing.T) {
	set := func(ids ...string) map[string]bool {
		m := map[string]bool{}
		for _, id := range ids {
			m[id] = true
		}
		return m
	}
	cases := []struct {
		name      string
		requested []string
		friends   map[string]bool
		stored    map[string]bool
		wantKept  string
		wantOK    bool
	}{
		{"all friends", []string{"a", "b"}, set("a", "b"), set(), "[a b]", true},
		{"order is the caller's", []string{"b", "a"}, set("a", "b"), set("a", "b"), "[b a]", true},
		{"empty", nil, set(), set(), "[]", true},
		{"adding a stranger is refused", []string{"a", "x"}, set("a"), set("a"), "[]", false},
		{"adding a stranger first is refused", []string{"x", "a"}, set("a"), set(), "[]", false},
		{"a former friend already stored is dropped", []string{"a", "ex"}, set("a"), set("a", "ex"), "[a]", true},
		{"only former friends leaves nothing", []string{"ex"}, set(), set("ex"), "[]", true},
		{"a former friend does not excuse a stranger", []string{"ex", "x"}, set("a"), set("ex"), "[]", false},
		{"a friend not yet stored may be added", []string{"a", "new"}, set("a", "new"), set("a"), "[a new]", true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			kept, ok := acceptableTop8(tc.requested, tc.friends, tc.stored)
			if ok != tc.wantOK {
				t.Fatalf("ok = %v, want %v", ok, tc.wantOK)
			}
			if !ok {
				if kept != nil {
					t.Fatalf("a refused list returned ids to store: %v", kept)
				}
				return
			}
			if got := fmt.Sprint(kept); got != tc.wantKept {
				t.Fatalf("kept %s, want %s", got, tc.wantKept)
			}
			for _, id := range kept {
				if !tc.friends[id] {
					t.Fatalf("kept %q, who is not a friend", id)
				}
			}
		})
	}
}

func TestValidNick(t *testing.T) {
	for _, nick := range []string{
		"abc", "Luna.Moon", "star_gazer-9", "a.b", "x-seeker-1", "myseeker-ab12",
		"seeker", "seekers", "seeker_ab12", "seeker.ab12", "Seeker", strings.Repeat("a", 24),
	} {
		if !validNick(nick) {
			t.Errorf("%q refused", nick)
		}
	}
	for _, nick := range []string{
		// The anonymous-handle namespace, in any case and with any suffix.
		"seeker-ab12", "Seeker-ab12", "SEEKER-AB12", "sEeKeR-0000", "seeker-", "seeker-anything-else",
		// Malformed, as before.
		"", "ab", strings.Repeat("a", 25), "has space", "émile", "a@b.co", "semi;colon", " seeker-ab12",
	} {
		if validNick(nick) {
			t.Errorf("%q accepted", nick)
		}
	}
}

// PUT /nick refuses the reserved namespace before it touches the database.
func TestSetNickRefusesTheSeekerNamespace(t *testing.T) {
	r := socialWithoutStore()
	for _, nick := range []string{"seeker-ab12", "Seeker-AB12", "seeker-zzzz-more"} {
		req := httptest.NewRequest(http.MethodPut, "/api/social/nick", strings.NewReader(`{"nick":"`+nick+`"}`))
		req.Header.Set("Content-Type", "application/json")
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		code, message := errorCode(t, w)
		if w.Code != http.StatusBadRequest || code != "BAD_NICK" || !strings.Contains(message, "reserved") {
			t.Errorf("%q: %d %s %q", nick, w.Code, code, message)
		}
	}
}

func TestValidWidgetSymbol(t *testing.T) {
	for _, symbol := range []string{
		"", // a tile that is not an asset has no symbol
		"BTC", "ETH", "HYPE", "kPEPE", "xyz:XYZ100", "@107", "BTC-PERP", "a_b", "0", strings.Repeat("Z", 16),
		// Not reserved: only the exact names are.
		"Constructor", "tostring", "proto", "__proto", "valueOf2", "constructor_",
		"tolocalestring", "IsPrototypeOf", "__defineGetter", "defineSetter__", "__lookupgetter__",
	} {
		if !validWidgetSymbol(symbol) {
			t.Errorf("%q refused", symbol)
		}
	}
	for _, symbol := range []string{
		"constructor", "prototype", "__proto__", "toString", "valueOf", "hasOwnProperty",
		// The rest of what every object inherits and the pattern would let
		// through (propertyIsEnumerable is too long to be a symbol anyway).
		"toLocaleString", "isPrototypeOf",
		"__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__",
		"propertyIsEnumerable",
		strings.Repeat("Z", 17), " ", "BTC ", " BTC", "BTC\n", "BTC/USD", "a.b", "a b", "<b>", "\"", "'", "\\", "é", "BTC\x00",
	} {
		if validWidgetSymbol(symbol) {
			t.Errorf("%q accepted", symbol)
		}
	}
}
