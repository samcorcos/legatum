-- Legatum Accounts & Cloud Saves schema (D1 / SQLite).
-- Applied via `npx wrangler d1 migrations apply legatum-accounts`.

CREATE TABLE IF NOT EXISTS accounts (
  id TEXT PRIMARY KEY,
  email TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS auth_codes (
  id TEXT PRIMARY KEY,
  email TEXT NOT NULL,
  code_hash TEXT NOT NULL,
  salt TEXT NOT NULL,
  expires_at INTEGER NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_auth_codes_email ON auth_codes(email);

CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  token_hash TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_account_id ON sessions(account_id);

CREATE TABLE IF NOT EXISTS cloud_saves (
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  campaign_id TEXT NOT NULL,
  object_key TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,
  content_hash TEXT NOT NULL DEFAULT '',
  predecessor_hash TEXT NOT NULL DEFAULT '',
  turn INTEGER NOT NULL,
  saved_at TEXT NOT NULL,
  label TEXT NOT NULL,
  faction TEXT NOT NULL DEFAULT '',
  rules_version INTEGER NOT NULL DEFAULT 0,
  size_bytes INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (account_id, campaign_id)
);
CREATE INDEX IF NOT EXISTS idx_cloud_saves_account_updated ON cloud_saves(account_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS pending_r2_deletes (
  prefix TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL
);

-- Reserved for Phase 2b cross-platform provider links and paid faction entitlements (#1589).
CREATE TABLE IF NOT EXISTS links (
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  provider_user_id TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (provider, provider_user_id)
);

CREATE TABLE IF NOT EXISTS entitlements (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  sku TEXT NOT NULL,
  source TEXT NOT NULL,
  source_ref TEXT NOT NULL,
  granted_at TEXT NOT NULL,
  revoked_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_entitlements_account_id ON entitlements(account_id);
