CREATE TABLE IF NOT EXISTS event_delivery_keys (
  subscription_id TEXT NOT NULL,
  event_id TEXT NOT NULL,
  PRIMARY KEY (subscription_id, event_id)
);
