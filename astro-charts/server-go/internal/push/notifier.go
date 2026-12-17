package push

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"log"
	"sync"
	"time"

	"astradia/server-go/internal/store"
)

// What a member is told about.
const (
	// FriendRequest: `from` asked `to` to be friends.
	FriendRequest = "friend_request"
	// FriendAccepted: `from` accepted the request `to` sent.
	FriendAccepted = "friend_accepted"
	// WallComment: `from` wrote on the wall of `to`.
	WallComment = "wall_comment"
)

// sentences are what the member reads, with the other member's name.
var sentences = map[string]string{
	FriendRequest:  "%s sent you a friend request.",
	FriendAccepted: "%s accepted your friend request.",
	WallComment:    "%s wrote on your wall.",
}

// Targets is what the notifier reads and keeps in the store.
type Targets interface {
	PushTargets(ctx context.Context, to, from string) ([]store.PushDevice, string, error)
	ForgetPushDevice(ctx context.Context, userID string, token []byte) error
	MovePushDevice(ctx context.Context, token []byte, sandbox bool) error
}

// Sender hands a notification to Apple.
type Sender interface {
	Send(ctx context.Context, sandbox bool, token []byte, n Notification) (Outcome, string)
}

type event struct {
	kind, from, to string
}

const (
	// queued is how many notifications may wait to be sent. One more than
	// that is dropped: a notification is a courtesy, never a record.
	queued = 256
	// workers send at once.
	workers = 2
	// deliverBudget bounds everything one notification takes.
	deliverBudget = 20 * time.Second
)

// Notifier sends notifications in the background, so that nothing a member
// does waits for Apple, or fails because of it.
type Notifier struct {
	targets Targets
	sender  Sender
	queue   chan event
	limits  *limits
	now     func() time.Time
}

// NewNotifier is a notifier that sends through sender. Run starts it.
func NewNotifier(targets Targets, sender Sender) *Notifier {
	return &Notifier{
		targets: targets,
		sender:  sender,
		queue:   make(chan event, queued),
		limits:  newLimits(),
		now:     time.Now,
	}
}

// Announce queues telling member `to` what member `from` just did. It never
// waits: with the queue full, the notification is dropped.
func (n *Notifier) Announce(kind, from, to string) {
	if from == to || from == "" || to == "" {
		return
	}
	select {
	case n.queue <- event{kind, from, to}:
	default:
		log.Printf("push: queue full, one notification dropped")
	}
}

// Run sends what is queued until ctx ends. What is still queued then is
// dropped.
func (n *Notifier) Run(ctx context.Context) {
	var wg sync.WaitGroup
	for range workers {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for {
				select {
				case <-ctx.Done():
					return
				case e := <-n.queue:
					n.deliver(ctx, e)
				}
			}
		}()
	}
	wg.Wait()
}

func (n *Notifier) deliver(ctx context.Context, e event) {
	sentence, known := sentences[e.kind]
	if !known || !n.limits.allow(e, n.now()) {
		return
	}
	ctx, cancel := context.WithTimeout(ctx, deliverBudget)
	defer cancel()
	devices, name, err := n.targets.PushTargets(ctx, e.to, e.from)
	if err != nil {
		log.Printf("push: targets not read")
		return
	}
	if len(devices) == 0 {
		return
	}
	note := Notification{Body: fmt.Sprintf(sentence, name), Kind: e.kind, Collapse: collapse(e)}
	for _, device := range devices {
		n.send(ctx, e.to, device, note)
	}
}

// send delivers to one install. The app can only guess which of Apple's two
// services knows its address, so an address unknown to the one on record is
// tried at the other, and the record is put right. An address neither knows,
// or that Apple says is no longer in use, is forgotten.
func (n *Notifier) send(ctx context.Context, owner string, device store.PushDevice, note Notification) {
	outcome, why := n.sender.Send(ctx, device.Sandbox, device.Token, note)
	if outcome == Unknown {
		outcome, why = n.sender.Send(ctx, !device.Sandbox, device.Token, note)
		switch outcome {
		case Delivered:
			if err := n.targets.MovePushDevice(ctx, device.Token, !device.Sandbox); err != nil {
				log.Printf("push: push service of an address not recorded")
			}
			return
		case Unknown:
			outcome = Gone
		}
	}
	switch outcome {
	case Gone:
		if err := n.targets.ForgetPushDevice(ctx, owner, device.Token); err != nil {
			log.Printf("push: an unused address not removed")
		}
	case Failed:
		log.Printf("push: not delivered (%s)", why)
	}
}

// collapse names what a later notification of the same kind from the same
// member replaces on the phone. Apple takes at most 64 bytes.
func collapse(e event) string {
	sum := sha256.Sum256([]byte(e.kind + "\x00" + e.from))
	return hex.EncodeToString(sum[:16])
}

// How often a member is told.
const (
	// requestEvery: one member is told once a day that the same other member
	// asked to be friends, or accepted. A request can be withdrawn and sent
	// again as often as its sender likes; the phone hears of it once.
	requestEvery = 24 * time.Hour
	// wallEvery: several comments written in one go are one notification.
	wallEvery = time.Minute
	// perHour is the most notifications one member gets in an hour, whoever
	// they come from.
	perHour = 30
	// sweepAbove is the number of remembered pairs above which the ones that
	// no longer matter are dropped.
	sweepAbove = 4096
)

// limits remembers, in this process only, what was sent lately. A restart
// forgets it, and the worst of that is one notification sent again.
type limits struct {
	mu    sync.Mutex
	pairs map[event]time.Time
	hours map[string]hour
}

type hour struct {
	began time.Time
	sent  int
}

func newLimits() *limits {
	return &limits{pairs: map[event]time.Time{}, hours: map[string]hour{}}
}

func every(kind string) time.Duration {
	if kind == WallComment {
		return wallEvery
	}
	return requestEvery
}

// allow reports whether e may be sent at now, and counts it if so.
func (l *limits) allow(e event, now time.Time) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	if last, sent := l.pairs[e]; sent && now.Sub(last) < every(e.kind) {
		return false
	}
	h := l.hours[e.to]
	if now.Sub(h.began) >= time.Hour {
		h = hour{began: now}
	}
	if h.sent >= perHour {
		return false
	}
	h.sent++
	l.hours[e.to] = h
	l.pairs[e] = now
	if len(l.pairs) > sweepAbove || len(l.hours) > sweepAbove {
		l.sweep(now)
	}
	return true
}

func (l *limits) sweep(now time.Time) {
	for e, last := range l.pairs {
		if now.Sub(last) >= every(e.kind) {
			delete(l.pairs, e)
		}
	}
	for to, h := range l.hours {
		if now.Sub(h.began) >= time.Hour {
			delete(l.hours, to)
		}
	}
}
