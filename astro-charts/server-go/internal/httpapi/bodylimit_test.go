package httpapi

import (
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/gin-gonic/gin"
)

const kib = 1024

// jsonOfSize builds a valid JSON object of exactly n bytes: {"<field>":"aaa…"}.
func jsonOfSize(t *testing.T, field string, n int) string {
	t.Helper()
	overhead := len(`{"":""}`) + len(field)
	if n < overhead {
		t.Fatalf("cannot build a %d-byte body", n)
	}
	body := `{"` + field + `":"` + strings.Repeat("a", n-overhead) + `"}`
	if len(body) != n {
		t.Fatalf("built %d bytes, want %d", len(body), n)
	}
	return body
}

func TestBodyLimitMiddleware(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := gin.New()
	r.Use(BodyLimit(DefaultBodyLimit))
	r.POST("/plain", func(c *gin.Context) {
		var body struct {
			V string `json:"v"`
		}
		if err := c.ShouldBindJSON(&body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "invalid body")
			return
		}
		c.JSON(http.StatusOK, gin.H{"len": len(body.V)})
	})
	r.GET("/none", func(c *gin.Context) { c.Status(http.StatusNoContent) })

	cases := []struct {
		name string
		size int
		want int
	}{
		{"small body", 1 * kib, http.StatusOK},
		{"exactly the cap", 256 * kib, http.StatusOK},
		{"one byte over the cap", 256*kib + 1, http.StatusBadRequest},
		{"far over the cap", 2048 * kib, http.StatusBadRequest},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			req := httptest.NewRequest(http.MethodPost, "/plain", strings.NewReader(jsonOfSize(t, "v", tc.size)))
			req.Header.Set("Content-Type", "application/json")
			w := httptest.NewRecorder()
			r.ServeHTTP(w, req)
			if w.Code != tc.want {
				t.Fatalf("%d-byte body: status %d, want %d", tc.size, w.Code, tc.want)
			}
		})
	}

	// A chunked upload has no Content-Length to check up front; the cap must
	// hold on the bytes actually read.
	req := httptest.NewRequest(http.MethodPost, "/plain", io.NopCloser(strings.NewReader(jsonOfSize(t, "v", 300*kib))))
	req.ContentLength = -1
	req.Header.Set("Content-Type", "application/json")
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)
	if w.Code != http.StatusBadRequest {
		t.Fatalf("chunked oversized body: status %d", w.Code)
	}

	w = httptest.NewRecorder()
	r.ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/none", nil))
	if w.Code != http.StatusNoContent {
		t.Fatalf("bodyless request: status %d", w.Code)
	}
}

// socialWithoutStore mounts the real social routes with the production
// middleware and no database. Only requests that are refused before any query
// may be sent through it.
func socialWithoutStore() *gin.Engine {
	gin.SetMode(gin.TestMode)
	r := gin.New()
	r.Use(BodyLimit(DefaultBodyLimit))
	g := r.Group("/api/social", func(c *gin.Context) { c.Set("userId", "me") })
	RegisterSocial(g, nil, nil)
	return r
}

func errorCode(t *testing.T, w *httptest.ResponseRecorder) (code, message string) {
	t.Helper()
	var reply ErrorResponse
	if err := json.Unmarshal(w.Body.Bytes(), &reply); err != nil {
		t.Fatalf("reply is not an error envelope: %q", w.Body.String())
	}
	return reply.Code, reply.Error
}

func TestSocialRoutesAreCappedAtTheGlobalLimit(t *testing.T) {
	r := socialWithoutStore()
	// 300KB of profile text. Without the cap this would be parsed and then
	// refused as "invalid profile"; with it the read fails first.
	req := httptest.NewRequest(http.MethodPut, "/api/social/prefs",
		strings.NewReader(`{"widgets":[],"profile":`+jsonOfSize(t, "aboutMe", 300*kib)+`}`))
	req.Header.Set("Content-Type", "application/json")
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)
	if _, message := errorCode(t, w); w.Code != http.StatusBadRequest || message != "invalid prefs" {
		t.Fatalf("oversized prefs: %d %q", w.Code, message)
	}
}
