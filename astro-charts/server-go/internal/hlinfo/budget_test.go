package hlinfo

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// An error reply is reported by its status alone: the upstream's own text
// never reaches an error, and so never a log line.
func TestErrorRepliesAreReportedByTheirStatusOnly(t *testing.T) {
	const providerText = "internal detail 7f3a: account 0xabc"
	for status, want := range map[int]error{http.StatusTooManyRequests: ErrRateLimited, http.StatusInternalServerError: nil, http.StatusBadRequest: nil} {
		srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			http.Error(w, providerText, status)
		}))
		c := &Client{URL: srv.URL, HTTP: srv.Client()}
		_, _, err := c.UserFillsByTime(context.Background(), "0xabc", 1)
		srv.Close()
		if err == nil || strings.Contains(err.Error(), "internal detail") || strings.Contains(err.Error(), "0xabc") {
			t.Fatalf("status %d: error %v", status, err)
		}
		if want != nil && !errors.Is(err, want) {
			t.Fatalf("status %d: %v, want %v", status, err, want)
		}
		if want == nil && !strings.Contains(err.Error(), strconv.Itoa(status)) {
			t.Fatalf("status %d: the error does not name the status: %v", status, err)
		}
	}
}

// A reply over the cap is refused, whether it announces its length or not.
func TestRepliesOverTheCapAreRefused(t *testing.T) {
	big := bytes.Repeat([]byte(" "), maxResponseBytes+1)
	for name, announce := range map[string]bool{"with a length": true, "without": false} {
		resp := &http.Response{Body: io.NopCloser(bytes.NewReader(big)), ContentLength: -1}
		if announce {
			resp.ContentLength = int64(len(big))
		}
		if _, err := readBody(resp); !errors.Is(err, errResponseTooLarge) {
			t.Fatalf("%s: %v", name, err)
		}
	}
	exact := bytes.Repeat([]byte("x"), maxResponseBytes)
	if raw, err := readBody(&http.Response{Body: io.NopCloser(bytes.NewReader(exact)), ContentLength: -1}); err != nil || len(raw) != len(exact) {
		t.Fatalf("a reply at the cap: %d bytes, %v", len(raw), err)
	}
}

// A reply that announces its length is read into one buffer of that size.
func TestARepliedLengthIsReadIntoOneBuffer(t *testing.T) {
	fills, _ := json.Marshal(page(1000, pageSize))
	body := bytes.NewReader(fills)
	resp := &http.Response{Body: io.NopCloser(body), ContentLength: int64(len(fills))}
	read := func() {
		body.Reset(fills)
		raw, err := readBody(resp)
		if err != nil || len(raw) != len(fills) {
			t.Fatalf("%d bytes, %v", len(raw), err)
		}
	}
	if n := testing.AllocsPerRun(10, read); n != 1 {
		t.Fatalf("%v allocations for one reply, want 1", n)
	}
	r := testing.Benchmark(func(b *testing.B) {
		for i := 0; i < b.N; i++ {
			read()
		}
	})
	// Once, give or take the allocator's rounding up to whole pages; growing
	// a buffer to fit allocated it more than twice over.
	if per := r.AllocedBytesPerOp(); per > int64(len(fills))*17/16 {
		t.Fatalf("%d bytes allocated for a %d-byte reply", per, len(fills))
	}
}

// fakeTime is a clock that moves only when the budget waits.
type fakeTime struct {
	mu  sync.Mutex
	now time.Time
}

func (f *fakeTime) Now() time.Time { f.mu.Lock(); defer f.mu.Unlock(); return f.now }

func (f *fakeTime) Sleep(ctx context.Context, d time.Duration) error {
	f.mu.Lock()
	f.now = f.now.Add(d)
	f.mu.Unlock()
	return ctx.Err()
}

func fakeBudget(burst, perMinute float64) (*Budget, *fakeTime) {
	clock := &fakeTime{now: time.Now()}
	b := NewBudget(burst, perMinute)
	b.now, b.sleep, b.updated = clock.Now, clock.Sleep, clock.now
	return b, clock
}

func TestBudgetArithmetic(t *testing.T) {
	b, clock := fakeBudget(100, 600) // 10 a second
	if wait, ok := b.reserve(100, 0); !ok || wait != 0 {
		t.Fatalf("within the burst: %v %v", wait, ok)
	}
	if _, ok := b.reserve(20, time.Second); ok {
		t.Fatal("took weight that comes back only in 2 s when 1 s was all it could wait")
	}
	if wait, ok := b.reserve(20, 5*time.Second); !ok || wait != 2*time.Second {
		t.Fatalf("an empty budget: %v %v, want 2s", wait, ok)
	}
	_ = clock.Sleep(context.Background(), 2*time.Second)
	b.charge(30) // learned from a reply: now a debt of 30
	if wait, ok := b.reserve(10, time.Minute); !ok || wait != 4*time.Second {
		t.Fatalf("after a debt: %v %v, want 4s", wait, ok)
	}
	_ = clock.Sleep(context.Background(), time.Hour)
	b.spend() // a 429: the minute is gone
	if wait, ok := b.reserve(20, 2*time.Minute); !ok || wait < time.Minute {
		t.Fatalf("after a 429: %v %v, want a minute or more", wait, ok)
	}
}

// fullPages answers every request with a full page of fills, later than the
// cursor, and records when (on the fake clock) each was asked for and how
// heavy its answer was.
type fullPages struct {
	mu    sync.Mutex
	clock *fakeTime
	at    []time.Time
}

func (f *fullPages) client(t *testing.T, b *Budget) *Client {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req fillsRequest
		_ = json.NewDecoder(r.Body).Decode(&req)
		f.mu.Lock()
		f.at = append(f.at, f.clock.Now())
		f.mu.Unlock()
		_ = json.NewEncoder(w).Encode(page(req.StartTime, pageSize))
	}))
	t.Cleanup(srv.Close)
	return &Client{URL: srv.URL, HTTP: srv.Client(), Budget: b}
}

// The heaviest read there is: every page full. Paced, it never spends more
// than the IP's 1,200 a minute; when its time runs out it stops between
// pages and says the history was cut short.
func TestPacedReadsStayUnderTheLimitAndStopInTime(t *testing.T) {
	b, clock := fakeBudget(budgetBurst, budgetPerMinute)
	up := &fullPages{clock: clock}
	c := up.client(t, b)

	ctx, cancel := context.WithDeadline(context.Background(), clock.Now().Add(25*time.Second))
	defer cancel()
	start := clock.Now()
	fills, cut, err := c.UserFillsByTime(ctx, "0xabc", 1000)
	if err != nil || cut != CutByBudget {
		t.Fatalf("cut %v, err %v", cut, err)
	}
	pages := len(up.at)
	if pages < 2 || pages >= maxFillPages || len(fills) != pages*pageSize {
		t.Fatalf("%d pages, %d fills", pages, len(fills))
	}
	if last := up.at[pages-1].Sub(start); last > 25*time.Second-pageMargin {
		t.Fatalf("the last page was asked for %v in, past the read's time", last)
	}
	t.Logf("a 25 s read got %d full pages before its time ran out", pages)

	// More reads, back to back, for ten minutes: no 60 s window holds more
	// than 1,200 of weight.
	for clock.Now().Sub(start) < 10*time.Minute {
		ctx, cancel := context.WithDeadline(context.Background(), clock.Now().Add(25*time.Second))
		_, _, err := c.UserFillsByTime(ctx, "0xabc", 1000)
		cancel()
		if err != nil && !errors.Is(err, ErrBudgetSpent) {
			t.Fatal(err)
		}
		_ = clock.Sleep(context.Background(), time.Second)
	}
	weight := pageWeight + fillsWeight(pageSize)
	for i := range up.at {
		var inWindow float64
		for j := i; j < len(up.at) && up.at[j].Sub(up.at[i]) < time.Minute; j++ {
			inWindow += weight
		}
		if inWindow > 1200 {
			t.Fatalf("%v of weight in the minute from page %d", inWindow, i)
		}
	}
}

// When even the first page cannot be paid for in time, nothing is asked for.
func TestASpentBudgetAsksForNothing(t *testing.T) {
	b, clock := fakeBudget(budgetBurst, budgetPerMinute)
	b.spend()
	up := &fullPages{clock: clock}
	c := up.client(t, b)
	ctx, cancel := context.WithDeadline(context.Background(), clock.Now().Add(25*time.Second))
	defer cancel()
	if _, _, err := c.UserFillsByTime(ctx, "0xabc", 1000); !errors.Is(err, ErrBudgetSpent) || len(up.at) != 0 {
		t.Fatalf("err %v after %d requests", err, len(up.at))
	}
}

// A 429 spends the budget: the next read of the process waits a minute.
func TestA429PausesTheProcess(t *testing.T) {
	b, clock := fakeBudget(budgetBurst, budgetPerMinute)
	var calls atomic.Int32
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if calls.Add(1) == 1 {
			http.Error(w, "slow down", http.StatusTooManyRequests)
			return
		}
		_ = json.NewEncoder(w).Encode([]Fill{})
	}))
	t.Cleanup(srv.Close)
	c := &Client{URL: srv.URL, HTTP: srv.Client(), Budget: b}
	if _, _, err := c.UserFillsByTime(context.Background(), "0xabc", 1); !errors.Is(err, ErrRateLimited) {
		t.Fatal(err)
	}
	// A read with its usual 25 s does not even start.
	short, cancel := context.WithDeadline(context.Background(), clock.Now().Add(25*time.Second))
	defer cancel()
	if _, _, err := c.UserFillsByTime(short, "0xabc", 1); !errors.Is(err, ErrBudgetSpent) || calls.Load() != 1 {
		t.Fatalf("a read just after the 429: %v, %d requests", err, calls.Load())
	}
	// One that may wait, waits the minute out.
	long, cancelLong := context.WithDeadline(context.Background(), clock.Now().Add(5*time.Minute))
	defer cancelLong()
	before := clock.Now()
	if _, _, err := c.UserFillsByTime(long, "0xabc", 1); err != nil {
		t.Fatal(err)
	}
	if waited := clock.Now().Sub(before); waited < time.Minute {
		t.Fatalf("the read after a 429 waited %v", waited)
	}
}

// Every way a read fails has a fixed word, and none of them carries what
// the upstream sent.
func TestFailedReadsAreClassifiedByFixedWords(t *testing.T) {
	const page = `<html><body>gateway secret-token-123</body></html>`
	answer := func(status int, body string) *Client {
		srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			w.WriteHeader(status)
			_, _ = io.WriteString(w, body)
		}))
		t.Cleanup(srv.Close)
		return &Client{URL: srv.URL, HTTP: srv.Client()}
	}
	slow := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case <-r.Context().Done():
		case <-time.After(time.Second):
		}
	}))
	t.Cleanup(slow.Close)
	closed := httptest.NewServer(http.NotFoundHandler())
	closed.Close()
	cancelled, cancel := context.WithCancel(context.Background())
	cancel()

	for _, c := range []struct {
		name   string
		client *Client
		ctx    context.Context
		want   string
	}{
		{"429", answer(http.StatusTooManyRequests, page), context.Background(), "rate_limited"},
		{"503", answer(http.StatusServiceUnavailable, page), context.Background(), "status_503"},
		{"not JSON", answer(http.StatusOK, page), context.Background(), "decode"},
		{"slow", &Client{URL: slow.URL, HTTP: &http.Client{Timeout: 100 * time.Millisecond}}, context.Background(), "timeout"},
		{"no server", &Client{URL: closed.URL, HTTP: &http.Client{}}, context.Background(), "transport"},
		{"cancelled", answer(http.StatusOK, "[]"), cancelled, "canceled"},
	} {
		_, _, err := c.client.UserFillsByTime(c.ctx, "0xabc", 1)
		if got := Kind(err); got != c.want {
			t.Errorf("%s: %q (%v), want %q", c.name, got, err, c.want)
		}
		if err != nil && (strings.Contains(err.Error(), "secret-token") || strings.Contains(err.Error(), "<")) {
			t.Errorf("%s: the error quotes the reply: %v", c.name, err)
		}
	}
	if got := Kind(ErrBudgetSpent); got != "budget" {
		t.Errorf("budget: %q", got)
	}
	if got := Kind(errResponseTooLarge); got != "too_large" {
		t.Errorf("too large: %q", got)
	}
	if _, _, err := (&Client{}).UserFillsByTime(context.Background(), "", 1); Kind(err) != "no_address" {
		t.Errorf("no address: %v", err)
	}
}
