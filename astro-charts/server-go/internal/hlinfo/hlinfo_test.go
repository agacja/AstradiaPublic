package hlinfo

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"sync/atomic"
	"testing"
	"time"
)

const pageSize = 2000 // Hyperliquid's cap on one response

// page builds n consecutive fills starting one millisecond after since.
func page(since int64, n int) []Fill {
	fills := make([]Fill, n)
	for i := range fills {
		at := since + int64(i) + 1
		fills[i] = Fill{Coin: "BTC", Time: at, Tid: at, Side: "B", Dir: "Open Long", Sz: "1", Px: "1"}
	}
	return fills
}

// upstream serves /info from next, which is handed the 1-based number of the
// page being asked for and the cursor the client sent.
func upstream(t *testing.T, next func(n int, since int64) []Fill) (*Client, *atomic.Int64) {
	t.Helper()
	var pages atomic.Int64
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var req fillsRequest
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			http.Error(w, "bad request", http.StatusBadRequest)
			return
		}
		fills := next(int(pages.Add(1)), req.StartTime)
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(fills)
	}))
	t.Cleanup(srv.Close)
	return &Client{URL: srv.URL, HTTP: srv.Client()}, &pages
}

func TestUserFillsByTimePagesForwardAndDropsTheBoundaryFill(t *testing.T) {
	client, pages := upstream(t, func(n int, since int64) []Fill {
		if n == 1 {
			return page(since, pageSize)
		}
		// The cursor is the last fill's own timestamp, so that fill comes
		// back at the head of the next page.
		return page(since-1, 6)
	})
	fills, cut, err := client.UserFillsByTime(context.Background(), "0xabc", 1000)
	if cut != Whole {
		t.Fatal("a history that ended was reported as cut short")
	}
	if err != nil {
		t.Fatal(err)
	}
	if len(fills) != pageSize+5 || pages.Load() != 2 {
		t.Fatalf("got %d fills over %d pages, want %d over 2", len(fills), pages.Load(), pageSize+5)
	}
}

// Every page here is full, so nothing but the page cap or the context ends
// the read. The client's own timeout is per request and never fires.
func TestUserFillsByTimeIsBoundedByItsContext(t *testing.T) {
	const pageDelay = 20 * time.Millisecond
	cases := []struct {
		name string
		// ctx builds the caller's context; cancel is also handed to the
		// upstream so a case can end the read at a chosen page.
		ctx        func() (context.Context, context.CancelFunc)
		cancelAt   int // page on which the upstream cancels the caller; 0 never
		wantErr    error
		wantAtMost int64 // pages the upstream may have been asked for
	}{
		{
			name: "cancelled before the first page",
			ctx: func() (context.Context, context.CancelFunc) {
				ctx, cancel := context.WithCancel(context.Background())
				cancel()
				return ctx, cancel
			},
			wantErr:    context.Canceled,
			wantAtMost: 0,
		},
		{
			name:       "cancelled between pages",
			ctx:        func() (context.Context, context.CancelFunc) { return context.WithCancel(context.Background()) },
			cancelAt:   3,
			wantErr:    context.Canceled,
			wantAtMost: 3,
		},
		{
			name: "deadline spans every page, not each one",
			ctx: func() (context.Context, context.CancelFunc) {
				return context.WithTimeout(context.Background(), 3*pageDelay)
			},
			wantErr: context.DeadlineExceeded,
			// Anything short of the ten-page cap means the context ended it.
			wantAtMost: 9,
		},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			ctx, cancel := tc.ctx()
			defer cancel()
			client, pages := upstream(t, func(n int, since int64) []Fill {
				if n == tc.cancelAt {
					cancel()
				}
				time.Sleep(pageDelay)
				return page(since, pageSize)
			})
			fills, _, err := client.UserFillsByTime(ctx, "0xabc", 1000)
			if !errors.Is(err, tc.wantErr) {
				t.Fatalf("got %d fills and error %v, want %v", len(fills), err, tc.wantErr)
			}
			if got := pages.Load(); got > tc.wantAtMost {
				t.Fatalf("the upstream was asked for %d pages, want at most %d", got, tc.wantAtMost)
			}
		})
	}
}

// A history longer than one read fetches is returned as far as it was read,
// oldest first, and marked as cut short: the newest fills are the ones left
// out, so the caller must not present it as the whole window.
func TestUserFillsByTimeSaysWhenAHistoryWasCutShort(t *testing.T) {
	client, pages := upstream(t, func(_ int, since int64) []Fill { return page(since, pageSize) })
	fills, cut, err := client.UserFillsByTime(context.Background(), "0xabc", 1000)
	if err != nil {
		t.Fatal(err)
	}
	if cut != CutAtPageCap {
		t.Fatal("an endless history was reported as complete")
	}
	if got := pages.Load(); got != maxFillPages {
		t.Fatalf("read %d pages, want %d", got, maxFillPages)
	}
	if len(fills) == 0 || fills[0].Time != 1001 {
		t.Fatalf("the read should start at the oldest fill: %d fills, first at %d", len(fills), fills[0].Time)
	}

	// One page short of the cap, and ending there, is complete.
	client, _ = upstream(t, func(n int, since int64) []Fill {
		if n < maxFillPages {
			return page(since, pageSize)
		}
		return page(since, 3)
	})
	if _, cut, err := client.UserFillsByTime(context.Background(), "0xabc", 1000); err != nil || cut != Whole {
		t.Fatalf("a history that ends on the last page: cut=%v err=%v", cut, err)
	}
}
