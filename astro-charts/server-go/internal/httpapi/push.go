package httpapi

import (
	"encoding/hex"
	"errors"
	"net/http"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/store"
)

// Announcer tells a member, on their phone, what another member just did
// (push.Notifier). Announce never waits and never fails the request it is
// called from. Nil when the service runs without notifications.
type Announcer interface {
	Announce(kind, from, to string)
}

// announce tells member `to` what member `from` just did, if anyone is there
// to tell them.
func announce(tell Announcer, kind, from, to string) {
	if tell != nil {
		tell.Announce(kind, from, to)
	}
}

// pushToken reads the address the app was given, sent as hex, into the bytes
// it is. False for anything that cannot be one.
func pushToken(sent string) ([]byte, bool) {
	if len(sent) < 2*store.MinPushTokenBytes || len(sent) > 2*store.MaxPushTokenBytes {
		return nil, false
	}
	token, err := hex.DecodeString(sent)
	return token, err == nil
}

// registerPush mounts where the app says which install a member's
// notifications go to.
func registerPush(g *gin.RouterGroup, st *store.Store) {
	// The install the caller is signed in on takes their notifications. The
	// app says which of Apple's push services it believes knows the address;
	// it can be wrong, and the sender corrects the record.
	g.PUT("/push/device", func(c *gin.Context) {
		var body struct {
			Token   string `json:"token" binding:"required"`
			Sandbox bool   `json:"sandbox"`
		}
		if err := BindJSON(c, &body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "token required")
			return
		}
		token, ok := pushToken(body.Token)
		if !ok {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "token is not a device address")
			return
		}
		err := st.SavePushDevice(c.Request.Context(), c.GetString("userId"), token, body.Sandbox)
		switch {
		case errors.Is(err, store.ErrNoSuchMember):
			WriteError(c, http.StatusNotFound, "NOT_FOUND", "no such member")
		case err != nil:
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "device not saved")
		default:
			WriteJSON(c, http.StatusOK, gin.H{"success": true})
		}
	})

	// The caller signed out of the install, or turned notifications off.
	g.DELETE("/push/device", func(c *gin.Context) {
		var body struct {
			Token string `json:"token" binding:"required"`
		}
		if err := BindJSON(c, &body); err != nil {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "token required")
			return
		}
		token, ok := pushToken(body.Token)
		if !ok {
			WriteError(c, http.StatusBadRequest, "BAD_REQUEST", "token is not a device address")
			return
		}
		if err := st.ForgetPushDevice(c.Request.Context(), c.GetString("userId"), token); err != nil {
			WriteError(c, http.StatusInternalServerError, "DB_ERROR", "device not removed")
			return
		}
		WriteJSON(c, http.StatusOK, gin.H{"success": true})
	})
}
