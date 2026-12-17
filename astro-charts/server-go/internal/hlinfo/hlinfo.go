// Package hlinfo is a read-only Hyperliquid /info client.
//
// Everything here is public account data keyed by address: no signing, no
// secrets, no exchange writes. Orders are signed in the Rust worker.
package hlinfo

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"strconv"
	"time"
)

const mainnetInfoURL = "https://api.hyperliquid.xyz/info"

// Client is safe for concurrent use.
type Client struct {
	URL  string
	HTTP *http.Client
	// Budget paces the reads against the exchange's per-IP limit; nil reads
	// unpaced. Every read of one process shares one.
	Budget *Budget
}

func New() *Client {
	return &Client{
		URL:    mainnetInfoURL,
		HTTP:   &http.Client{Timeout: 12 * time.Second},
		Budget: NewBudget(budgetBurst, budgetPerMinute),
	}
}

// ErrRateLimited is the upstream answering 429: this IP has used its minute.
var ErrRateLimited = errors.New("hlinfo: upstream rate limit (429)")

// ErrBudgetSpent is a read that could not start before its context ends,
// because this process's share of the rate limit is spent.
var ErrBudgetSpent = errors.New("hlinfo: read budget spent")

// maxResponseBytes caps one response.
const maxResponseBytes = 8 << 20

var (
	errResponseTooLarge = fmt.Errorf("hlinfo: response over %d bytes", maxResponseBytes)
	// errDecode: a 200 whose body is not the JSON asked for. The decoder's
	// own message is dropped: it quotes the body ("invalid character '<'").
	errDecode       = errors.New("hlinfo: reply is not the expected JSON")
	errEmptyAddress = errors.New("hlinfo: empty address")
)

// StatusError is a reply other than 200 or 429, by its status alone.
type StatusError struct{ Code int }

func (e *StatusError) Error() string { return fmt.Sprintf("hlinfo: upstream answered %d", e.Code) }

// Kind names what made a read fail as a fixed word, fit for a log line:
// rate_limited, budget, status_<code>, timeout, canceled, decode, too_large,
// no_address or transport. Neither the upstream's text nor any decoder's
// message is ever part of it.
func Kind(err error) string {
	var status *StatusError
	var netErr net.Error
	switch {
	case err == nil:
		return "ok"
	case errors.Is(err, ErrRateLimited):
		return "rate_limited"
	case errors.Is(err, ErrBudgetSpent):
		return "budget"
	case errors.As(err, &status):
		return "status_" + strconv.Itoa(status.Code)
	case errors.Is(err, errDecode):
		return "decode"
	case errors.Is(err, errResponseTooLarge):
		return "too_large"
	case errors.Is(err, errEmptyAddress):
		return "no_address"
	case errors.Is(err, context.Canceled):
		return "canceled"
	case errors.Is(err, context.DeadlineExceeded), errors.As(err, &netErr) && netErr.Timeout():
		return "timeout"
	}
	return "transport"
}

// Fill is one execution as Hyperliquid reports it.
//
// The two fields that carry the whole attribution story:
//   - StartPosition: signed position size BEFORE this fill. "0" means this
//     fill opened a position, which is the only moment we can attribute an
//     owner (see internal/track).
//   - Cloid: the client order id of the order behind the fill, when it had
//     one.
type Fill struct {
	Coin          string `json:"coin"`
	Px            string `json:"px"`
	Sz            string `json:"sz"`
	Side          string `json:"side"` // "B" (buy) | "A" (sell/ask)
	Time          int64  `json:"time"` // unix millis
	StartPosition string `json:"startPosition"`
	Dir           string `json:"dir"` // "Open Long", "Close Short", ...
	ClosedPnl     string `json:"closedPnl"`
	Hash          string `json:"hash"`
	Oid           int64  `json:"oid"`
	Fee           string `json:"fee"`
	Tid           int64  `json:"tid"`
	Cloid         string `json:"cloid,omitempty"`
}

func (f Fill) Float(field string) float64 {
	var s string
	switch field {
	case "px":
		s = f.Px
	case "sz":
		s = f.Sz
	case "startPosition":
		s = f.StartPosition
	case "closedPnl":
		s = f.ClosedPnl
	case "fee":
		s = f.Fee
	}
	v, err := strconv.ParseFloat(s, 64)
	if err != nil {
		return 0
	}
	return v
}

type fillsRequest struct {
	Type      string `json:"type"`
	User      string `json:"user"`
	StartTime int64  `json:"startTime"`
	EndTime   int64  `json:"endTime,omitempty"`
}

// maxFillPages bounds one read of a fill history: 2000 fills a page.
const maxFillPages = 10

// Cut says whether, and why, a read stopped before the end of its window.
// Paging runs oldest first, so a read that stopped early is missing the
// NEWEST fills.
type Cut int

const (
	// Whole: every fill of the window was read.
	Whole Cut = iota
	// CutAtPageCap: maxFillPages pages were read. Reading again leaves out
	// the same fills.
	CutAtPageCap
	// CutByBudget: the read budget ran out first. A later read, with the
	// budget refilled, can get further.
	CutByBudget
)

// UserFillsByTime returns fills for an address since a unix-millis instant,
// oldest first. Hyperliquid caps a single response at 2000 fills; we page
// forward on the last fill's timestamp until the window is covered.
//
// ctx bounds the WHOLE read. The client's own timeout only covers one page, so
// without it a slow upstream could hold a caller for every page in turn.
//
// The read stops after maxFillPages pages (CutAtPageCap), and a caller must
// not present what it got as the whole window.
//
// With a Budget, each page waits for its weight. A page that could not be
// paid for before ctx ends is not asked for: the read stops there
// (CutByBudget), or fails with ErrBudgetSpent when it has not read a page
// yet. A 429 spends the whole budget, so every read of the process pauses.
func (c *Client) UserFillsByTime(ctx context.Context, address string, sinceMs int64) (fills []Fill, cut Cut, err error) {
	if address == "" {
		return nil, Whole, errEmptyAddress
	}
	var all []Fill
	cursor := sinceMs
	seen := map[int64]bool{} // dedupe by tid across page boundaries

	for page := 0; ; page++ {
		if page == maxFillPages {
			return all, CutAtPageCap, nil
		}
		if c.Budget != nil {
			wait, ok := c.Budget.reserve(pageWeight, c.Budget.patience(ctx))
			if !ok {
				if page == 0 {
					return nil, Whole, ErrBudgetSpent
				}
				return all, CutByBudget, nil
			}
			if err := c.Budget.sleep(ctx, wait); err != nil {
				return nil, Whole, err
			}
		}
		var batch []Fill
		err := c.post(ctx, fillsRequest{Type: "userFillsByTime", User: address, StartTime: cursor}, &batch)
		if c.Budget != nil {
			if errors.Is(err, ErrRateLimited) {
				c.Budget.spend()
			} else if err == nil {
				c.Budget.charge(fillsWeight(len(batch)))
			}
		}
		if err != nil {
			return nil, Whole, err
		}
		added := 0
		var last int64
		for _, f := range batch {
			if seen[f.Tid] {
				continue
			}
			seen[f.Tid] = true
			all = append(all, f)
			added++
			if f.Time > last {
				last = f.Time
			}
		}
		// A short page means we reached the end; no progress means stop.
		if len(batch) < 2000 || added == 0 || last <= cursor {
			break
		}
		cursor = last
	}
	return all, Whole, nil
}

func (c *Client) post(ctx context.Context, payload any, out any) error {
	body, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.URL, bytes.NewReader(body))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	resp, err := c.HTTP.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	// The status alone says what went wrong. The body of an error reply is
	// the upstream's own text, and is neither kept nor logged.
	switch {
	case resp.StatusCode == http.StatusTooManyRequests:
		return ErrRateLimited
	case resp.StatusCode != http.StatusOK:
		return &StatusError{Code: resp.StatusCode}
	}
	raw, err := readBody(resp)
	if err != nil {
		return err
	}
	if err := json.Unmarshal(raw, out); err != nil {
		return errDecode
	}
	return nil
}

// readBody reads a response of at most maxResponseBytes. A length the
// response announces is read into one buffer of that size: a full page of
// fills is about 740 KB, and growing a buffer from 512 bytes to that size
// allocated it more than twice over.
func readBody(resp *http.Response) ([]byte, error) {
	if resp.ContentLength > maxResponseBytes {
		return nil, errResponseTooLarge
	}
	if resp.ContentLength >= 0 {
		raw := make([]byte, resp.ContentLength)
		if _, err := io.ReadFull(resp.Body, raw); err != nil {
			return nil, err
		}
		return raw, nil
	}
	// No length given (chunked, or decompressed on the way in).
	raw, err := io.ReadAll(io.LimitReader(resp.Body, maxResponseBytes+1))
	if err != nil {
		return nil, err
	}
	if len(raw) > maxResponseBytes {
		return nil, errResponseTooLarge
	}
	return raw, nil
}
