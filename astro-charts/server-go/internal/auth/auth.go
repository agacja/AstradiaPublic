// Package auth: JWT verification wire-compatible with the TypeScript server
// (HS256, payload {userId,email}), plus constant-time shared-secret gates for
// the bot service and the human operator.
package auth

import (
	"crypto/subtle"
	"errors"
	"net/http"
	"os"

	"github.com/gin-gonic/gin"
	"github.com/golang-jwt/jwt/v5"
)

type Claims struct {
	UserID string `json:"userId"`
	Email  string `json:"email"`
	jwt.RegisteredClaims
}

var ErrNoSecret = errors.New("auth: JWT_SECRET not set")

// VerifyJWT validates an HS256 token minted by either server (same secret).
// A token must carry an expiry: the Rust API always sets one and refuses
// tokens without it, so a token that never expires is never legitimate here.
func VerifyJWT(token string) (*Claims, error) {
	secret := os.Getenv("JWT_SECRET")
	if secret == "" {
		return nil, ErrNoSecret
	}
	claims := &Claims{}
	_, err := jwt.ParseWithClaims(token, claims, func(t *jwt.Token) (any, error) {
		if _, ok := t.Method.(*jwt.SigningMethodHMAC); !ok {
			return nil, errors.New("auth: unexpected signing method")
		}
		return []byte(secret), nil
	}, jwt.WithValidMethods([]string{"HS256"}), jwt.WithExpirationRequired())
	if err != nil {
		return nil, err
	}
	if claims.UserID == "" {
		return nil, errors.New("auth: token has no userId")
	}
	return claims, nil
}

func constantTimeEqual(provided, expected string) bool {
	if expected == "" || provided == "" {
		return false
	}
	return subtle.ConstantTimeCompare([]byte(provided), []byte(expected)) == 1
}

// HasBotSecret: the trusted bot service (x-bot-secret header).
func HasBotSecret(c *gin.Context) bool {
	return constantTimeEqual(c.GetHeader("x-bot-secret"), os.Getenv("BOT_INTERNAL_SECRET"))
}

// HasOperatorKey: the human operator (x-operator-key header). The key is never
// read from the URL: a query string ends up in proxy logs, scrape configs and
// shell history, and the Rust proxy forwards query strings to this service.
func HasOperatorKey(c *gin.Context) bool {
	return constantTimeEqual(c.GetHeader("x-operator-key"), os.Getenv("OPERATOR_API_KEY"))
}

// RequireUser gin middleware: valid JWT → sets "userId" in the context.
func RequireUser() gin.HandlerFunc {
	return func(c *gin.Context) {
		const prefix = "Bearer "
		h := c.GetHeader("Authorization")
		if len(h) <= len(prefix) || h[:len(prefix)] != prefix {
			c.AbortWithStatusJSON(http.StatusUnauthorized, gin.H{"success": false, "error": "Authentication required"})
			return
		}
		claims, err := VerifyJWT(h[len(prefix):])
		if err != nil {
			c.AbortWithStatusJSON(http.StatusUnauthorized, gin.H{"success": false, "error": "Invalid token"})
			return
		}
		c.Set("userId", claims.UserID)
		c.Next()
	}
}

// RequireBot gin middleware: bot service only.
func RequireBot() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !HasBotSecret(c) {
			c.AbortWithStatusJSON(http.StatusForbidden, gin.H{"success": false, "error": "Forbidden"})
			return
		}
		c.Next()
	}
}

// RequireOperator gin middleware: human operator only.
func RequireOperator() gin.HandlerFunc {
	return func(c *gin.Context) {
		if !HasOperatorKey(c) {
			c.AbortWithStatusJSON(http.StatusForbidden, gin.H{"success": false, "error": "Forbidden"})
			return
		}
		c.Next()
	}
}
