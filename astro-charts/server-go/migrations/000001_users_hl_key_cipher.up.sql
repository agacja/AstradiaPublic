-- 000001_users_hl_key_cipher — BYTEA secret column on users.
--
-- House rules (Epsilon style): every secret column is BYTEA; plaintext never
-- appears in a query, a log line, or a response body. IF NOT EXISTS because the
-- TS server's own migration may have already added this column — this must be
-- a no-op on an already-migrated DB. The legacy TEXT column
-- (hyperliquid_api_key_encrypted) is NOT dropped here; that happens manually
-- after cutover is verified.

ALTER TABLE users ADD COLUMN IF NOT EXISTS hl_key_cipher BYTEA;
