package store

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"astradia/server-go/internal/store/storetest"
)

// address is a 32-byte push address that starts with first.
func address(first byte) []byte {
	token := make([]byte, 32)
	token[0] = first
	return token
}

// targets is who member `to` would be reached on, as "first-byte/service".
func targets(t *testing.T, s *Store, to, from string) (string, string) {
	t.Helper()
	devices, name, err := s.PushTargets(context.Background(), to, from)
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, d := range devices {
		service := "released"
		if d.Sandbox {
			service = "development"
		}
		out = append(out, fmt.Sprintf("%02x/%s", d.Token[0], service))
	}
	return strings.Join(out, " "), name
}

func TestAnAddressFollowsWhoeverSignedInLastOnTheInstall(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "me", "other", "friend")
	if _, err := fx.Exec(ctx, `UPDATE users SET nick = 'Luna.Moon' WHERE id = 'friend'`); err != nil {
		t.Fatal(err)
	}
	if err := s.SavePushDevice(ctx, "me", address(1), false); err != nil {
		t.Fatal(err)
	}
	if err := s.SavePushDevice(ctx, "me", address(2), true); err != nil {
		t.Fatal(err)
	}
	// It is stored as the bytes it is, not as text.
	var kind string
	var length int
	if err := fx.QueryRow(ctx, `SELECT pg_typeof(token)::text, octet_length(token) FROM push_devices WHERE user_id = 'me' LIMIT 1`).Scan(&kind, &length); err != nil || kind != "bytea" || length != 32 {
		t.Fatalf("token stored as %s of %d bytes (%v)", kind, length, err)
	}

	// The install heard from most recently comes first, with the name the
	// other member goes by: a chosen nick, or the handle of one who chose none.
	if got, name := targets(t, s, "me", "friend"); got != "02/development 01/released" || name != "Luna.Moon" {
		t.Fatalf("targets %q for %q", got, name)
	}
	if _, name := targets(t, s, "me", "other"); name != "seeker-ther" {
		t.Fatalf("name of a member without a nick: %q", name)
	}
	// Nobody to reach: nothing is read about the other member either.
	if got, name := targets(t, s, "friend", "me"); got != "" || name != "" {
		t.Fatalf("a member with no install: %q %q", got, name)
	}

	// Saving it again is the same row, heard from now, with what the app
	// says now.
	if _, err := fx.Exec(ctx, `UPDATE push_devices SET seen_at = NOW() - INTERVAL '1 day'`); err != nil {
		t.Fatal(err)
	}
	if err := s.SavePushDevice(ctx, "me", address(1), true); err != nil {
		t.Fatal(err)
	}
	if got, _ := targets(t, s, "me", "friend"); got != "01/development 02/development" {
		t.Fatalf("after saving again: %q", got)
	}

	// Someone else signs in on the install: its address is theirs, once.
	if err := s.SavePushDevice(ctx, "other", address(1), false); err != nil {
		t.Fatal(err)
	}
	mine, _ := targets(t, s, "me", "friend")
	theirs, _ := targets(t, s, "other", "friend")
	if mine != "02/development" || theirs != "01/released" {
		t.Fatalf("mine %q, theirs %q", mine, theirs)
	}
	// The earlier member forgetting it (their sign-out, arriving late) leaves
	// the new owner's row alone.
	if err := s.ForgetPushDevice(ctx, "me", address(1)); err != nil {
		t.Fatal(err)
	}
	if theirs, _ := targets(t, s, "other", "friend"); theirs != "01/released" {
		t.Fatalf("a late sign-out took the next member's address: %q", theirs)
	}
	if err := s.ForgetPushDevice(ctx, "other", address(1)); err != nil {
		t.Fatal(err)
	}
	if theirs, _ := targets(t, s, "other", "friend"); theirs != "" {
		t.Fatalf("still reached after signing out: %q", theirs)
	}

	// Apple's other push service turns out to know the address.
	if err := s.MovePushDevice(ctx, address(2), false); err != nil {
		t.Fatal(err)
	}
	if got, _ := targets(t, s, "me", "friend"); got != "02/released" {
		t.Fatalf("after the move: %q", got)
	}
}

// The app says where it is every time it is opened. With nothing changed,
// nothing is written; once a day the row records that the install is in use.
func TestSayingTheSameAgainWritesNothingUntilADayHasPassed(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "me")
	version := func() string {
		t.Helper()
		var v string
		if err := fx.QueryRow(ctx, `SELECT xmin::text || '/' || ctid::text FROM push_devices WHERE token = $1`, address(1)).Scan(&v); err != nil {
			t.Fatal(err)
		}
		return v
	}
	if err := s.SavePushDevice(ctx, "me", address(1), false); err != nil {
		t.Fatal(err)
	}
	first := version()
	for range 3 {
		if err := s.SavePushDevice(ctx, "me", address(1), false); err != nil {
			t.Fatal(err)
		}
	}
	if now := version(); now != first {
		t.Fatalf("the row was rewritten with nothing changed (%s, then %s)", first, now)
	}
	if _, err := fx.Exec(ctx, `UPDATE push_devices SET seen_at = NOW() - INTERVAL '25 hours'`); err != nil {
		t.Fatal(err)
	}
	if err := s.SavePushDevice(ctx, "me", address(1), false); err != nil {
		t.Fatal(err)
	}
	var fresh bool
	if err := fx.QueryRow(ctx, `SELECT seen_at > NOW() - INTERVAL '1 minute' FROM push_devices WHERE token = $1`, address(1)).Scan(&fresh); err != nil || !fresh {
		t.Fatalf("a day later the install was not recorded as in use (%v)", err)
	}
}

// An install the app has not been opened on for a long time has its address
// cleared; one still in use keeps it.
func TestAddressesOfInstallsNoLongerUsedAreCleared(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "me", "other")
	for i, member := range []string{"me", "me", "other"} {
		if err := s.SavePushDevice(ctx, member, address(byte(i+1)), false); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := fx.Exec(ctx, `UPDATE push_devices SET seen_at = NOW() - INTERVAL '181 days' WHERE token = $1`, address(1)); err != nil {
		t.Fatal(err)
	}
	if _, err := fx.Exec(ctx, `UPDATE push_devices SET seen_at = NOW() - INTERVAL '179 days' WHERE token = $1`, address(3)); err != nil {
		t.Fatal(err)
	}
	cleared, err := s.PurgeUnusedPushDevices(ctx, PushDeviceUnusedAfter)
	if err != nil || cleared != 1 {
		t.Fatalf("cleared %d %v, want the one unused for longer than %v", cleared, err, PushDeviceUnusedAfter)
	}
	mine, _ := targets(t, s, "me", "other")
	theirs, _ := targets(t, s, "other", "me")
	if mine != "02/released" || theirs != "03/released" {
		t.Fatalf("left: mine %q, theirs %q", mine, theirs)
	}
	if cleared, err := s.PurgeUnusedPushDevices(ctx, PushDeviceUnusedAfter); err != nil || cleared != 0 {
		t.Fatalf("a second pass cleared %d %v", cleared, err)
	}
}

func TestOnlyTheInstallsHeardFromLastAreKept(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "me", "other")
	if err := s.SavePushDevice(ctx, "other", address(200), false); err != nil {
		t.Fatal(err)
	}
	for i := 1; i <= MaxPushDevices+3; i++ {
		if err := s.SavePushDevice(ctx, "me", address(byte(i)), false); err != nil {
			t.Fatal(err)
		}
		// Each heard from a minute after the one before.
		if _, err := fx.Exec(ctx, `UPDATE push_devices SET seen_at = $2 WHERE token = $1`,
			address(byte(i)), time.Now().Add(time.Duration(i-100)*time.Minute)); err != nil {
			t.Fatal(err)
		}
	}
	var kept string
	if err := fx.QueryRow(ctx, `SELECT string_agg(get_byte(token, 0)::text, ' ' ORDER BY get_byte(token, 0)) FROM push_devices WHERE user_id = 'me'`).Scan(&kept); err != nil {
		t.Fatal(err)
	}
	if kept != "4 5 6 7 8 9 10 11 12 13" {
		t.Fatalf("kept %s, want the %d heard from last", kept, MaxPushDevices)
	}
	// Saving one that is already kept drops none.
	if err := s.SavePushDevice(ctx, "me", address(5), false); err != nil {
		t.Fatal(err)
	}
	var count, others int
	if err := fx.QueryRow(ctx, `SELECT count(*) FILTER (WHERE user_id = 'me'), count(*) FILTER (WHERE user_id = 'other') FROM push_devices`).Scan(&count, &others); err != nil {
		t.Fatal(err)
	}
	if count != MaxPushDevices || others != 1 {
		t.Fatalf("%d of mine and %d of another member's left", count, others)
	}
}

func TestNoAddressIsKeptForAnAccountThatIsGone(t *testing.T) {
	s, fx := newTestStore(t)
	ctx := context.Background()
	storetest.AddUsers(t, fx, "me")
	// A session is still accepted for a while after its account was deleted.
	if err := s.SavePushDevice(ctx, "ghost", address(1), false); !errors.Is(err, ErrNoSuchMember) {
		t.Fatalf("an account that is gone: %v", err)
	}
	var rows int
	if err := fx.QueryRow(ctx, `SELECT count(*) FROM push_devices`).Scan(&rows); err != nil || rows != 0 {
		t.Fatalf("%d rows %v", rows, err)
	}
	// Not a push address at all: the table refuses it, whoever asks.
	if err := s.SavePushDevice(ctx, "me", []byte{1, 2, 3}, false); err == nil {
		t.Fatal("three bytes were stored as a push address")
	}

	// An address on its way in while the account is being deleted is stored
	// before the deletion clears the member's rows, or not at all. The
	// deletion (the API's) locks the account's row first.
	deletion, err := fx.Begin(ctx)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = deletion.Rollback(ctx) }()
	if _, err := deletion.Exec(ctx, `SELECT 1 FROM users WHERE id = 'me' FOR UPDATE`); err != nil {
		t.Fatal(err)
	}
	saved := make(chan error, 1)
	go func() { saved <- s.SavePushDevice(context.Background(), "me", address(9), false) }()
	select {
	case err := <-saved:
		t.Fatalf("the address was stored without waiting for the deletion: %v", err)
	case <-time.After(300 * time.Millisecond):
	}
	if _, err := deletion.Exec(ctx, `DELETE FROM push_devices WHERE user_id = 'me'`); err != nil {
		t.Fatal(err)
	}
	if _, err := deletion.Exec(ctx, `DELETE FROM users WHERE id = 'me'`); err != nil {
		t.Fatal(err)
	}
	if err := deletion.Commit(ctx); err != nil {
		t.Fatal(err)
	}
	select {
	case err := <-saved:
		if !errors.Is(err, ErrNoSuchMember) {
			t.Fatalf("after the deletion: %v", err)
		}
	case <-time.After(10 * time.Second):
		t.Fatal("the save never finished")
	}
	if err := fx.QueryRow(ctx, `SELECT count(*) FROM push_devices`).Scan(&rows); err != nil || rows != 0 {
		t.Fatalf("%d rows left behind a deleted account (%v)", rows, err)
	}
}
