package httpapi

import (
	"context"
	"time"

	"github.com/gin-gonic/gin"
)

// Deadline bounds the work of every request under it: the request's context
// ends after d, and with it every database statement and every wait for a
// pooled connection the request makes. A database that stalls then fails a
// request within d and gives its connection back, instead of holding it
// until the proxy in front gives up (30 s) and the member's connection is
// cut. Nothing here is a stream or a long-lived connection, so every route
// has one.
func Deadline(d time.Duration) gin.HandlerFunc {
	return func(c *gin.Context) {
		ctx, cancel := context.WithTimeout(c.Request.Context(), d)
		defer cancel()
		c.Request = c.Request.WithContext(ctx)
		c.Next()
	}
}
