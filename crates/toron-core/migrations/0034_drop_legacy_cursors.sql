-- bd-drop-legacy-cursors-2684o: one cursor notion (ADR-0041).
--
-- The legacy per-(project, agent, plane) high-water moves onto the log
-- cursor row for the reader's npub. `last_seen_ids` is additive and may be
-- absent on a store last opened before it landed, so it is not copied; the
-- id set starts empty (one bounded same-second re-read).
--
-- The workflow DeliveryCursorStore snapshot is not an inbox read cursor (the
-- effect-kernel contract keeps it across restarts), so it moves to its own
-- table. Both legacy tables then go.

ALTER TABLE inbox_cursor ADD COLUMN last_seen_us INTEGER NOT NULL DEFAULT 0;
ALTER TABLE inbox_cursor ADD COLUMN last_seen_ids TEXT NOT NULL DEFAULT '[]';
ALTER TABLE inbox_cursor ADD COLUMN last_poll_us INTEGER NOT NULL DEFAULT 0;

INSERT INTO inbox_cursor
    (reader_npub, stream, log_offset, updated_ts_us, last_seen_us, last_poll_us)
SELECT a.pubkey, a.pubkey, 0, MAX(c.last_seen_us, c.last_poll_us),
       c.last_seen_us, c.last_poll_us
FROM inbox_cursors c
JOIN agents a ON a.project_slug = c.project_slug AND a.name = c.agent_name
WHERE true
ON CONFLICT (reader_npub, stream) DO UPDATE SET
    last_seen_us = MAX(inbox_cursor.last_seen_us, excluded.last_seen_us),
    last_poll_us = MAX(inbox_cursor.last_poll_us, excluded.last_poll_us),
    updated_ts_us = MAX(inbox_cursor.updated_ts_us, excluded.updated_ts_us);

CREATE TABLE IF NOT EXISTS workflow_delivery_cursor (
    session        TEXT PRIMARY KEY,
    delivered_json TEXT    NOT NULL DEFAULT '[]',
    cursor         INTEGER NOT NULL DEFAULT 0,
    updated_us     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workflow_delivery_cursor_updated
    ON workflow_delivery_cursor (updated_us);

INSERT INTO workflow_delivery_cursor (session, delivered_json, cursor, updated_us)
SELECT session, delivered_json, cursor, updated_us FROM delivery_cursors;

DROP TABLE IF EXISTS delivery_cursors;
DROP TABLE IF EXISTS inbox_cursors;
