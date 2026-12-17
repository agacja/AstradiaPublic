-- 000008_safety — blocking members and reporting what they wrote.
--
-- The App Store asks this of any app in which people see what others wrote.
-- A member may block another: that ends whatever is between the two and
-- keeps either from asking the other for anything again. A member may also
-- report another, or one comment of theirs, to the people who run Astradia.
--
-- No foreign keys to users, on purpose: adding one locks users against
-- writes until the migration ends, and a migration that waits behind a long
-- transaction there, and is stopped, leaves the schema dirty, which stops
-- every release from starting. The service checks that a member exists
-- before it writes a row, and deleting an account deletes its rows here.
-- Both tables are new, so their indexes are built on nothing.
-- IF NOT EXISTS: shared DB.

CREATE TABLE IF NOT EXISTS social_blocks (
  blocker_id VARCHAR(64) NOT NULL,
  blocked_id VARCHAR(64) NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  PRIMARY KEY (blocker_id, blocked_id),
  CONSTRAINT social_blocks_no_self CHECK (blocker_id <> blocked_id)
);

CREATE INDEX IF NOT EXISTS idx_social_blocks_blocked ON social_blocks (blocked_id);

CREATE TABLE IF NOT EXISTS social_reports (
  id VARCHAR(64) PRIMARY KEY,
  reporter_id VARCHAR(64) NOT NULL,
  reported_id VARCHAR(64) NOT NULL,
  reason VARCHAR(16) NOT NULL,
  -- The comment reported, if one was, and its words as they read then, so
  -- it can still be judged after its author removes it.
  comment_id VARCHAR(64),
  comment_body TEXT,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  resolved_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_social_reports_reporter ON social_reports (reporter_id, created_at);
CREATE INDEX IF NOT EXISTS idx_social_reports_open ON social_reports (created_at) WHERE resolved_at IS NULL;
