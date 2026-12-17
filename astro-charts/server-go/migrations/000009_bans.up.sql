-- 000009_bans — who Friends is closed for.
--
-- The people who run Astradia close Friends for a member who broke its rules
-- (the API's operator routes write the rows). A ban names a sign-in identity
-- or a lower-cased e-mail address, never an account, so deleting the account
-- and signing up again does not lift it. This service reads the table before
-- it answers a member anything.
--
-- A new table with no foreign key: nothing existing is locked or altered.
-- IF NOT EXISTS: shared DB.

CREATE TABLE IF NOT EXISTS social_bans (
  identity VARCHAR(255) PRIMARY KEY,
  reason VARCHAR(64) NOT NULL DEFAULT '',
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
