package push

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"sync"
	"testing"
	"time"

	"astradia/server-go/internal/store"
)

// book is a stand-in for the store: who has which installs, and what the
// notifier did to them.
type book struct {
	mu      sync.Mutex
	devices map[string][]store.PushDevice
	names   map[string]string
	did     []string
	fail    error
}

func (b *book) PushTargets(_ context.Context, to, from string) ([]store.PushDevice, string, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.fail != nil {
		return nil, "", b.fail
	}
	if len(b.devices[to]) == 0 {
		return nil, "", nil
	}
	return b.devices[to], b.names[from], nil
}

func (b *book) ForgetPushDevice(_ context.Context, userID string, token []byte) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.did = append(b.did, fmt.Sprintf("forget %s %x", userID, token[:1]))
	return nil
}

func (b *book) MovePushDevice(_ context.Context, token []byte, sandbox bool) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.did = append(b.did, fmt.Sprintf("move %x sandbox=%v", token[:1], sandbox))
	return nil
}

// post is a stand-in for Apple: it answers per address and service, and
// keeps what it was handed.
type post struct {
	mu      sync.Mutex
	answers map[string]Outcome
	sent    []string
}

func (p *post) Send(_ context.Context, sandbox bool, token []byte, n Notification) (Outcome, string) {
	p.mu.Lock()
	defer p.mu.Unlock()
	key := fmt.Sprintf("%x sandbox=%v", token[:1], sandbox)
	p.sent = append(p.sent, key+": "+n.Body)
	return p.answers[key], "why"
}

func device(first byte, sandbox bool) store.PushDevice {
	token := make([]byte, 32)
	token[0] = first
	return store.PushDevice{Token: token, Sandbox: sandbox}
}

func TestAMemberIsToldOnEveryInstallInTheirFriendsName(t *testing.T) {
	b := &book{
		devices: map[string][]store.PushDevice{"to": {device(1, false), device(2, true)}},
		names:   map[string]string{"from": "luna.moon"},
	}
	p := &post{answers: map[string]Outcome{}}
	n := NewNotifier(b, p)
	for kind, sentence := range map[string]string{
		FriendRequest:  "luna.moon sent you a friend request.",
		FriendAccepted: "luna.moon accepted your friend request.",
		WallComment:    "luna.moon wrote on your wall.",
	} {
		p.sent = nil
		n.deliver(context.Background(), event{kind, "from", "to"})
		want := "01 sandbox=false: " + sentence + ", 02 sandbox=true: " + sentence
		if got := strings.Join(p.sent, ", "); got != want {
			t.Errorf("%s:\n got %s\nwant %s", kind, got, want)
		}
	}
	// Something this service has no sentence for is not sent as an empty one.
	p.sent = nil
	n.deliver(context.Background(), event{"something_else", "from", "to"})
	// A member with no install is not looked up further, and nothing is sent.
	n.deliver(context.Background(), event{WallComment, "from", "nobody"})
	// The store failing sends nothing.
	b.fail = errors.New("down")
	n.deliver(context.Background(), event{WallComment, "other", "to"})
	if len(p.sent) != 0 || len(b.did) != 0 {
		t.Fatalf("sent %v, did %v", p.sent, b.did)
	}
}

func TestAnAddressIsTriedAtApplesOtherServiceAndTheRecordPutRight(t *testing.T) {
	b := &book{
		devices: map[string][]store.PushDevice{"to": {device(1, false), device(2, false), device(3, true), device(4, false), device(5, false)}},
		names:   map[string]string{"from": "luna"},
	}
	p := &post{answers: map[string]Outcome{
		// 01: recorded as released, known to the development service.
		"01 sandbox=false": Unknown, "01 sandbox=true": Delivered,
		// 02: known to neither.
		"02 sandbox=false": Unknown, "02 sandbox=true": Unknown,
		// 03: no longer in use.
		"03 sandbox=true": Gone,
		// 04: unknown where recorded, and the other service is not answering:
		// nothing is concluded.
		"04 sandbox=false": Unknown, "04 sandbox=true": Failed,
		// 05: Apple is not taking it right now.
		"05 sandbox=false": Failed,
	}}
	n := NewNotifier(b, p)
	n.deliver(context.Background(), event{WallComment, "from", "to"})

	wantSent := []string{"01 sandbox=false", "01 sandbox=true", "02 sandbox=false", "02 sandbox=true", "03 sandbox=true", "04 sandbox=false", "04 sandbox=true", "05 sandbox=false"}
	for i, sent := range p.sent {
		if i >= len(wantSent) || !strings.HasPrefix(sent, wantSent[i]+": ") {
			t.Fatalf("sent %v\nwant %v", p.sent, wantSent)
		}
	}
	if len(p.sent) != len(wantSent) {
		t.Fatalf("sent %v\nwant %v", p.sent, wantSent)
	}
	if got, want := strings.Join(b.did, ", "), "move 01 sandbox=true, forget to 02, forget to 03"; got != want {
		t.Fatalf("did %s\nwant %s", got, want)
	}
}

func TestAPhoneIsNotToldTheSameThingOverAndOver(t *testing.T) {
	b := &book{
		devices: map[string][]store.PushDevice{"to": {device(1, false)}, "other": {device(2, false)}},
		names:   map[string]string{"from": "luna", "second": "sol"},
	}
	p := &post{answers: map[string]Outcome{}}
	n := NewNotifier(b, p)
	at := time.Unix(1_800_000_000, 0)
	n.now = func() time.Time { return at }
	count := func() int { return len(p.sent) }
	tell := func(kind, from, to string) { n.deliver(context.Background(), event{kind, from, to}) }

	// A request withdrawn and sent again is one notification a day.
	tell(FriendRequest, "from", "to")
	tell(FriendRequest, "from", "to")
	at = at.Add(23 * time.Hour)
	tell(FriendRequest, "from", "to")
	if count() != 1 {
		t.Fatalf("%d notifications for one member asking again and again, want 1", count())
	}
	// Someone else asking, or the same member asking someone else, is news.
	tell(FriendRequest, "second", "to")
	tell(FriendRequest, "from", "other")
	// So is something else the same member did.
	tell(FriendAccepted, "from", "to")
	if count() != 4 {
		t.Fatalf("%d notifications, want 4", count())
	}
	at = at.Add(2 * time.Hour)
	tell(FriendRequest, "from", "to")
	if count() != 5 {
		t.Fatal("the same member asking a day later was not told")
	}

	// Comments written in one go are one notification; the next minute's is told.
	tell(WallComment, "from", "to")
	tell(WallComment, "from", "to")
	at = at.Add(59 * time.Second)
	tell(WallComment, "from", "to")
	if count() != 6 {
		t.Fatalf("%d notifications after three comments in a minute, want one more than 5", count())
	}
	at = at.Add(2 * time.Second)
	tell(WallComment, "from", "to")
	if count() != 7 {
		t.Fatal("a comment a minute later was not told")
	}
}

func TestOneMemberGetsOnlySoManyNotificationsAnHour(t *testing.T) {
	b := &book{devices: map[string][]store.PushDevice{"to": {device(1, false)}, "other": {device(2, false)}}, names: map[string]string{}}
	p := &post{answers: map[string]Outcome{}}
	n := NewNotifier(b, p)
	at := time.Unix(1_800_000_000, 0)
	n.now = func() time.Time { return at }
	for i := range perHour + 20 {
		n.deliver(context.Background(), event{FriendRequest, fmt.Sprint("stranger", i), "to"})
	}
	if len(p.sent) != perHour {
		t.Fatalf("%d notifications in one hour, want %d", len(p.sent), perHour)
	}
	// Someone else's hour is their own.
	n.deliver(context.Background(), event{FriendRequest, "stranger0", "other"})
	if len(p.sent) != perHour+1 {
		t.Fatal("one member's full hour kept another from being told")
	}
	at = at.Add(time.Hour)
	n.deliver(context.Background(), event{FriendRequest, "late", "to"})
	if len(p.sent) != perHour+2 {
		t.Fatal("nothing was told an hour later")
	}
}

func TestWhatNoLongerMattersIsForgotten(t *testing.T) {
	l := newLimits()
	at := time.Unix(1_800_000_000, 0)
	for i := range sweepAbove + 1 {
		l.allow(event{WallComment, fmt.Sprint("from", i), fmt.Sprint("to", i)}, at)
	}
	// A day later one more event sweeps everything that is over.
	l.allow(event{FriendRequest, "a", "b"}, at.Add(25*time.Hour))
	for range sweepAbove {
		l.allow(event{FriendRequest, "a", "b"}, at.Add(25*time.Hour))
	}
	l.allow(event{WallComment, "x", "y"}, at.Add(25*time.Hour))
	if len(l.pairs) > sweepAbove || len(l.hours) > sweepAbove {
		t.Fatalf("%d pairs and %d hours remembered", len(l.pairs), len(l.hours))
	}
}

func TestAnnouncingNeverWaits(t *testing.T) {
	n := NewNotifier(&book{}, &post{})
	done := make(chan struct{})
	go func() {
		defer close(done)
		// Nobody is sending: the queue fills and the rest is dropped.
		for i := range queued + 50 {
			n.Announce(WallComment, fmt.Sprint("from", i), "to")
		}
		// Telling a member about themselves, or about nobody, is nothing.
		n.Announce(WallComment, "same", "same")
		n.Announce(WallComment, "", "to")
		n.Announce(WallComment, "from", "")
	}()
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("Announce waited for a full queue")
	}
	if len(n.queue) != queued {
		t.Fatalf("%d queued, want %d", len(n.queue), queued)
	}
}

func TestRunSendsWhatIsQueuedAndStopsWithItsContext(t *testing.T) {
	b := &book{devices: map[string][]store.PushDevice{"to": {device(1, false)}}, names: map[string]string{"from": "luna"}}
	p := &post{answers: map[string]Outcome{}}
	n := NewNotifier(b, p)
	ctx, cancel := context.WithCancel(context.Background())
	stopped := make(chan struct{})
	go func() { n.Run(ctx); close(stopped) }()
	n.Announce(WallComment, "from", "to")
	deadline := time.Now().Add(5 * time.Second)
	for {
		p.mu.Lock()
		sent := len(p.sent)
		p.mu.Unlock()
		if sent == 1 {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("a queued notification was not sent")
		}
		time.Sleep(5 * time.Millisecond)
	}
	cancel()
	select {
	case <-stopped:
	case <-time.After(5 * time.Second):
		t.Fatal("Run did not stop with its context")
	}
}
