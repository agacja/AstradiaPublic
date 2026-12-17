// Package push tells members on their iPhones what a friend just did, through
// Apple's push service (APNs).
package push

import (
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/x509"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"sync"
	"time"

	"github.com/golang-jwt/jwt/v5"
)

// Config is what Apple needs to accept a notification from this service.
type Config struct {
	// KeyID names the team's push key, TeamID the developer team.
	KeyID, TeamID string
	// Topic is the app's bundle identifier.
	Topic string
	// Key is the push key.
	Key *ecdsa.PrivateKey
}

// DefaultTopic is the iPhone app's bundle identifier.
const DefaultTopic = "xyz.astradia.app"

// FromEnv reads the push configuration: APNS_KEY (the key file's text),
// APNS_KEY_ID, APNS_TEAM_ID and, optionally, APNS_TOPIC. It is nil with no
// error when no key is set: the service then runs without notifications. An
// error names the variable and never its value.
func FromEnv(getenv func(string) string) (*Config, error) {
	raw := strings.TrimSpace(getenv("APNS_KEY"))
	if raw == "" {
		return nil, nil
	}
	cfg := &Config{
		KeyID:  strings.TrimSpace(getenv("APNS_KEY_ID")),
		TeamID: strings.TrimSpace(getenv("APNS_TEAM_ID")),
		Topic:  strings.TrimSpace(getenv("APNS_TOPIC")),
	}
	if cfg.Topic == "" {
		cfg.Topic = DefaultTopic
	}
	if cfg.KeyID == "" {
		return nil, errors.New("APNS_KEY_ID is required with APNS_KEY")
	}
	if cfg.TeamID == "" {
		return nil, errors.New("APNS_TEAM_ID is required with APNS_KEY")
	}
	key, err := parseKey(raw)
	if err != nil {
		return nil, errors.New("APNS_KEY is not a P-256 private key in PKCS#8 form")
	}
	cfg.Key = key
	return cfg, nil
}

// parseKey reads the key file Apple hands out (PKCS#8 in PEM). A variable may
// carry it with its line breaks, with them written as "\n", or as the base64
// between the PEM lines alone.
func parseKey(raw string) (*ecdsa.PrivateKey, error) {
	text := strings.ReplaceAll(raw, `\n`, "\n")
	var der []byte
	if block, _ := pem.Decode([]byte(text)); block != nil {
		der = block.Bytes
	} else {
		decoded, err := base64.StdEncoding.DecodeString(strings.Join(strings.Fields(text), ""))
		if err != nil {
			return nil, err
		}
		der = decoded
	}
	parsed, err := x509.ParsePKCS8PrivateKey(der)
	if err != nil {
		return nil, err
	}
	key, ok := parsed.(*ecdsa.PrivateKey)
	if !ok || key.Curve != elliptic.P256() {
		return nil, errors.New("not a P-256 key")
	}
	return key, nil
}

// Notification is what one member is told.
type Notification struct {
	// Body is the sentence the member reads.
	Body string
	// Kind names what happened, for the app.
	Kind string
	// Collapse makes a later notification with the same value take the place
	// of an earlier one on the phone, instead of stacking under it.
	Collapse string
}

// Outcome is what became of one notification sent to one address.
type Outcome int

const (
	// Delivered: Apple took it.
	Delivered Outcome = iota
	// Unknown: this push service does not know the address. Apple's other
	// one may, or nobody does.
	Unknown
	// Gone: the address is no longer in use.
	Gone
	// Failed: not delivered, and the address may be fine.
	Failed
)

// Apple's two push services: one for released builds (the App Store and
// TestFlight), one for builds under development. An address is known to one
// of them only.
const (
	appleProduction = "https://api.push.apple.com"
	appleSandbox    = "https://api.sandbox.push.apple.com"
)

const (
	// sendBudget bounds one request to Apple.
	sendBudget = 10 * time.Second
	// bearerLife is how long one signed provider token is used. Apple
	// refuses one older than an hour, and refuses new ones made more often
	// than every 20 minutes.
	bearerLife = 40 * time.Minute
	// keptFor is how long Apple holds a notification for a phone that is off.
	keptFor = 24 * time.Hour
	// maxAnswerBytes is as much of Apple's answer as is read.
	maxAnswerBytes = 4096
)

// Client sends notifications to Apple.
type Client struct {
	cfg  Config
	http *http.Client
	// production and sandbox are the addresses of Apple's two services.
	production, sandbox string
	now                 func() time.Time

	mu     sync.Mutex
	bearer string
	signed time.Time
}

// NewClient is a client for Apple's push services.
func NewClient(cfg Config) *Client {
	return &Client{
		cfg: cfg,
		// Apple's push service speaks HTTP/2 only.
		http: &http.Client{
			Timeout: sendBudget,
			Transport: &http.Transport{
				ForceAttemptHTTP2:   true,
				MaxIdleConnsPerHost: 2,
				IdleConnTimeout:     5 * time.Minute,
				TLSHandshakeTimeout: 5 * time.Second,
			},
		},
		production: appleProduction,
		sandbox:    appleSandbox,
		now:        time.Now,
	}
}

// Send hands one notification for one address to one of Apple's push
// services. The word beside the outcome says why it was not delivered: a
// status and Apple's reason code, never anything else of Apple's answer.
func (c *Client) Send(ctx context.Context, sandbox bool, token []byte, n Notification) (Outcome, string) {
	host := c.production
	if sandbox {
		host = c.sandbox
	}
	body, err := json.Marshal(payload(n))
	if err != nil {
		return Failed, "encode"
	}
	outcome, why, expired := c.post(ctx, host, token, n, body, false)
	if expired {
		// Apple no longer takes the provider token; a new one is signed once.
		outcome, why, _ = c.post(ctx, host, token, n, body, true)
	}
	return outcome, why
}

// payload is the notification as Apple's push service reads it.
func payload(n Notification) map[string]any {
	return map[string]any{
		"aps": map[string]any{
			"alert":     map[string]string{"body": n.Body},
			"sound":     "default",
			"thread-id": "friends",
		},
		"kind": n.Kind,
	}
}

func (c *Client) post(ctx context.Context, host string, token []byte, n Notification, body []byte, fresh bool) (outcome Outcome, why string, expired bool) {
	bearer, err := c.providerToken(fresh)
	if err != nil {
		return Failed, "sign", false
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, host+"/3/device/"+hex.EncodeToString(token), bytes.NewReader(body))
	if err != nil {
		return Failed, "request", false
	}
	req.Header.Set("authorization", "bearer "+bearer)
	req.Header.Set("apns-topic", c.cfg.Topic)
	req.Header.Set("apns-push-type", "alert")
	req.Header.Set("apns-priority", "10")
	req.Header.Set("apns-expiration", fmt.Sprint(c.now().Add(keptFor).Unix()))
	if n.Collapse != "" {
		req.Header.Set("apns-collapse-id", n.Collapse)
	}
	req.Header.Set("content-type", "application/json")
	resp, err := c.http.Do(req)
	if err != nil {
		return Failed, "unreachable", false
	}
	defer resp.Body.Close()
	answer, _ := io.ReadAll(io.LimitReader(resp.Body, maxAnswerBytes))
	if resp.StatusCode == http.StatusOK {
		return Delivered, "", false
	}
	reason := reasonCode(answer)
	why = fmt.Sprintf("%d %s", resp.StatusCode, reason)
	switch {
	case resp.StatusCode == http.StatusGone:
		return Gone, why, false
	case resp.StatusCode == http.StatusBadRequest && reason == "BadDeviceToken":
		return Unknown, why, false
	case resp.StatusCode == http.StatusBadRequest && reason == "DeviceTokenNotForTopic":
		// An address of another app: nothing this service sends reaches it.
		return Gone, why, false
	case resp.StatusCode == http.StatusForbidden && reason == "ExpiredProviderToken":
		return Failed, why, !fresh
	default:
		return Failed, why, false
	}
}

// reasonCode is Apple's reason for a refusal when it is one of its code
// words, and "unknown" for anything else: nothing free-form reaches a log.
func reasonCode(answer []byte) string {
	var parsed struct {
		Reason string `json:"reason"`
	}
	if json.Unmarshal(answer, &parsed) != nil || parsed.Reason == "" || len(parsed.Reason) > 48 {
		return "unknown"
	}
	for _, r := range parsed.Reason {
		if (r < 'a' || r > 'z') && (r < 'A' || r > 'Z') {
			return "unknown"
		}
	}
	return parsed.Reason
}

// providerToken is the signed statement of who is sending, made again when
// it is old or when Apple has refused it.
func (c *Client) providerToken(fresh bool) (string, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	now := c.now()
	if !fresh && c.bearer != "" && now.Sub(c.signed) < bearerLife {
		return c.bearer, nil
	}
	token := jwt.NewWithClaims(jwt.SigningMethodES256, jwt.MapClaims{"iss": c.cfg.TeamID, "iat": now.Unix()})
	token.Header["kid"] = c.cfg.KeyID
	signed, err := token.SignedString(c.cfg.Key)
	if err != nil {
		return "", err
	}
	c.bearer, c.signed = signed, now
	return signed, nil
}
