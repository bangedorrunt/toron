-- bd-mail-log-at-send-i6reu: the copy-on-read backfill counter. One row,
-- bumped by ingest_delivered_mail for every row it adds while the old
-- bus-only path drains to zero. No older binary reads it; removal date
-- 2027-01-15 (the backfill-removal bead).
CREATE TABLE IF NOT EXISTS inbox_stats (
    name  TEXT PRIMARY KEY,
    value INTEGER NOT NULL DEFAULT 0
);
