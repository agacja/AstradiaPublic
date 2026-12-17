-- 000010_push_devices — where a member's notifications go.
--
-- One row is one install of the iPhone app: the address Apple gives it for
-- notifications, the member signed in on it, and which of Apple's two push
-- services knows the address. The app adds the row when the member allows
-- notifications and removes it when they sign out or turn them off; this
-- service removes it when Apple says the address is no longer in use.
--
-- The address is binary (32 bytes today; Apple says it may grow), so it is
-- kept as BYTEA like every other binary value here, never as its hex text.
-- The fixed-width columns come first, so a row carries no padding.
--
-- A new table with no foreign key: nothing existing is locked or altered.
-- Account deletion removes a member's rows by name (the API's deletion.rs).
-- IF NOT EXISTS: shared DB.

CREATE TABLE IF NOT EXISTS push_devices (
  seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
  sandbox BOOLEAN NOT NULL DEFAULT FALSE,
  token BYTEA PRIMARY KEY CHECK (octet_length(token) BETWEEN 32 AND 100),
  user_id VARCHAR(255) NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_push_devices_user ON push_devices (user_id);
