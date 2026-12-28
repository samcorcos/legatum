-- One row per cloud save a player deleted, so another device's next upload cannot bring it back (#2441).
-- Saves the server prunes past MAX_CLOUD_SAVES leave no row: going back to one uploads it again.
CREATE TABLE IF NOT EXISTS deleted_saves (
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  campaign_id TEXT NOT NULL,
  deleted_at INTEGER NOT NULL,
  PRIMARY KEY (account_id, campaign_id)
);
