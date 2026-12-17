package httpapi

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

// An email is refused before any lookup, wherever in the body it is put, so
// the answer cannot depend on which accounts exist.
func TestFriendRequestRefusesAnEmail(t *testing.T) {
	r := socialWithoutStore()
	post := func(body string) *httptest.ResponseRecorder {
		req := httptest.NewRequest(http.MethodPost, "/api/social/friends/request", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		return w
	}

	for name, body := range map[string]string{
		"email field (what the app sent)":   `{"email":"someone@example.test"}`,
		"email field with spaces":           `{"email":"  someone@example.test  "}`,
		"email next to a nick":              `{"nick":"luna","email":"someone@example.test"}`,
		"email typed where the nick goes":   `{"nick":"someone@example.test"}`,
		"email field that is not even one":  `{"email":"luna"}`,
		"padded email where the nick goes":  `{"nick":"  someone@example.test "}`,
		"email field and email-shaped nick": `{"nick":"a@b.co","email":"a@b.co"}`,
	} {
		w := post(body)
		if code, _ := errorCode(t, w); w.Code != http.StatusBadRequest || code != "EMAIL_NOT_SUPPORTED" {
			t.Errorf("%s: %d %s", name, w.Code, w.Body.String())
		}
	}

	for name, body := range map[string]string{
		"nothing":            `{}`,
		"blank nick":         `{"nick":"   "}`,
		"blank email only":   `{"email":""}`,
		"null email only":    `{"email":null}`,
		"nick of wrong type": `{"nick":7}`,
		"not JSON":           `nick=luna`,
	} {
		w := post(body)
		if code, message := errorCode(t, w); w.Code != http.StatusBadRequest || code != "BAD_REQUEST" || message != "nick required" {
			t.Errorf("%s: %d %s", name, w.Code, w.Body.String())
		}
	}
}
