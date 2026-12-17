package store

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"
)

// Blocking and reporting, which the App Store asks of any app in which people
// see what others wrote (migration 000008).

// ErrNoSuchMember: no account has that id, or no longer.
var ErrNoSuchMember = errors.New("store: no such member")

// ErrTooManyReports: the member has sent as many reports as one may in a day.
var ErrTooManyReports = errors.New("store: too many reports today")

// MaxReportsPerDay is how many reports one member may send in 24 hours: far
// more than anyone who is being bothered needs, and few enough that nobody
// fills the table.
const MaxReportsPerDay = 20

// ReportReasons are the reasons a report may give, as fixed words.
var ReportReasons = map[string]bool{
	"spam": true, "harassment": true, "hate": true, "sexual": true, "violence": true, "other": true,
}

// bothExist is true when $1 and $2 are two accounts that exist.
const bothExist = `SELECT (SELECT count(*) FROM users WHERE id IN ($1::varchar, $2::varchar)) = 2`

// blockedEitherWay is true when $1 has blocked $2 or $2 has blocked $1.
const blockedEitherWay = `EXISTS (SELECT 1 FROM social_blocks
	WHERE (blocker_id = $1 AND blocked_id = $2) OR (blocker_id = $2 AND blocked_id = $1))`

// Block ends whatever is between blocker and blocked (a friendship, a request
// either way, synastry consent, what each wrote on the other's wall) and
// records the block, so neither can ask the other for anything while it
// stands. Blocking someone already blocked changes nothing more.
func (s *Store) Block(ctx context.Context, blocker, blocked string) error {
	if blocker == blocked {
		return ErrSelfFriend
	}
	tx, err := s.pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.ReadCommitted})
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback(ctx) }()
	// The lock a request and a removal of the pair take: a request on its way
	// is decided wholly before the block or wholly after it.
	if _, err := tx.Exec(ctx, `SELECT pg_advisory_xact_lock($1)`, friendPairLockKey(blocker, blocked)); err != nil {
		return err
	}
	// Both accounts, the caller's own included: these tables have no foreign
	// keys, and a session is still accepted for up to a week after its
	// account was deleted.
	var both bool
	if err := tx.QueryRow(ctx, bothExist, blocker, blocked).Scan(&both); err != nil {
		return err
	}
	if !both {
		return ErrNoSuchMember
	}
	for _, statement := range []string{
		`INSERT INTO social_blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING`,
		`DELETE FROM friendships
		 WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)`,
		`DELETE FROM synastry_consents WHERE ` + consentPair,
		`DELETE FROM profile_comments
		 WHERE (profile_id = $1 AND author_id = $2) OR (profile_id = $2 AND author_id = $1)`,
	} {
		if _, err := tx.Exec(ctx, statement, blocker, blocked); err != nil {
			return err
		}
	}
	return tx.Commit(ctx)
}

// Unblock lifts a block the member made. Nothing that the block ended comes
// back: the two are strangers again, and either may send a request.
func (s *Store) Unblock(ctx context.Context, blocker, blocked string) (bool, error) {
	tag, err := s.pool.Exec(ctx,
		`DELETE FROM social_blocks WHERE blocker_id = $1 AND blocked_id = $2`, blocker, blocked)
	if err != nil {
		return false, err
	}
	return tag.RowsAffected() > 0, nil
}

// BlockedMember is one member the caller blocked, by the name they go by now.
type BlockedMember struct {
	UserID    string    `json:"userId"`
	Nick      string    `json:"nick"`
	BlockedAt time.Time `json:"blockedAt"`
}

// Blocked lists the members the caller blocked, the latest first.
func (s *Store) Blocked(ctx context.Context, blocker string) ([]BlockedMember, error) {
	rows, err := s.pool.Query(ctx, `
		SELECT b.blocked_id, u.nick, b.created_at
		FROM social_blocks b JOIN users u ON u.id = b.blocked_id
		WHERE b.blocker_id = $1
		ORDER BY b.created_at DESC, b.blocked_id
		LIMIT 500`, blocker)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	out := []BlockedMember{}
	for rows.Next() {
		var m BlockedMember
		var nick *string
		if err := rows.Scan(&m.UserID, &nick, &m.BlockedAt); err != nil {
			return nil, err
		}
		m.Nick = displayName(nick, m.UserID)
		out = append(out, m)
	}
	return out, rows.Err()
}

// Report records a member's report about another member, or about one
// comment of theirs, for the people who run Astradia to look at. A comment's
// words are kept as they read now, so it can be judged after its author
// removes it. commentID is empty when the report is about the member.
func (s *Store) Report(ctx context.Context, reporter, reported, reason, commentID string) (string, error) {
	if reporter == reported {
		return "", ErrSelfFriend
	}
	var comment *string
	if commentID != "" {
		comment = &commentID
	}
	id := newID("rp")
	tag, err := s.pool.Exec(ctx, `
		INSERT INTO social_reports (id, reporter_id, reported_id, reason, comment_id, comment_body)
		SELECT $1::varchar, $2::varchar, $3::varchar, $4::varchar, $5::varchar,
		       (SELECT body FROM profile_comments WHERE id = $5::varchar AND author_id = $3::varchar)
		WHERE (SELECT count(*) FROM users WHERE id IN ($2::varchar, $3::varchar)) = 2
		  AND (SELECT count(*) FROM social_reports
		       WHERE reporter_id = $2::varchar AND created_at > NOW() - INTERVAL '1 day') < $6::int`,
		id, reporter, reported, reason, comment, MaxReportsPerDay)
	if err != nil {
		return "", err
	}
	if tag.RowsAffected() > 0 {
		return id, nil
	}
	var both bool
	if err := s.pool.QueryRow(ctx, bothExist, reporter, reported).Scan(&both); err != nil {
		return "", err
	}
	if !both {
		return "", ErrNoSuchMember
	}
	return "", ErrTooManyReports
}

// Banned reports whether Friends is closed for the member: a ban names their
// sign-in identity or their e-mail address in lower case (migration 000009),
// never the account, so that a new account does not lift it. An error means
// the question could not be answered; it never stands for "not banned".
func (s *Store) Banned(ctx context.Context, userID string) (bool, error) {
	var banned bool
	err := s.pool.QueryRow(ctx, `
		SELECT EXISTS (SELECT 1 FROM users u JOIN social_bans b
		               ON b.identity IN (u.alchemy_id, LOWER(u.email))
		               WHERE u.id = $1)`, userID).Scan(&banned)
	return banned, err
}
