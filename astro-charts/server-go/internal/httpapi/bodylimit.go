package httpapi

import (
	"net/http"

	"github.com/gin-gonic/gin"
)

// DefaultBodyLimit caps every request body. It equals the cap the Rust proxy
// already applies before forwarding (256 KiB), so nothing that reaches this
// service the normal way is affected; it matters when the service is reached
// directly, where a JSON handler would otherwise buffer whatever it was sent.
// The largest legitimate body, an avatar upload at store.MaxAvatarBytes, is
// about 44KB of JSON, so no route needs an exception.
const DefaultBodyLimit int64 = 256 * 1024

// BodyLimit is a global middleware: reading more than max bytes of a request
// body fails, which the JSON handlers already report as a 400. Nothing is read
// here — the cap applies when (and if) a handler reads the body.
func BodyLimit(max int64) gin.HandlerFunc {
	return func(c *gin.Context) {
		if c.Request.Body != nil && c.Request.Body != http.NoBody {
			c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, max)
		}
		c.Next()
	}
}
