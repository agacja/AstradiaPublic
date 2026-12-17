package httpapi

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/gin-gonic/gin"
)

func TestDeadlineEndsTheRequestContext(t *testing.T) {
	gin.SetMode(gin.TestMode)
	r := gin.New()
	const d = 100 * time.Millisecond
	var sawDeadline bool
	var ended error
	r.GET("/", Deadline(d), func(c *gin.Context) {
		ctx := c.Request.Context()
		deadline, ok := ctx.Deadline()
		sawDeadline = ok && time.Until(deadline) <= d
		select {
		case <-ctx.Done():
			ended = ctx.Err()
		case <-time.After(5 * time.Second):
		}
		c.Status(http.StatusNoContent)
	})
	start := time.Now()
	r.ServeHTTP(httptest.NewRecorder(), httptest.NewRequest(http.MethodGet, "/", nil))
	if !sawDeadline || !errors.Is(ended, context.DeadlineExceeded) || time.Since(start) > 2*time.Second {
		t.Fatalf("deadline seen %v, context ended with %v after %v", sawDeadline, ended, time.Since(start))
	}
}
