package store

import (
	"context"
	"time"
)

// Where a member's notifications go (migration 000010).

// A push address is 32 bytes today; Apple says it may grow.
const (
	MinPushTokenBytes = 32
	MaxPushTokenBytes = 100
)

// PushDeviceUnusedAfter is how long an install may go without the app being
// opened on it before its address is cleared (PurgeUnusedPushDevices). The
// app says it is there whenever it is opened, and comes back by itself.
const PushDeviceUnusedAfter = 180 * 24 * time.Hour

// MaxPushDevices is how many installs of the app one member's notifications
// go to: the ones heard from most recently. Nobody carries more phones and
// tablets than this, and it bounds what one event can send.
const MaxPushDevices = 10

// PushDevice is one install of the app that a member's notifications go to.
type PushDevice struct {
	// Token is the address Apple gave the install, as the bytes it is.
	Token []byte
	// Sandbox says which of Apple's two push services knows the address:
	// the one for builds under development, or the one for released builds.
	Sandbox bool
}

// SavePushDevice records that notifications for userID go to the install with
// this address. An address belongs to one install, so it moves to whoever
// signed in on it last, and of a member's installs only the MaxPushDevices
// heard from most recently are kept. ErrNoSuchMember when the account is
// gone: a session is still accepted for a while after its account was
// deleted, and the table has no foreign key to turn the row away.
//
// One statement. The account's row is read under a lock that an account
// deletion waits for, and that waits for one, so the address is stored wholly
// before the deletion clears the member's rows, or not at all.
//
// The app says where it is every time it is opened, and almost always
// nothing has changed. Then nothing is written: the row is rewritten only for
// a new owner, a different push service, or once a day to record that the
// install is still in use.
//
// The trimming sees the table as it was before the row was written, which is
// why it keeps one fewer of the other installs and never names the address
// being saved.
func (s *Store) SavePushDevice(ctx context.Context, userID string, token []byte, sandbox bool) error {
	var member bool
	err := s.pool.QueryRow(ctx,
		`WITH member AS (
		   SELECT id FROM users WHERE id = $1::varchar FOR KEY SHARE
		 ), saved AS (
		   INSERT INTO push_devices (token, user_id, sandbox)
		   SELECT $2::bytea, id, $3::boolean FROM member
		   ON CONFLICT (token) DO UPDATE
		   SET user_id = EXCLUDED.user_id, sandbox = EXCLUDED.sandbox, seen_at = NOW()
		   WHERE push_devices.user_id <> EXCLUDED.user_id
		      OR push_devices.sandbox <> EXCLUDED.sandbox
		      OR push_devices.seen_at < NOW() - INTERVAL '1 day'
		   RETURNING 1
		 ), trimmed AS (
		   DELETE FROM push_devices
		   WHERE EXISTS (SELECT 1 FROM saved) AND token IN (
		     SELECT token FROM push_devices
		     WHERE user_id = $1::varchar AND token <> $2::bytea
		     ORDER BY seen_at DESC, token OFFSET $4::int)
		 )
		 SELECT EXISTS (SELECT 1 FROM member)`,
		userID, token, sandbox, MaxPushDevices-1).Scan(&member)
	if err != nil {
		return err
	}
	if !member {
		return ErrNoSuchMember
	}
	return nil
}

// PurgeUnusedPushDevices clears the addresses of installs the app has not
// been opened on for longer than unused, and says how many there were. An
// install whose app was removed is cleared sooner, the first time Apple
// refuses a notification for it; this is for the ones nothing was ever sent
// to.
func (s *Store) PurgeUnusedPushDevices(ctx context.Context, unused time.Duration) (int64, error) {
	tag, err := s.pool.Exec(ctx,
		`DELETE FROM push_devices WHERE seen_at < NOW() - make_interval(secs => $1)`, unused.Seconds())
	if err != nil {
		return 0, err
	}
	return tag.RowsAffected(), nil
}

// ForgetPushDevice stops userID's notifications going to this address: the
// member signed out of the install or turned notifications off, or Apple no
// longer delivers to it. An address that is now someone else's is left alone:
// another member may have signed in on the same install in the meantime.
func (s *Store) ForgetPushDevice(ctx context.Context, userID string, token []byte) error {
	_, err := s.pool.Exec(ctx, `DELETE FROM push_devices WHERE token = $1 AND user_id = $2`, token, userID)
	return err
}

// PushTargets is everything one notification needs, in one read: where the
// notifications of member `to` go, the install heard from most recently
// first, and the name member `from` goes by. No installs, no name: nothing
// is going to be sent.
func (s *Store) PushTargets(ctx context.Context, to, from string) ([]PushDevice, string, error) {
	rows, err := s.pool.Query(ctx,
		`SELECT d.token, d.sandbox, (SELECT nick FROM users WHERE id = $2)
		 FROM push_devices d WHERE d.user_id = $1
		 ORDER BY d.seen_at DESC, d.token LIMIT $3`, to, from, MaxPushDevices)
	if err != nil {
		return nil, "", err
	}
	defer rows.Close()
	var (
		out  []PushDevice
		nick *string
	)
	for rows.Next() {
		var d PushDevice
		if err := rows.Scan(&d.Token, &d.Sandbox, &nick); err != nil {
			return nil, "", err
		}
		out = append(out, d)
	}
	if err := rows.Err(); err != nil || len(out) == 0 {
		return nil, "", err
	}
	return out, displayName(nick, from), nil
}

// MovePushDevice records that Apple's other push service is the one that
// knows this address. The app can only guess which it is.
func (s *Store) MovePushDevice(ctx context.Context, token []byte, sandbox bool) error {
	_, err := s.pool.Exec(ctx, `UPDATE push_devices SET sandbox = $2 WHERE token = $1`, token, sandbox)
	return err
}
