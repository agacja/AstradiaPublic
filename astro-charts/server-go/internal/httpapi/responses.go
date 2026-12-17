// Package httpapi holds the JSON response-envelope helpers shared by the
// gin surfaces. Mirrors platform-go's responses.go: success payloads pass
// through WriteJSON untouched; errors always carry a machine code next to the
// human message so callers can branch without string-matching.
package httpapi

import (
	"bytes"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"strings"
	"sync"

	"github.com/gin-gonic/gin"
)

// ErrorResponse is the uniform error envelope: a human-readable message plus
// a stable machine code (e.g. "DB_ERROR", "BAD_REQUEST").
type ErrorResponse struct {
	Error string `json:"error"`
	Code  string `json:"code"`
}

// jsonContentType is what c.JSON has always sent.
const jsonContentType = "application/json; charset=utf-8"

// replyBuffers hold replies while they are encoded. A reply has to be whole
// before it is sent, to be hashed for its ETag, and encoding into a buffer
// that is used again saves allocating every reply anew (a friends list with
// pictures is megabytes). A buffer that grew past maxPooledReply is let go
// rather than kept.
var replyBuffers = sync.Pool{New: func() any { return new(bytes.Buffer) }}

// maxPooledReply is the size of the largest reply the Rust proxy relays.
const maxPooledReply = 4 << 20

// WriteJSON writes any success payload as-is: the same bytes and content
// type c.JSON wrote (encoding/json, HTML characters escaped).
//
// Under Revalidate, a 200 to a GET also carries a strong ETag, a hash of the
// body, with Cache-Control: private, no-cache; a request whose If-None-Match
// names that tag gets 304 and no body.
func WriteJSON(c *gin.Context, status int, payload any) {
	buf := replyBuffers.Get().(*bytes.Buffer)
	buf.Reset()
	defer func() {
		if buf.Cap() <= maxPooledReply {
			replyBuffers.Put(buf)
		}
	}()
	if err := json.NewEncoder(buf).Encode(payload); err != nil {
		WriteError(c, http.StatusInternalServerError, "INTERNAL_ERROR", "the reply could not be written")
		return
	}
	body := bytes.TrimSuffix(buf.Bytes(), []byte("\n")) // Encode ends with a newline; Marshal does not
	if status == http.StatusOK && c.GetBool(revalidateKey) {
		tag := entityTag(body)
		h := c.Writer.Header()
		h.Set("ETag", tag)
		h.Set("Cache-Control", "private, no-cache")
		if noneMatch(c.Request.Header.Values("If-None-Match"), tag) {
			c.Status(http.StatusNotModified)
			c.Writer.WriteHeaderNow()
			return
		}
	}
	c.Data(status, jsonContentType, body)
}

// WriteError writes the uniform error envelope.
func WriteError(c *gin.Context, status int, code, msg string) {
	c.JSON(status, ErrorResponse{Error: msg, Code: code})
}

// writeUnavailable answers a request whose database read failed: 503, code
// DB_ERROR. A failed read is never taken for an answer — not for "not
// friends", "no consent", "nothing seen yet" or "no birth data", and not for
// a part of a page that is simply empty — so the member is told to try again
// instead of being told something untrue.
func writeUnavailable(c *gin.Context) {
	WriteError(c, http.StatusServiceUnavailable, "DB_ERROR", "could not read that just now — try again")
}

const revalidateKey = "httpapi.revalidate"

// Revalidate lets the GET replies of a group be cached by the member's own
// browser and revalidated: a 200 carries a strong ETag (a hash of the reply
// body) and Cache-Control: private, no-cache, and If-None-Match with that tag
// is answered 304 with no body.
//
// The replies are per member, and that is why the tag is a hash of the body
// and nothing else: a 304 is only ever sent for exactly the bytes the
// browser already holds, so even a browser shared by two members can be
// told "unchanged" only about a reply that is the same for both. "private"
// keeps shared caches out; "no-cache" makes every use a revalidation.
func Revalidate() gin.HandlerFunc {
	return func(c *gin.Context) {
		if c.Request.Method == http.MethodGet {
			c.Set(revalidateKey, true)
		}
		c.Next()
	}
}

// entityTag is a strong validator for a body: 128 bits of its SHA-256, in
// characters an entity tag may hold.
func entityTag(body []byte) string {
	sum := sha256.Sum256(body)
	return `"` + base64.RawURLEncoding.EncodeToString(sum[:16]) + `"`
}

// noneMatch reports whether If-None-Match, as sent, names tag (RFC 9110
// 13.1.2: weak comparison, so W/"x" matches "x"; "*" matches any current
// reply).
func noneMatch(fields []string, tag string) bool {
	for _, field := range fields {
		for _, candidate := range strings.Split(field, ",") {
			candidate = strings.TrimSpace(candidate)
			if candidate == "*" || strings.TrimPrefix(candidate, "W/") == tag {
				return true
			}
		}
	}
	return false
}
