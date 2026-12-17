package httpapi

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

// Leaving `accept` out used to read as false and decline the request.
func TestFriendRespondRequiresAccept(t *testing.T) {
	r := socialWithoutStore()
	for name, body := range map[string]string{
		"accept missing":   `{"requestId":"fr_1"}`,
		"accept null":      `{"requestId":"fr_1","accept":null}`,
		"accept not bool":  `{"requestId":"fr_1","accept":"yes"}`,
		"requestId absent": `{"accept":true}`,
		"empty object":     `{}`,
		"not JSON":         `accept=true`,
	} {
		req := httptest.NewRequest(http.MethodPost, "/api/social/friends/respond", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		if code, _ := errorCode(t, w); w.Code != http.StatusBadRequest || code != "BAD_REQUEST" {
			t.Errorf("%s: %d %s", name, w.Code, w.Body.String())
		}
	}
}

// Sharing the Kabbalah tile must not hand friends the day's transit reading.
func TestOnlyTheDayWidgetsShareTheDayReading(t *testing.T) {
	for widget, want := range map[string]bool{
		"personal-today":  true,
		"transits":        true,
		"kabbalah-basics": false,
		"asset":           false,
		"pnl":             false,
		"":                false,
	} {
		if got := sharesDayReading(widget); got != want {
			t.Errorf("sharesDayReading(%q) = %v, want %v", widget, got, want)
		}
	}
}
