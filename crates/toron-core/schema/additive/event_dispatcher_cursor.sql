CREATE TABLE IF NOT EXISTS event_dispatcher_cursor (
  id TEXT PRIMARY KEY,
  seq INTEGER NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX IF NOT EXISTS event_deliveries_sub_event
  ON event_deliveries (subscription_id, json_extract(payload, '$.event_id'))
  WHERE json_extract(payload, '$.event_id') IS NOT NULL;
