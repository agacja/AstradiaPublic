package httpapi

import (
	"encoding/json"
	"errors"
	"io"

	"github.com/gin-gonic/gin"
	"github.com/gin-gonic/gin/binding"
)

var (
	errNoBody       = errors.New("httpapi: no request body")
	errTrailingData = errors.New("httpapi: more than one JSON value in the request body")
)

// BindJSON decodes a request body that may hold only what v declares: a
// field v does not have, at any depth, or anything after the one JSON value,
// fails the request instead of being dropped without a word. Then v's
// binding:"required" rules are checked, as ShouldBindJSON did. An empty body
// is io.EOF.
//
// Every caller answers a failure with its route's usual 400 and never shows
// or logs the error: it can quote what the client sent.
func BindJSON(c *gin.Context, v any) error {
	if c.Request == nil || c.Request.Body == nil {
		return errNoBody
	}
	dec := json.NewDecoder(c.Request.Body)
	dec.DisallowUnknownFields()
	if err := dec.Decode(v); err != nil {
		return err
	}
	if err := dec.Decode(new(json.RawMessage)); !errors.Is(err, io.EOF) {
		if err == nil {
			err = errTrailingData
		}
		return err
	}
	return binding.Validator.ValidateStruct(v)
}
