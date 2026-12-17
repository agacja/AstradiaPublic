package auth

import (
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
)

const (
	testOperatorKey = "operator-test-key-0123456789abcdef"
	testJWTSecret   = "jwt-test-secret-0123456789abcdef-0123456789"
)

func signed(t *testing.T, method jwt.SigningMethod, key any, claims jwt.MapClaims) string {
	t.Helper()
	token, err := jwt.NewWithClaims(method, claims).SignedString(key)
	if err != nil {
		t.Fatal(err)
	}
	return token
}

func TestVerifyJWTRequiresAnUnexpiredExpiry(t *testing.T) {
	t.Setenv("JWT_SECRET", testJWTSecret)
	now := time.Now()
	key := []byte(testJWTSecret)

	// The shape the Rust API mints: {userId,email,iat,exp}.
	good := signed(t, jwt.SigningMethodHS256, key, jwt.MapClaims{
		"userId": "user_1", "email": "a@example.test",
		"iat": now.Unix(), "exp": now.Add(time.Hour).Unix(),
	})
	claims, err := VerifyJWT(good)
	if err != nil || claims.UserID != "user_1" {
		t.Fatalf("valid session token rejected: %v", err)
	}

	rejected := map[string]string{
		"no exp": signed(t, jwt.SigningMethodHS256, key, jwt.MapClaims{
			"userId": "user_1", "iat": now.Unix(),
		}),
		"expired": signed(t, jwt.SigningMethodHS256, key, jwt.MapClaims{
			"userId": "user_1", "iat": now.Add(-2 * time.Hour).Unix(), "exp": now.Add(-time.Hour).Unix(),
		}),
		"no userId": signed(t, jwt.SigningMethodHS256, key, jwt.MapClaims{
			"exp": now.Add(time.Hour).Unix(),
		}),
		"wrong secret": signed(t, jwt.SigningMethodHS256, []byte("another-secret-0123456789abcdef-0123"), jwt.MapClaims{
			"userId": "user_1", "exp": now.Add(time.Hour).Unix(),
		}),
		"HS384 is not the pinned algorithm": signed(t, jwt.SigningMethodHS384, key, jwt.MapClaims{
			"userId": "user_1", "exp": now.Add(time.Hour).Unix(),
		}),
		"unsigned": signed(t, jwt.SigningMethodNone, jwt.UnsafeAllowNoneSignatureType, jwt.MapClaims{
			"userId": "user_1", "exp": now.Add(time.Hour).Unix(),
		}),
	}
	for name, token := range rejected {
		if _, err := VerifyJWT(token); err == nil {
			t.Errorf("%s: token accepted", name)
		}
	}
}

func TestRequireUserRejectsATokenWithoutExpiry(t *testing.T) {
	t.Setenv("JWT_SECRET", testJWTSecret)
	gin.SetMode(gin.TestMode)
	r := gin.New()
	r.GET("/api/social/prefs", RequireUser(), func(c *gin.Context) { c.String(http.StatusOK, c.GetString("userId")) })

	call := func(claims jwt.MapClaims) *httptest.ResponseRecorder {
		req := httptest.NewRequest(http.MethodGet, "/api/social/prefs", nil)
		req.Header.Set("Authorization", "Bearer "+signed(t, jwt.SigningMethodHS256, []byte(testJWTSecret), claims))
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		return w
	}
	if w := call(jwt.MapClaims{"userId": "user_1"}); w.Code != http.StatusUnauthorized {
		t.Fatalf("token without exp: status %d, want 401", w.Code)
	}
	if w := call(jwt.MapClaims{"userId": "user_1", "exp": time.Now().Add(time.Hour).Unix()}); w.Code != http.StatusOK || w.Body.String() != "user_1" {
		t.Fatalf("token with exp: status %d body %q", w.Code, w.Body.String())
	}
}

func operatorRouter() *gin.Engine {
	gin.SetMode(gin.TestMode)
	r := gin.New()
	r.GET("/metrics", RequireOperator(), func(c *gin.Context) { c.Status(http.StatusNoContent) })
	r.POST("/operator/backfill-secrets", RequireOperator(), func(c *gin.Context) { c.Status(http.StatusNoContent) })
	return r
}

func TestOperatorKeyIsAcceptedFromTheHeaderOnly(t *testing.T) {
	t.Setenv("OPERATOR_API_KEY", testOperatorKey)
	r := operatorRouter()

	cases := []struct {
		name   string
		method string
		target string
		header string
		want   int
	}{
		{"header", http.MethodGet, "/metrics", testOperatorKey, http.StatusNoContent},
		{"header on POST", http.MethodPost, "/operator/backfill-secrets", testOperatorKey, http.StatusNoContent},
		{"query string is ignored", http.MethodGet, "/metrics?key=" + testOperatorKey, "", http.StatusForbidden},
		{"query string is ignored on POST", http.MethodPost, "/operator/backfill-secrets?key=" + testOperatorKey, "", http.StatusForbidden},
		{"wrong header is not rescued by the query", http.MethodGet, "/metrics?key=" + testOperatorKey, "wrong", http.StatusForbidden},
		{"no credentials", http.MethodGet, "/metrics", "", http.StatusForbidden},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			req := httptest.NewRequest(tc.method, tc.target, nil)
			if tc.header != "" {
				req.Header.Set("x-operator-key", tc.header)
			}
			w := httptest.NewRecorder()
			r.ServeHTTP(w, req)
			if w.Code != tc.want {
				t.Fatalf("%s %s: status %d, want %d", tc.method, tc.target, w.Code, tc.want)
			}
		})
	}
}

func TestOperatorKeyNeverMatchesWhenUnset(t *testing.T) {
	t.Setenv("OPERATOR_API_KEY", "")
	req := httptest.NewRequest(http.MethodGet, "/metrics", nil)
	req.Header.Set("x-operator-key", "")
	w := httptest.NewRecorder()
	operatorRouter().ServeHTTP(w, req)
	if w.Code != http.StatusForbidden {
		t.Fatalf("empty key matched an unset OPERATOR_API_KEY: status %d", w.Code)
	}
}
