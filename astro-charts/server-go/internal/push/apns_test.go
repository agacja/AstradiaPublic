package push

import (
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/x509"
	"encoding/base64"
	"encoding/json"
	"encoding/pem"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/golang-jwt/jwt/v5"
)

// request is one notification as a stand-in for Apple's service received it.
type request struct {
	path, proto string
	header      http.Header
	body        []byte
}

// apple is a stand-in for one of Apple's push services. It speaks HTTP/2 over
// TLS, as the real one does, and answers what `answer` says.
type apple struct {
	server *httptest.Server
	mu     sync.Mutex
	got    []request
	answer func(n int) (int, string)
}

func newApple(t *testing.T) *apple {
	t.Helper()
	a := &apple{answer: func(int) (int, string) { return http.StatusOK, "" }}
	a.server = httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		a.mu.Lock()
		a.got = append(a.got, request{r.URL.Path, r.Proto, r.Header.Clone(), body})
		status, reply := a.answer(len(a.got))
		a.mu.Unlock()
		w.WriteHeader(status)
		_, _ = io.WriteString(w, reply)
	}))
	a.server.EnableHTTP2 = true
	a.server.StartTLS()
	t.Cleanup(a.server.Close)
	return a
}

func (a *apple) requests() []request {
	a.mu.Lock()
	defer a.mu.Unlock()
	return append([]request(nil), a.got...)
}

func testKey(t *testing.T) *ecdsa.PrivateKey {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	return key
}

// testClient sends to the two stand-ins instead of Apple.
func testClient(t *testing.T, key *ecdsa.PrivateKey, production, sandbox *apple) *Client {
	t.Helper()
	c := NewClient(Config{KeyID: "KEY1234567", TeamID: "TEAM123456", Topic: "xyz.astradia.app", Key: key})
	c.http = production.server.Client()
	c.production = production.server.URL
	c.sandbox = production.server.URL
	if sandbox != nil {
		// One client trusts one stand-in's certificate; a second stand-in is
		// reached through its own, with the same settings.
		c.sandbox = sandbox.server.URL
		c.http.Transport.(*http.Transport).TLSClientConfig.RootCAs.AddCert(sandbox.server.Certificate())
	}
	return c
}

var token = bytes.Repeat([]byte{0xAB}, 32)

func TestANotificationReachesAppleSignedAndAddressed(t *testing.T) {
	key := testKey(t)
	production := newApple(t)
	c := testClient(t, key, production, nil)
	at := time.Unix(1_800_000_000, 0)
	c.now = func() time.Time { return at }

	outcome, why := c.Send(context.Background(), false, token, Notification{Body: "luna wrote on your wall.", Kind: WallComment, Collapse: "abc"})
	if outcome != Delivered || why != "" {
		t.Fatalf("outcome %v %q", outcome, why)
	}
	got := production.requests()
	if len(got) != 1 {
		t.Fatalf("%d requests", len(got))
	}
	r := got[0]
	if r.proto != "HTTP/2.0" {
		t.Errorf("sent over %s; Apple's push service takes HTTP/2 only", r.proto)
	}
	if want := "/3/device/" + strings.Repeat("ab", 32); r.path != want {
		t.Errorf("path %s, want %s", r.path, want)
	}
	for name, want := range map[string]string{
		"apns-topic":       "xyz.astradia.app",
		"apns-push-type":   "alert",
		"apns-priority":    "10",
		"apns-collapse-id": "abc",
		"apns-expiration":  fmt.Sprint(at.Add(24 * time.Hour).Unix()),
	} {
		if r.header.Get(name) != want {
			t.Errorf("%s = %q, want %q", name, r.header.Get(name), want)
		}
	}
	var sent struct {
		APS struct {
			Alert struct {
				Body string `json:"body"`
			} `json:"alert"`
			Sound  string `json:"sound"`
			Thread string `json:"thread-id"`
		} `json:"aps"`
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(r.body, &sent); err != nil {
		t.Fatal(err)
	}
	if sent.APS.Alert.Body != "luna wrote on your wall." || sent.APS.Sound != "default" || sent.APS.Thread != "friends" || sent.Kind != WallComment {
		t.Errorf("payload %s", r.body)
	}

	// The provider token: ES256 by the push key, naming the key and the team.
	bearer, found := strings.CutPrefix(r.header.Get("authorization"), "bearer ")
	if !found {
		t.Fatalf("authorization %q", r.header.Get("authorization"))
	}
	parsed, err := jwt.Parse(bearer, func(tok *jwt.Token) (any, error) { return &key.PublicKey, nil },
		jwt.WithValidMethods([]string{"ES256"}), jwt.WithTimeFunc(func() time.Time { return at }))
	if err != nil {
		t.Fatalf("provider token does not verify: %v", err)
	}
	claims := parsed.Claims.(jwt.MapClaims)
	if parsed.Header["kid"] != "KEY1234567" || claims["iss"] != "TEAM123456" || claims["iat"] != float64(at.Unix()) {
		t.Errorf("provider token header %v claims %v", parsed.Header, claims)
	}
}

func TestAProviderTokenIsReusedUntilItIsOldOrRefused(t *testing.T) {
	production := newApple(t)
	c := testClient(t, testKey(t), production, nil)
	at := time.Unix(1_800_000_000, 0)
	c.now = func() time.Time { return at }
	send := func() Outcome {
		outcome, _ := c.Send(context.Background(), false, token, Notification{Body: "x", Kind: WallComment})
		return outcome
	}
	bearer := func(i int) string { return production.requests()[i].header.Get("authorization") }

	send()
	at = at.Add(39 * time.Minute)
	send()
	if bearer(0) != bearer(1) {
		t.Error("a new provider token was signed within its life; Apple refuses ones made too often")
	}
	at = at.Add(2 * time.Minute)
	send()
	if bearer(2) == bearer(1) {
		t.Error("a provider token past its life was used again")
	}

	// Apple says the token has expired: a new one is signed and the
	// notification is sent again, once.
	production.answer = func(n int) (int, string) {
		if n == 4 {
			return http.StatusForbidden, `{"reason":"ExpiredProviderToken"}`
		}
		return http.StatusOK, ""
	}
	if got := send(); got != Delivered {
		t.Fatalf("after a refused provider token: %v", got)
	}
	if n := len(production.requests()); n != 5 {
		t.Fatalf("%d requests, want the refused one and one more", n)
	}
	if bearer(3) != bearer(2) || bearer(4) == bearer(3) {
		t.Error("the refused provider token was not replaced")
	}
	// Refused again with a fresh token: it stops there.
	production.answer = func(int) (int, string) { return http.StatusForbidden, `{"reason":"ExpiredProviderToken"}` }
	if got, why := c.Send(context.Background(), false, token, Notification{Body: "x"}); got != Failed || why != "403 ExpiredProviderToken" {
		t.Fatalf("%v %q", got, why)
	}
	if n := len(production.requests()); n != 7 {
		t.Fatalf("%d requests, want two more and no loop", n)
	}
}

func TestApplesAnswersBecomeOutcomes(t *testing.T) {
	production, sandbox := newApple(t), newApple(t)
	c := testClient(t, testKey(t), production, sandbox)
	for _, tc := range []struct {
		status  int
		reply   string
		outcome Outcome
		why     string
	}{
		{http.StatusOK, ``, Delivered, ""},
		{http.StatusBadRequest, `{"reason":"BadDeviceToken"}`, Unknown, "400 BadDeviceToken"},
		{http.StatusBadRequest, `{"reason":"DeviceTokenNotForTopic"}`, Gone, "400 DeviceTokenNotForTopic"},
		{http.StatusBadRequest, `{"reason":"PayloadEmpty"}`, Failed, "400 PayloadEmpty"},
		{http.StatusGone, `{"reason":"Unregistered","timestamp":1}`, Gone, "410 Unregistered"},
		{http.StatusForbidden, `{"reason":"InvalidProviderToken"}`, Failed, "403 InvalidProviderToken"},
		{http.StatusTooManyRequests, `{"reason":"TooManyRequests"}`, Failed, "429 TooManyRequests"},
		{http.StatusServiceUnavailable, `not json`, Failed, "503 unknown"},
		// Nothing free-form from the answer reaches the word that is logged.
		{http.StatusBadRequest, `{"reason":"Bad token ` + strings.Repeat("ab", 32) + `"}`, Failed, "400 unknown"},
		{http.StatusBadRequest, `{"reason":"` + strings.Repeat("A", 49) + `"}`, Failed, "400 unknown"},
	} {
		production.answer = func(int) (int, string) { return tc.status, tc.reply }
		outcome, why := c.Send(context.Background(), false, token, Notification{Body: "x", Kind: WallComment})
		if outcome != tc.outcome || why != tc.why {
			t.Errorf("%d %s: %v %q, want %v %q", tc.status, tc.reply, outcome, why, tc.outcome, tc.why)
		}
	}
	if n := len(sandbox.requests()); n != 0 {
		t.Fatalf("%d notifications for the released app went to the development service", n)
	}
	// The development service is asked only for an address said to be its own.
	if outcome, _ := c.Send(context.Background(), true, token, Notification{Body: "x"}); outcome != Delivered || len(sandbox.requests()) != 1 {
		t.Fatalf("development address: %v, %d requests", outcome, len(sandbox.requests()))
	}
	// Apple not answering is a failure, not a verdict on the address.
	sandbox.server.Close()
	if outcome, why := c.Send(context.Background(), true, token, Notification{Body: "x"}); outcome != Failed || why != "unreachable" {
		t.Fatalf("unreachable: %v %q", outcome, why)
	}
}

func TestTheKeyIsReadInEveryFormAVariableCarriesIt(t *testing.T) {
	key := testKey(t)
	der, err := x509.MarshalPKCS8PrivateKey(key)
	if err != nil {
		t.Fatal(err)
	}
	file := string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: der}))
	env := func(apnsKey string) func(string) string {
		return func(name string) string {
			return map[string]string{"APNS_KEY": apnsKey, "APNS_KEY_ID": " KEY1234567 ", "APNS_TEAM_ID": "TEAM123456"}[name]
		}
	}
	for name, value := range map[string]string{
		"as the file is":      file,
		"line breaks escaped": strings.ReplaceAll(file, "\n", `\n`),
		"the base64 alone":    base64.StdEncoding.EncodeToString(der),
	} {
		cfg, err := FromEnv(env(value))
		if err != nil || cfg == nil || !cfg.Key.Equal(key) || cfg.KeyID != "KEY1234567" || cfg.Topic != DefaultTopic {
			t.Errorf("%s: %+v %v", name, cfg, err)
		}
	}

	// No key: no notifications, and nothing wrong.
	if cfg, err := FromEnv(func(string) string { return "" }); cfg != nil || err != nil {
		t.Fatalf("unset: %v %v", cfg, err)
	}
	// What is wrong is named by its variable, and the value never appears.
	other, _ := ecdsa.GenerateKey(elliptic.P384(), rand.Reader)
	otherDER, _ := x509.MarshalPKCS8PrivateKey(other)
	for name, getenv := range map[string]func(string) string{
		"APNS_KEY":     env("not-a-key-" + base64.StdEncoding.EncodeToString(der[:20])),
		"APNS_KEY ":    env(base64.StdEncoding.EncodeToString(otherDER)),
		"APNS_KEY_ID":  func(n string) string { return map[string]string{"APNS_KEY": file, "APNS_TEAM_ID": "T"}[n] },
		"APNS_TEAM_ID": func(n string) string { return map[string]string{"APNS_KEY": file, "APNS_KEY_ID": "K"}[n] },
	} {
		cfg, err := FromEnv(getenv)
		if cfg != nil || err == nil || !strings.Contains(err.Error(), strings.TrimSpace(name)) {
			t.Errorf("%s: %v %v", name, cfg, err)
			continue
		}
		if strings.Contains(err.Error(), "not-a-key") || strings.Contains(err.Error(), base64.StdEncoding.EncodeToString(der[:20])) {
			t.Errorf("%s: the error carries the value: %v", name, err)
		}
	}
}
