package httpapi

import (
	"fmt"
	"math"
	"net/http"
	"strings"
	"testing"

	"astradia/server-go/internal/store/storetest"
)

// A member's PnL reaches a friend only after the member publishes it, reaches
// nobody else, and is gone from the friend's page once the member stops.
func TestSharedPnlIsSeenOnlyByFriendsAndOnlyWhileShared(t *testing.T) {
	api := newTestAPI(t)
	storetest.AddUsers(t, api.fixtures, "trader", "pal", "stranger")
	storetest.Befriend(t, api.fixtures, "trader", "pal", "accepted")

	friendSees := func() string {
		t.Helper()
		code, reply := api.call("pal", http.MethodGet, "/friends/trader/dashboard", nil)
		if code != http.StatusOK {
			t.Fatalf("dashboard: %d %v", code, reply["_raw"])
		}
		return fmt.Sprint(reply["pnl"])
	}

	if got := friendSees(); got != "<nil>" {
		t.Fatalf("a PnL nobody published was shown: %s", got)
	}

	if code, reply := api.call("trader", http.MethodPut, "/pnl", map[string]any{"open": 12.5, "realized": -3.25, "trades": 4}); code != http.StatusOK {
		t.Fatalf("publish: %d %v", code, reply["_raw"])
	}
	got := friendSees()
	if !strings.Contains(got, "open:12.5") || !strings.Contains(got, "realized:-3.25") || !strings.Contains(got, "trades:4") || !strings.Contains(got, "updatedAt:") {
		t.Fatalf("the friend saw %s", got)
	}

	// Someone who is not a friend is refused the page, PnL and all.
	if code, reply := api.call("stranger", http.MethodGet, "/friends/trader/dashboard", nil); code != http.StatusForbidden || strings.Contains(fmt.Sprint(reply["_raw"]), "12.5") {
		t.Fatalf("a stranger read the page: %d %v", code, reply["_raw"])
	}

	// The owner reads back what they published.
	if code, reply := api.call("trader", http.MethodGet, "/pnl", nil); code != http.StatusOK || !strings.Contains(fmt.Sprint(reply["pnl"]), "open:12.5") {
		t.Fatalf("own read: %d %v", code, reply["_raw"])
	}

	if code, reply := api.call("trader", http.MethodDelete, "/pnl", nil); code != http.StatusOK {
		t.Fatalf("stop sharing: %d %v", code, reply["_raw"])
	}
	if got := friendSees(); got != "<nil>" {
		t.Fatalf("the PnL stayed after sharing stopped: %s", got)
	}
}

func TestValidPnl(t *testing.T) {
	for _, d := range []pnlDoc{
		{},
		{Open: 12.5, Realized: -3.25, Trades: 4},
		{Open: -maxPnl, Realized: maxPnl, Trades: 1_000_000},
	} {
		if !validPnl(&d) {
			t.Errorf("%+v refused", d)
		}
	}
	for _, d := range []pnlDoc{
		{Open: math.NaN()},
		{Realized: math.Inf(1)},
		{Open: maxPnl * 2},
		{Trades: -1},
		{Trades: 1_000_001},
	} {
		if validPnl(&d) {
			t.Errorf("%+v accepted", d)
		}
	}
}
