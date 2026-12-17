// Package track turns a Hyperliquid fill history into a realized track
// record split by who opened the position: the bot, or the user by hand.
//
// # WHY IT IS DONE THIS WAY
//
// Realized PnL arrives on CLOSING fills, but the fill that says whose position
// it is, is the OPENING one. So ownership is resolved when a position OPENS and
// carried across every later fill on that coin, which reconstructs attribution
// from exchange data alone: it works on history already recorded, with no
// schema change and nothing to backfill. An exit never changes the owner — a
// worker exit of a hand-opened position stays manual, and the reverse.
//
// WHO OPENED IT is read from the order that opened the position. How it is
// read is WITHHELD FROM THE PUBLIC SOURCE (see origin.go): in this source no
// order is recognized, and every position is reported as unattributed.
//
// Three details that are easy to get wrong, and are handled explicitly:
//
//   - A FLIP is one fill that crosses through zero ("Long > Short"). It closes
//     the incumbent's position and opens a new one in the same event, so its
//     realized PnL belongs to the incumbent while the residual position does
//     not. Treating it as an ordinary fill hands the new position to the wrong
//     owner AND inverts the sign of the result.
//   - Ownership is never deleted on a flat book. Hyperliquid can report the
//     fills of one sweeping order in any order within a millisecond (`tid` is
//     not monotonic), so dropping the owner the moment a single fill computes
//     flat orphans its siblings. Anything landing on a genuinely flat book
//     reports startPosition == 0 and re-resolves ownership on its own.
//   - Fills that share a millisecond are put in order by the positions they
//     report, not by a fixed rule: each fill starts where the one before it
//     ended. See chronological.
//   - SPOT fills are skipped. They report "Buy"/"Sell" rather than a
//     Long/Short direction and carry no position to own.
//
// Positions already open when the window begins have no opening fill to read,
// so their PnL is reported as `unattributed` rather than guessed at.
package track

import (
	"math"
	"sort"
	"strings"

	"astradia/server-go/internal/hlinfo"
)

type Owner string

const (
	OwnerBot          Owner = "bot"
	OwnerManual       Owner = "manual"
	OwnerUnattributed Owner = "unattributed"
)

// Bucket is one owner's realized performance over the window.
type Bucket struct {
	Owner    Owner   `json:"owner"`
	NetPnl   float64 `json:"netPnl"`   // realized PnL after fees
	GrossPnl float64 `json:"grossPnl"` // realized PnL before fees
	Fees     float64 `json:"fees"`     // fees on every fill this owner caused
	Trades   int     `json:"trades"`   // POSITIONS closed, not fills
	Wins     int     `json:"wins"`
	Losses   int     `json:"losses"`
	WinRate  float64 `json:"winRate"` // percent of decided trades that won
	BestPnl  float64 `json:"bestPnl"`
	WorstPnl float64 `json:"worstPnl"`
	Volume   float64 `json:"volume"` // notional traded
}

// Trade is one completed position: opened, worked, closed.
type Trade struct {
	Coin     string  `json:"coin"`
	Owner    Owner   `json:"owner"`
	Pnl      float64 `json:"pnl"` // net of the fees paid on this position
	Gross    float64 `json:"gross"`
	Fees     float64 `json:"fees"`
	OpenedAt int64   `json:"openedAt"`
	ClosedAt int64   `json:"closedAt"`
}

// CoinRow is per-coin NET PnL by owner. Fees from every fill are included, so
// these rows sum to the headline.
type CoinRow struct {
	Coin   string  `json:"coin"`
	Bot    float64 `json:"bot"`
	Manual float64 `json:"manual"`
	Other  float64 `json:"unattributed"`
	Net    float64 `json:"net"`
}

type Report struct {
	Bot          Bucket    `json:"bot"`
	Manual       Bucket    `json:"manual"`
	Unattributed Bucket    `json:"unattributed"`
	Net          float64   `json:"net"`
	Fills        int       `json:"fills"`
	ByCoin       []CoinRow `json:"byCoin"`
	Recent       []Trade   `json:"recent"`
	// OpenOwners maps a coin to the owner of its currently-open position, so
	// live tiles can use the same labels.
	OpenOwners map[string]Owner `json:"openOwners"`
	// Truncated is set when the fill history was read only in part: longer
	// than one read fetches, or cut short to spare the exchange's rate
	// limit. The newest fills are then missing, and the numbers above are
	// not the whole window.
	Truncated bool `json:"truncated,omitempty"`
}

// nearZero absorbs the dust Hyperliquid leaves after a full close.
func nearZero(v float64) bool { return math.Abs(v) < 1e-9 }

// isPerp keeps perpetual fills and drops spot. Perp directions always name a
// side ("Open Long", "Close Short", "Long > Short"); spot reports "Buy"/"Sell".
func isPerp(dir string) bool {
	return strings.Contains(dir, "Long") || strings.Contains(dir, "Short")
}

// position is the running state of one coin's open position.
type position struct {
	owner    Owner
	size     float64 // signed
	gross    float64 // realized so far on this position
	fees     float64
	openedAt int64
	realized bool // saw at least one PnL-bearing fill
}

type coinTally struct{ bot, manual, other float64 }

// endPosition is the signed position a fill leaves behind.
func endPosition(f hlinfo.Fill) float64 {
	sz := f.Float("sz")
	if f.Side == "A" {
		sz = -sz
	}
	return f.Float("startPosition") + sz
}

// positionKey names a position size so that the end of one fill can be matched
// with the start of the next. Sizes arrive as decimal strings of at most eight
// places; rounding there removes floating-point noise and nothing else.
func positionKey(v float64) int64 { return int64(math.Round(v * 1e8)) }

// chronological returns the perpetual fills in the order they happened.
//
// Time decides first. Hyperliquid stamps every fill of one block with the same
// millisecond and does not order `tid` inside it, so the fills of ONE coin that
// share a timestamp are ordered by the positions they report instead: each
// fill starts where the previous one ended. For an order that opens or adds
// that is |startPosition| rising (0, 1, 2), for one that closes it is falling
// (2, 1), and a flip passes through zero in between. A fixed rule cannot be
// right for all three: "largest start first" suits a closing sweep and runs an
// opening one backwards, which booked its fees and volume before the fill that
// names the owner.
//
// Fills of different coins never affect each other and keep the order they
// were given in.
func chronological(fills []hlinfo.Fill) []hlinfo.Fill {
	sorted := make([]hlinfo.Fill, 0, len(fills))
	for _, f := range fills {
		if isPerp(f.Dir) {
			sorted = append(sorted, f)
		}
	}
	sort.SliceStable(sorted, func(i, j int) bool { return sorted[i].Time < sorted[j].Time })

	// The position each coin was left at by the fills ordered so far.
	last := map[string]float64{}
	for i := 0; i < len(sorted); {
		j := i + 1
		for j < len(sorted) && sorted[j].Time == sorted[i].Time {
			j++
		}
		if j-i > 1 {
			// Where each coin's fills sit within this timestamp.
			slots := map[string][]int{}
			for k := i; k < j; k++ {
				slots[sorted[k].Coin] = append(slots[sorted[k].Coin], k)
			}
			for coin, at := range slots {
				if len(at) < 2 {
					continue
				}
				group := make([]hlinfo.Fill, len(at))
				for n, k := range at {
					group[n] = sorted[k]
				}
				before, known := last[coin]
				for n, f := range sequence(group, before, known) {
					sorted[at[n]] = f
				}
			}
		}
		for k := i; k < j; k++ {
			last[sorted[k].Coin] = endPosition(sorted[k])
		}
		i = j
	}
	return sorted
}

// sequence orders the fills of one coin that share a timestamp so that each
// starts at the position the previous one left. before is the position the
// coin was at just before them, when the window has shown it (known).
//
// Read as a graph, positions are points and each fill is a step from its start
// to its end; the order wanted is the one walk that takes every step once.
// The walk begins at the known position if a fill starts there, otherwise at
// the one position more fills leave than arrive at. Fills that only form a
// loop (opened and closed in the same instant, nothing known before) begin
// from the flat book: this window gives no reason to assume a position was
// already held.
//
// Fills that do not form one walk at all (a gap in the history) are still all
// returned: whatever is left is walked again from its own beginning.
func sequence(group []hlinfo.Fill, before float64, known bool) []hlinfo.Fill {
	ends := make([]int64, len(group))
	leaving := map[int64][]int{} // position -> fills starting there, not yet taken
	for i, f := range group {
		start := positionKey(f.Float("startPosition"))
		ends[i] = positionKey(endPosition(f))
		leaving[start] = append(leaving[start], i)
	}
	ordered := make([]hlinfo.Fill, 0, len(group))
	at := positionKey(before)
	for len(ordered) < len(group) {
		if !known || len(leaving[at]) == 0 {
			at = walkStart(leaving, ends)
		}
		for _, i := range walk(at, leaving, ends) {
			ordered = append(ordered, group[i])
			at = ends[i]
		}
		known = true
	}
	return ordered
}

// walkStart picks the position to begin from among the fills not yet taken.
func walkStart(leaving map[int64][]int, ends []int64) int64 {
	surplus := map[int64]int{} // fills leaving a position minus fills arriving
	for start, fills := range leaving {
		surplus[start] += len(fills)
		for _, i := range fills {
			surplus[ends[i]]--
		}
	}
	// A position more fills leave than arrive at is where a walk has to
	// begin. Normally there is exactly one. With a gap in the history there
	// can be several, and then an existing position is acted on before a flat
	// book is opened from, larger first, as this code always did.
	if at, ok := largest(leaving, func(start int64) bool { return surplus[start] > 0 }); ok {
		return at
	}
	// Every position is arrived at as often as it is left: a loop.
	if len(leaving[0]) > 0 {
		return 0
	}
	at, _ := largest(leaving, func(int64) bool { return true })
	return at
}

// largest returns the position furthest from flat that still has a fill to
// take and passes ok. The choice does not depend on map order.
func largest(leaving map[int64][]int, ok func(int64) bool) (best int64, found bool) {
	for start, fills := range leaving {
		if len(fills) == 0 || !ok(start) {
			continue
		}
		if !found || abs64(start) > abs64(best) || (abs64(start) == abs64(best) && start > best) {
			best, found = start, true
		}
	}
	return best, found
}

// walk takes every fill reachable from a position exactly once and returns
// them in order (Hierholzer's algorithm): a fill is placed when the walk can
// go no further from its end, so a side loop is finished before the path that
// leaves it for good.
func walk(from int64, leaving map[int64][]int, ends []int64) []int {
	type step struct {
		at  int64
		via int // the fill that led here; -1 at the start
	}
	stack := []step{{from, -1}}
	var taken []int
	for len(stack) > 0 {
		top := stack[len(stack)-1]
		if next := leaving[top.at]; len(next) > 0 {
			leaving[top.at] = next[1:]
			stack = append(stack, step{ends[next[0]], next[0]})
			continue
		}
		stack = stack[:len(stack)-1]
		if top.via >= 0 {
			taken = append(taken, top.via)
		}
	}
	for i, j := 0, len(taken)-1; i < j; i, j = i+1, j-1 {
		taken[i], taken[j] = taken[j], taken[i]
	}
	return taken
}

func abs64(v int64) int64 {
	if v < 0 {
		return -v
	}
	return v
}

// Build attributes fills and aggregates them. origins reads who placed an
// order (see origin.go).
func Build(fills []hlinfo.Fill, recentLimit int, origins *Origins) *Report {
	sorted := chronological(fills)

	rep := &Report{
		Bot:          Bucket{Owner: OwnerBot},
		Manual:       Bucket{Owner: OwnerManual},
		Unattributed: Bucket{Owner: OwnerUnattributed},
		Fills:        len(sorted),
		OpenOwners:   map[string]Owner{},
	}
	open := map[string]*position{}
	tally := map[string]*coinTally{}
	var trades []Trade

	// close finishes a position and records it as one trade.
	closeOut := func(coin string, p *position, at int64) {
		if p == nil || !p.realized {
			return
		}
		b := rep.bucket(p.owner)
		net := p.gross - p.fees
		b.Trades++
		if p.gross > 0 {
			b.Wins++
		} else if p.gross < 0 {
			b.Losses++
		}
		if net > b.BestPnl {
			b.BestPnl = net
		}
		if net < b.WorstPnl {
			b.WorstPnl = net
		}
		trades = append(trades, Trade{
			Coin: coin, Owner: p.owner, Pnl: round2(net), Gross: round2(p.gross),
			Fees: round2(p.fees), OpenedAt: p.openedAt, ClosedAt: at,
		})
	}

	for _, f := range sorted {
		coin := f.Coin
		start := f.Float("startPosition")
		pnl := f.Float("closedPnl")
		fee := f.Float("fee")
		sz := f.Float("sz")
		px := f.Float("px")

		delta := sz
		if f.Side == "A" {
			delta = -sz
		}
		end := start + delta

		p := open[coin]
		switch {
		case nearZero(start):
			// Opens on a flat book: the order behind this fill decides.
			closeOut(coin, p, f.Time) // defensive; normally already closed
			p = &position{owner: fillOwner(f, origins), openedAt: f.Time}
			open[coin] = p
		case p == nil:
			// Opened before the window — do not guess.
			p = &position{owner: OwnerUnattributed, openedAt: f.Time}
			open[coin] = p
		}

		// Everything this fill realizes belongs to the position it acted on,
		// including the closing half of a flip.
		b := rep.bucket(p.owner)
		b.GrossPnl += pnl
		b.Fees += fee
		b.Volume += sz * px
		p.gross += pnl
		p.fees += fee
		p.size = end
		if !nearZero(pnl) {
			p.realized = true
		}

		t, ok := tally[coin]
		if !ok {
			t = &coinTally{}
			tally[coin] = t
		}
		switch p.owner {
		case OwnerBot:
			t.bot += pnl - fee
		case OwnerManual:
			t.manual += pnl - fee
		default:
			t.other += pnl - fee
		}

		flipped := !nearZero(start) && !nearZero(end) && (start > 0) != (end > 0)
		switch {
		case flipped:
			// One fill, two positions: settle the old, hand the residual to
			// whoever placed THIS order.
			closeOut(coin, p, f.Time)
			open[coin] = &position{owner: fillOwner(f, origins), size: end, openedAt: f.Time}
		case nearZero(end):
			closeOut(coin, p, f.Time)
			// Ownership is intentionally NOT deleted here: a sibling fill of
			// the same sweep may still arrive. The next genuine open reports
			// startPosition == 0 and replaces it.
			p.gross, p.fees, p.realized = 0, 0, false
			p.size = 0
		}
	}

	for _, b := range []*Bucket{&rep.Bot, &rep.Manual, &rep.Unattributed} {
		if decided := b.Wins + b.Losses; decided > 0 {
			b.WinRate = math.Round(float64(b.Wins)/float64(decided)*1000) / 10
		}
		b.NetPnl = round2(b.GrossPnl - b.Fees)
		b.GrossPnl = round2(b.GrossPnl)
		b.Fees = round2(b.Fees)
		b.BestPnl = round2(b.BestPnl)
		b.WorstPnl = round2(b.WorstPnl)
		b.Volume = round2(b.Volume)
	}
	rep.Net = round2(rep.Bot.NetPnl + rep.Manual.NetPnl + rep.Unattributed.NetPnl)

	for coin, p := range open {
		if !nearZero(p.size) {
			rep.OpenOwners[coin] = p.owner
		}
	}
	for coin, t := range tally {
		row := CoinRow{
			Coin: coin, Bot: round2(t.bot), Manual: round2(t.manual),
			Other: round2(t.other), Net: round2(t.bot + t.manual + t.other),
		}
		rep.ByCoin = append(rep.ByCoin, row)
	}
	// Largest result first; equal ones by coin name. The rows come from a
	// map, so without the second key their order changed from one build to
	// the next.
	sort.Slice(rep.ByCoin, func(i, j int) bool {
		a, b := rep.ByCoin[i], rep.ByCoin[j]
		if x, y := math.Abs(a.Net), math.Abs(b.Net); x != y {
			return x > y
		}
		return a.Coin < b.Coin
	})

	sort.Slice(trades, func(i, j int) bool { return trades[i].ClosedAt > trades[j].ClosedAt })
	if recentLimit > 0 && len(trades) > recentLimit {
		trades = trades[:recentLimit]
	}
	rep.Recent = trades
	if rep.Recent == nil {
		rep.Recent = []Trade{}
	}
	if rep.ByCoin == nil {
		rep.ByCoin = []CoinRow{}
	}
	return rep
}

func (r *Report) bucket(o Owner) *Bucket {
	switch o {
	case OwnerBot:
		return &r.Bot
	case OwnerManual:
		return &r.Manual
	default:
		return &r.Unattributed
	}
}

func round2(v float64) float64 { return math.Round(v*100) / 100 }
