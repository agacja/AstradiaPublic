-- 000011_shared_pnl — a member's PnL, shown to their friends on purpose.
--
-- A small JSONB document the member's own page publishes when they switch
-- sharing on, and clears when they switch it off: the open result and the
-- realized result of the last 90 days, in dollars, and when it was read.
-- Friends read it on the member's page and nowhere else. NULL: not shared.
--
-- A nullable column with no default: adding it rewrites no row and holds the
-- table's lock only for the catalog change. IF NOT EXISTS: shared DB.

ALTER TABLE users ADD COLUMN IF NOT EXISTS shared_pnl JSONB;
