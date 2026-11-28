-- bd-apmcl: the retention pass scans only rows that have an expiry.
CREATE INDEX IF NOT EXISTS bus_events_expiry
  ON bus_events (expires_at) WHERE expires_at IS NOT NULL;
