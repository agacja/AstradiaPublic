package httpapi

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net/http"
	"net/http/httptest"
	"os"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/gin-gonic/gin"

	"astradia/server-go/internal/hlinfo"
	"astradia/server-go/internal/store"
	"astradia/server-go/internal/store/storetest"
	"astradia/server-go/internal/track"
)

const (
	alice = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	bob   = "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"

	// settle is how long a test waits for callers it has started to reach
	// the point where they wait on a read. It only ever makes an assertion
	// stricter: a caller that is late joins the read or the cache instead, so
	// a slow machine cannot turn a pass into a failure.
	settle = 100 * time.Millisecond
	// patience bounds every wait, so a hang fails the test instead of
	// stalling the run.
	patience = 5 * time.Second
)

// memberNet is the net result each address's fill history adds up to, so a
// report can be matched to the member it was built for.
var memberNet = map[string]float64{alice: 10, bob: -4}

// fillsFor is one long opened and closed for the address's net result.
func fillsFor(addr string) string {
	fills := []hlinfo.Fill{
		{Coin: "BTC", Time: 1000, Tid: 1, Side: "B", Dir: "Open Long", Sz: "1", Px: "100", StartPosition: "0", ClosedPnl: "0", Fee: "0"},
		{Coin: "BTC", Time: 2000, Tid: 2, Side: "A", Dir: "Close Long", Sz: "1", Px: "110", StartPosition: "1", ClosedPnl: strconv.FormatFloat(memberNet[addr], 'f', -1, 64), Fee: "0"},
	}
	raw, err := json.Marshal(fills)
	if err != nil {
		panic(err)
	}
	return string(raw)
}

func healthy(addr string) (int, string) { return http.StatusOK, fillsFor(addr) }

// fakeHL stands in for Hyperliquid's /info endpoint. It counts the reads each
// address causes and holds every answer back until the test releases it, so a
// test decides how many callers are waiting when the read completes.
type fakeHL struct {
	srv     *httptest.Server
	arrived chan string   // one address per request received
	hold    chan struct{} // answers wait for this to close
	release func()

	mu      sync.Mutex
	hits    map[string]int
	aborted int // requests whose caller hung up before the answer
	answer  func(addr string) (int, string)
}

func newFakeHL(t *testing.T) *fakeHL {
	t.Helper()
	f := &fakeHL{
		arrived: make(chan string, 1024),
		hold:    make(chan struct{}),
		hits:    map[string]int{},
		answer:  healthy,
	}
	var once sync.Once
	f.release = func() { once.Do(func() { close(f.hold) }) }
	f.srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Type string `json:"type"`
			User string `json:"user"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil || req.Type != "userFillsByTime" {
			http.Error(w, "bad request", http.StatusBadRequest)
			return
		}
		f.mu.Lock()
		f.hits[req.User]++
		f.mu.Unlock()
		f.arrived <- req.User

		select {
		case <-f.hold:
		case <-r.Context().Done():
			f.mu.Lock()
			f.aborted++
			f.mu.Unlock()
			return
		}
		f.mu.Lock()
		answer := f.answer
		f.mu.Unlock()
		status, body := answer(req.User)
		w.Header().Set("Content-Type", "application/json")
		w.WriteHeader(status)
		_, _ = io.WriteString(w, body)
	}))
	// Close waits for handlers still holding an answer, so let them go first.
	t.Cleanup(func() {
		f.release()
		f.srv.Close()
	})
	return f
}

func (f *fakeHL) reports() *trackReports {
	reports := newTrackReports(&hlinfo.Client{URL: f.srv.URL, HTTP: f.srv.Client()}, nil)
	// Most tests are about one read at a time; the hold on a failed read has
	// a test of its own.
	reports.hold, reports.limitHold = 0, 0
	return reports
}

func (f *fakeHL) setAnswer(answer func(addr string) (int, string)) {
	f.mu.Lock()
	f.answer = answer
	f.mu.Unlock()
}

func (f *fakeHL) counts() (hits map[string]int, aborted int) {
	f.mu.Lock()
	defer f.mu.Unlock()
	hits = map[string]int{}
	for k, v := range f.hits {
		hits[k] = v
	}
	return hits, f.aborted
}

// awaitArrivals blocks until n reads have reached the upstream.
func (f *fakeHL) awaitArrivals(t *testing.T, n int) {
	t.Helper()
	for i := 0; i < n; i++ {
		select {
		case <-f.arrived:
		case <-time.After(patience):
			t.Fatalf("only %d of %d reads reached the upstream", i, n)
		}
	}
}

func (f *fakeHL) wantHits(t *testing.T, when string, want map[string]int) {
	t.Helper()
	got, _ := f.counts()
	if len(got) != len(want) {
		t.Fatalf("%s: upstream reads %v, want %v", when, got, want)
	}
	for addr, n := range want {
		if got[addr] != n {
			t.Fatalf("%s: upstream reads %v, want %v", when, got, want)
		}
	}
}

type trackAnswer struct {
	addr string
	rep  *track.Report
	err  error
}

// ask starts one caller and delivers its answer on out.
func ask(ctx context.Context, reports *trackReports, addr string, days int, out chan<- trackAnswer) {
	go func() {
		rep, err := reports.get(ctx, addr, days)
		out <- trackAnswer{addr: addr, rep: rep, err: err}
	}()
}

func await(t *testing.T, out <-chan trackAnswer) trackAnswer {
	t.Helper()
	select {
	case a := <-out:
		return a
	case <-time.After(patience):
		t.Fatal("a caller never got an answer")
		return trackAnswer{}
	}
}

// wantOwnReport fails unless a carries the report built from its own
// address's fills.
func wantOwnReport(t *testing.T, a trackAnswer) {
	t.Helper()
	if a.err != nil {
		t.Fatalf("%s: unexpected error: %v", a.addr, a.err)
	}
	if a.rep == nil || a.rep.Fills != 2 || a.rep.Net != memberNet[a.addr] {
		t.Fatalf("%s: got report %+v, want the one netting %v", a.addr, a.rep, memberNet[a.addr])
	}
}

func TestTrackReportsShareOneUpstreamRead(t *testing.T) {
	type request struct {
		addr string
		days int
	}
	const each = 12 // concurrent callers per distinct request
	cases := []struct {
		name     string
		requests []request
		wantHits map[string]int
	}{
		{"identical requests share one read", []request{{alice, 90}}, map[string]int{alice: 1}},
		{"two members never share a read", []request{{alice, 90}, {bob, 90}}, map[string]int{alice: 1, bob: 1}},
		{"one member's windows are separate reads", []request{{alice, 30}, {alice, 365}}, map[string]int{alice: 2}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			hl := newFakeHL(t)
			reports := hl.reports()
			out := make(chan trackAnswer, len(tc.requests)*each)
			for i := 0; i < each; i++ {
				for _, r := range tc.requests {
					ask(context.Background(), reports, r.addr, r.days, out)
				}
			}

			// Every answer is still held upstream, so nothing is cached yet:
			// a caller that did not join a read would have started its own.
			hl.awaitArrivals(t, len(tc.requests))
			time.Sleep(settle)
			hl.wantHits(t, "while the reads are in flight", tc.wantHits)

			hl.release()
			reportOf := map[string]*track.Report{}
			for i := 0; i < len(tc.requests)*each; i++ {
				a := await(t, out)
				wantOwnReport(t, a)
				reportOf[a.addr] = a.rep
			}
			if len(tc.wantHits) == 2 && reportOf[alice] == reportOf[bob] {
				t.Fatal("two members were handed the same report")
			}
			hl.wantHits(t, "after every caller was answered", tc.wantHits)
		})
	}
}

func TestTrackReportsOutliveTheCallerThatStartedTheRead(t *testing.T) {
	cases := []struct {
		name string
		// first builds the context of the caller that starts the read.
		first   func() (context.Context, context.CancelFunc)
		cancel  bool // cancel it by hand, rather than wait for its deadline
		wantErr error
		others  int // callers that join the read and stay
	}{
		{
			name:    "the first caller cancels",
			first:   func() (context.Context, context.CancelFunc) { return context.WithCancel(context.Background()) },
			cancel:  true,
			wantErr: context.Canceled,
			others:  3,
		},
		{
			name: "the first caller's deadline passes",
			first: func() (context.Context, context.CancelFunc) {
				return context.WithTimeout(context.Background(), 2*settle)
			},
			wantErr: context.DeadlineExceeded,
			others:  3,
		},
		{
			name:    "every caller leaves",
			first:   func() (context.Context, context.CancelFunc) { return context.WithCancel(context.Background()) },
			cancel:  true,
			wantErr: context.Canceled,
			others:  0,
		},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			hl := newFakeHL(t)
			reports := hl.reports()

			ctx, cancel := tc.first()
			defer cancel()
			first := make(chan trackAnswer, 1)
			ask(ctx, reports, alice, 90, first)
			hl.awaitArrivals(t, 1) // the read is in flight, and the first caller started it

			others := make(chan trackAnswer, tc.others)
			for i := 0; i < tc.others; i++ {
				ask(context.Background(), reports, alice, 90, others)
			}
			time.Sleep(settle)

			if tc.cancel {
				cancel()
			}
			// The answer is still held upstream, so the first caller can only
			// be returning because its own context ended.
			if a := await(t, first); !errors.Is(a.err, tc.wantErr) {
				t.Fatalf("first caller: got (%v, %v), want %v", a.rep, a.err, tc.wantErr)
			}
			time.Sleep(settle)
			if _, aborted := hl.counts(); aborted != 0 {
				t.Fatal("the shared read was torn down with the caller that started it")
			}

			hl.release()
			for i := 0; i < tc.others; i++ {
				wantOwnReport(t, await(t, others))
			}
			// The read lands in the cache whoever is left to see it: a later
			// caller joins it or finds it stored, and never reads again.
			late := make(chan trackAnswer, 1)
			ask(context.Background(), reports, alice, 90, late)
			wantOwnReport(t, await(t, late))
			hl.wantHits(t, "after the late caller", map[string]int{alice: 1})
		})
	}
}

func TestTrackReportsNeverCacheAFailedRead(t *testing.T) {
	const waiting = 4
	cases := []struct {
		name string
		// fail is the upstream's first answer. nil leaves the answer held, so
		// the read runs into its own timeout.
		fail    func(addr string) (int, string)
		wantErr error // nil accepts any error
	}{
		{"upstream error", func(string) (int, string) { return http.StatusInternalServerError, `{"error":"boom"}` }, nil},
		{"upstream rate limit", func(string) (int, string) { return http.StatusTooManyRequests, "rate limited" }, nil},
		{"a body that is not a fill list", func(string) (int, string) { return http.StatusOK, `{"unexpected":true}` }, nil},
		{"an upstream slower than the read's own timeout", nil, context.DeadlineExceeded},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			hl := newFakeHL(t)
			reports := hl.reports()
			if tc.fail == nil {
				reports.timeout = 2 * settle
			} else {
				hl.setAnswer(tc.fail)
			}

			// No caller sets a deadline: whatever ends the wait is the read.
			out := make(chan trackAnswer, waiting)
			for i := 0; i < waiting; i++ {
				ask(context.Background(), reports, alice, 90, out)
			}
			hl.awaitArrivals(t, 1)
			time.Sleep(settle)
			if tc.fail != nil {
				hl.release()
			}
			for i := 0; i < waiting; i++ {
				a := await(t, out)
				if a.err == nil {
					t.Fatalf("caller %d got a report from a failed read: %+v", i, a.rep)
				}
				if tc.wantErr != nil && !errors.Is(a.err, tc.wantErr) {
					t.Fatalf("caller %d: got %v, want %v", i, a.err, tc.wantErr)
				}
			}
			// Normally one: the callers shared the read. A caller that only
			// got going after it had failed reads again, by design, so the
			// count is taken rather than assumed.
			failed, _ := hl.counts()
			if failed[alice] < 1 || failed[alice] > waiting {
				t.Fatalf("upstream reads after the failure: %v", failed)
			}

			// The upstream recovers. The failure was not remembered, so the
			// next request reads again; the success is, so the one after
			// does not.
			hl.setAnswer(healthy)
			hl.release()
			for i := 0; i < 2; i++ {
				again := make(chan trackAnswer, 1)
				ask(context.Background(), reports, alice, 90, again)
				wantOwnReport(t, await(t, again))
				hl.wantHits(t, "after the upstream recovered", map[string]int{alice: failed[alice] + 1})
			}
		})
	}
}

// A panic inside a shared read must stay one request's failure. singleflight
// re-raises it on a goroutine nothing can recover, which ends the process.
func TestTrackReportsTurnAPanicInASharedReadIntoAnError(t *testing.T) {
	logs := log.Writer()
	log.SetOutput(io.Discard) // the recovered panic is logged with its stack
	t.Cleanup(func() { log.SetOutput(logs) })

	// A client with no HTTP client panics on its first request.
	reports := newTrackReports(&hlinfo.Client{URL: "http://127.0.0.1:1/info"}, nil)
	for i := 0; i < 2; i++ {
		out := make(chan trackAnswer, 1)
		ask(context.Background(), reports, alice, 90, out)
		if a := await(t, out); a.err == nil {
			t.Fatalf("attempt %d: got a report from a read that panicked: %+v", i, a.rep)
		}
	}
}

// A failed read stands for a moment: requests in that time are answered with
// the failure and do not reach the upstream, another address is unaffected,
// and once the moment has passed the upstream is read again.
func TestTrackReportsHoldAFailedReadBriefly(t *testing.T) {
	hl := newFakeHL(t)
	reports := hl.reports()
	reports.hold = 6 * settle
	hl.setAnswer(func(string) (int, string) { return http.StatusServiceUnavailable, "unavailable" })
	hl.release()

	first := make(chan trackAnswer, 1)
	ask(context.Background(), reports, alice, 90, first)
	if a := await(t, first); a.err == nil {
		t.Fatalf("a failed read gave a report: %+v", a.rep)
	}
	hl.wantHits(t, "after the failed read", map[string]int{alice: 1})

	// While it stands, nobody asking for the same thing reaches the upstream,
	// even though the upstream has recovered.
	hl.setAnswer(healthy)
	for i := 0; i < 5; i++ {
		held := make(chan trackAnswer, 1)
		ask(context.Background(), reports, alice, 90, held)
		if a := await(t, held); !errors.Is(a.err, errUpstreamHeld) {
			t.Fatalf("request %d while the failure stands: %v", i, a.err)
		}
	}
	hl.wantHits(t, "while the failure stands", map[string]int{alice: 1})

	// Another member is read as usual.
	other := make(chan trackAnswer, 1)
	ask(context.Background(), reports, bob, 90, other)
	if a := await(t, other); a.err != nil {
		t.Fatalf("another address during the hold: %v", a.err)
	}

	// Once it has passed, the next request reads again and gets its report.
	time.Sleep(7 * settle)
	again := make(chan trackAnswer, 1)
	ask(context.Background(), reports, alice, 90, again)
	wantOwnReport(t, await(t, again))
	hl.wantHits(t, "after the hold", map[string]int{alice: 2, bob: 1})
}

// The track record's bot log, end to end: rows written the way RecordTrade
// writes them (the format the Rust worker writes again) come back in the
// reply newest first, field by field, next to the exchange's report.
func TestTrackRecordShowsTheBotLogWrittenTheRecordTradeWay(t *testing.T) {
	dsn, fx := storetest.Schema(t)
	storetest.BotTrades(t, fx)
	ctx := context.Background()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)
	storetest.AddUsers(t, fx, "trader")
	if _, err := fx.Exec(ctx, `UPDATE users SET wallet_address = $1 WHERE id = 'trader'`, alice); err != nil {
		t.Fatal(err)
	}
	if err := st.RecordTrade(ctx, "trader", "ETH", "CLOSE", "SHORT", 1.5, 3000.5, 2, "failed", "not enough margin"); err != nil {
		t.Fatal(err)
	}
	if err := st.RecordTrade(ctx, "trader", "BTC", "OPEN/INCREASE", "LONG", 0.0123456789, 65000.12, 3, "executed", ""); err != nil {
		t.Fatal(err)
	}

	hl := newFakeHL(t)
	hl.release()
	gin.SetMode(gin.TestMode)
	r := gin.New()
	g := r.Group("/api", func(c *gin.Context) { c.Set("userId", c.GetHeader("x-test-user")) })
	registerTrack(g, st, hl.reports(), TrackRequestBudget)

	req := httptest.NewRequest(http.MethodGet, "/api/track-record?days=30", nil)
	req.Header.Set("x-test-user", "trader")
	w := httptest.NewRecorder()
	r.ServeHTTP(w, req)
	if w.Code != http.StatusOK {
		t.Fatalf("track record: %d %s", w.Code, w.Body.String())
	}
	var reply struct {
		HasWallet bool `json:"hasWallet"`
		Report    struct {
			Net float64 `json:"net"`
		} `json:"report"`
		BotLog []map[string]any `json:"botLog"`
	}
	if err := json.Unmarshal(w.Body.Bytes(), &reply); err != nil {
		t.Fatal(err)
	}
	if !reply.HasWallet || reply.Report.Net != memberNet[alice] || len(reply.BotLog) != 2 {
		t.Fatalf("reply: %s", w.Body.String())
	}
	newest, older := reply.BotLog[0], reply.BotLog[1]
	if newest["coin"] != "BTC" || newest["action"] != "OPEN/INCREASE" || newest["side"] != "LONG" ||
		newest["size"] != 0.0123456789 || newest["price"] != 65000.12 || newest["leverage"] != float64(3) ||
		newest["status"] != "executed" || len(fmt.Sprint(newest["createdAt"])) < len("2006-01-02 15:04:05") {
		t.Fatalf("newest entry: %v", newest)
	}
	if older["coin"] != "ETH" || older["status"] != "failed" {
		t.Fatalf("older entry: %v", older)
	}
	// The error text a failed order recorded stays in the table: the reply
	// carries no such field.
	if _, has := older["error"]; has {
		t.Fatalf("the bot log reply carries the recorded error: %v", older)
	}
}

// A track-record request ends at its budget even while the shared read it
// waits for goes on (that read keeps its own, longer budget, and fills the
// cache for the next request).
func TestTrackRecordRequestsEndAtTheirBudget(t *testing.T) {
	dsn, fx := storetest.Schema(t)
	ctx := context.Background()
	st, err := store.Open(ctx, dsn)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(st.Close)
	storetest.AddUsers(t, fx, "trader")
	if _, err := fx.Exec(ctx, `UPDATE users SET wallet_address = $1 WHERE id = 'trader'`, alice); err != nil {
		t.Fatal(err)
	}
	hl := newFakeHL(t) // never answers until released
	gin.SetMode(gin.TestMode)
	r := gin.New()
	g := r.Group("/api", func(c *gin.Context) { c.Set("userId", c.GetHeader("x-test-user")) })
	const budget = 200 * time.Millisecond
	registerTrack(g, st, hl.reports(), budget)

	req := httptest.NewRequest(http.MethodGet, "/api/track-record", nil)
	req.Header.Set("x-test-user", "trader")
	w := httptest.NewRecorder()
	start := time.Now()
	r.ServeHTTP(w, req)
	if took := time.Since(start); w.Code != http.StatusBadGateway || took > budget+2*time.Second {
		t.Fatalf("with the upstream silent: %d after %v, want 502 soon after %v", w.Code, took, budget)
	}
	if TrackRequestBudget <= trackFetchTimeout {
		t.Fatalf("the request budget %v is shorter than the shared read's %v", TrackRequestBudget, trackFetchTimeout)
	}
}

// A read the exchange refused for its rate limit stands for limitHold, the
// minute the exchange counts in, not for the brief hold of other failures.
func TestTrackReportsHoldARateLimitedReadLonger(t *testing.T) {
	hl := newFakeHL(t)
	reports := hl.reports()
	reports.hold, reports.limitHold = settle, time.Hour
	hl.setAnswer(func(addr string) (int, string) {
		if addr == alice {
			return http.StatusTooManyRequests, "slow down"
		}
		return http.StatusInternalServerError, "oops"
	})
	hl.release()
	for _, addr := range []string{alice, bob} {
		out := make(chan trackAnswer, 1)
		ask(context.Background(), reports, addr, 90, out)
		if a := await(t, out); a.err == nil {
			t.Fatalf("%s: a failed read gave a report", addr)
		}
	}
	hl.setAnswer(healthy)
	time.Sleep(3 * settle) // past the brief hold, far inside the long one
	for addr, wantHeld := range map[string]bool{alice: true, bob: false} {
		out := make(chan trackAnswer, 1)
		ask(context.Background(), reports, addr, 90, out)
		a := await(t, out)
		if held := errors.Is(a.err, errUpstreamHeld); held != wantHeld {
			t.Fatalf("%s: held %v (%v), want %v", addr, held, a.err, wantHeld)
		}
	}
}

// A failed read is logged as a fixed word: never the upstream's body, nor a
// decoder's message quoting it.
func TestAFailedTrackReadIsLoggedByKindOnly(t *testing.T) {
	var logged strings.Builder
	log.SetOutput(&logged)
	t.Cleanup(func() { log.SetOutput(os.Stderr) })
	hl := newFakeHL(t)
	reports := hl.reports()
	hl.setAnswer(func(string) (int, string) { return http.StatusOK, `<html>maintenance page, ticket 7f3a</html>` })
	hl.release()
	out := make(chan trackAnswer, 1)
	ask(context.Background(), reports, alice, 90, out)
	if a := await(t, out); a.err == nil {
		t.Fatal("a reply that is not JSON gave a report")
	}
	if got := logged.String(); !strings.Contains(got, "track record: upstream read failed: decode") ||
		strings.Contains(got, "<") || strings.Contains(got, "ticket") || strings.Contains(got, "invalid character") {
		t.Fatalf("log: %q", got)
	}
}

// fullPages stands in for an upstream whose every page is full (2,000 fills,
// later than the cursor), so only the page cap or the budget stops a read.
func fullPages(t *testing.T) *httptest.Server {
	t.Helper()
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			StartTime int64 `json:"startTime"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		fills := make([]hlinfo.Fill, 2000)
		for i := range fills {
			at := req.StartTime + int64(i) + 1
			fills[i] = hlinfo.Fill{Coin: "BTC", Time: at, Tid: at, Side: "B", Dir: "Open Long", Sz: "1", Px: "1",
				StartPosition: strconv.Itoa(i), ClosedPnl: "0", Fee: "0"}
		}
		_ = json.NewEncoder(w).Encode(fills)
	}))
	t.Cleanup(srv.Close)
	return srv
}

// A read the budget cut short gives a report that says it is partial and is
// held only briefly, never for the minute a whole one is kept.
func TestAReportTheBudgetCutShortIsPartialAndHeldBriefly(t *testing.T) {
	srv := fullPages(t)
	// Room for one page; the next cannot be paid for within the read's time.
	client := &hlinfo.Client{URL: srv.URL, HTTP: srv.Client(), Budget: hlinfo.NewBudget(20, 60)}
	reports := newTrackReports(client, nil)
	reports.timeout = 3 * time.Second
	reports.partialTTL = 300 * time.Millisecond
	rep, err := reports.get(context.Background(), alice, 90)
	if err != nil || !rep.Truncated || rep.Fills != 2000 {
		t.Fatalf("report %+v, err %v", rep, err)
	}
	if body, _ := json.Marshal(rep); !strings.Contains(string(body), `"truncated":true`) {
		t.Fatalf("the reply does not say it is partial: %s", body)
	}
	key := alice + ":90"
	if _, ok := reports.cached(key); !ok {
		t.Fatal("not held at all")
	}
	time.Sleep(400 * time.Millisecond)
	if _, ok := reports.cached(key); ok {
		t.Fatal("a partial report is still held as if it were the whole window")
	}
}

// A read stopped by the page cap gets no further when read again: it is kept
// like any other report, and also says it is partial.
func TestAReportCutAtThePageCapIsKeptAndSaysSo(t *testing.T) {
	srv := fullPages(t)
	reports := newTrackReports(&hlinfo.Client{URL: srv.URL, HTTP: srv.Client()}, nil)
	reports.partialTTL = 300 * time.Millisecond
	rep, err := reports.get(context.Background(), alice, 90)
	if err != nil || !rep.Truncated || rep.Fills != 20000 {
		t.Fatalf("report fills %d truncated %v, err %v", rep.Fills, rep.Truncated, err)
	}
	time.Sleep(400 * time.Millisecond)
	if _, ok := reports.cached(alice + ":90"); !ok {
		t.Fatal("a page-capped report was dropped like a budget-cut one")
	}
}
