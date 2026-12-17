package hlinfo

import (
	"context"
	"sync"
	"time"
)

// Hyperliquid limits REST requests to 1,200 weight a minute per IP. An info
// request weighs 20 and a fill history one more for every 20 fills it
// returns, so a full page of 2,000 fills weighs 120 and the longest read
// (maxFillPages pages) the IP's whole minute.
const (
	pageWeight     = 20
	fillsPerWeight = 20
)

// This process's share: at most budgetBurst at once, refilled at
// budgetPerMinute. Over any minute that is at most 1,200, the IP's whole
// limit, even when everything this process reads starts at the same moment;
// read after read it is 600, half of it, leaving the rest to whatever else
// reaches the exchange from the same address. A track record read when the
// budget is full gets about seven pages (14,000 fills) within its 25 s;
// beyond that it is cut short and says so, as at the page cap.
const (
	budgetBurst     = 600
	budgetPerMinute = 600
)

// fillsWeight is what a reply of n fills costs on top of its request weight.
func fillsWeight(n int) float64 {
	return float64((n + fillsPerWeight - 1) / fillsPerWeight)
}

// pageMargin is the time kept back for the request itself when deciding
// whether a page can still be waited for.
const pageMargin = 2 * time.Second

// Budget paces reads against the per-IP limit: a token bucket of request
// weight. Safe for concurrent use.
type Budget struct {
	mu      sync.Mutex
	burst   float64
	perSec  float64
	level   float64 // weight available now; below zero is a debt
	updated time.Time

	now   func() time.Time
	sleep func(ctx context.Context, d time.Duration) error
}

// NewBudget starts full.
func NewBudget(burst, perMinute float64) *Budget {
	return &Budget{
		burst: burst, perSec: perMinute / 60, level: burst, updated: time.Now(),
		now: time.Now, sleep: sleepCtx,
	}
}

func sleepCtx(ctx context.Context, d time.Duration) error {
	if d <= 0 {
		return ctx.Err()
	}
	t := time.NewTimer(d)
	defer t.Stop()
	select {
	case <-t.C:
		return nil
	case <-ctx.Done():
		return ctx.Err()
	}
}

// refill brings the level up to now. The caller holds mu.
func (b *Budget) refill() {
	now := b.now()
	if elapsed := now.Sub(b.updated).Seconds(); elapsed > 0 {
		b.level = min(b.burst, b.level+elapsed*b.perSec)
	}
	b.updated = now
}

// reserve takes w and says how long to wait before using it. When that wait
// would be longer than maxWait nothing is taken and ok is false.
func (b *Budget) reserve(w float64, maxWait time.Duration) (wait time.Duration, ok bool) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.refill()
	if short := w - b.level; short > 0 {
		wait = time.Duration(short / b.perSec * float64(time.Second))
	}
	if wait > maxWait {
		return 0, false
	}
	b.level -= w
	return wait, true
}

// charge takes weight learned only from the reply. It may leave a debt that
// later reads wait off.
func (b *Budget) charge(w float64) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.refill()
	b.level -= w
}

// spend empties the budget for a minute: the upstream answered 429, so this
// IP's minute is gone whatever the count here says.
func (b *Budget) spend() {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.refill()
	b.level = min(b.level, -60*b.perSec)
}

// patience is how long a read may wait for its next page: until ctx ends,
// less the time the page itself takes.
func (b *Budget) patience(ctx context.Context) time.Duration {
	deadline, ok := ctx.Deadline()
	if !ok {
		return time.Minute
	}
	return deadline.Sub(b.now()) - pageMargin
}
