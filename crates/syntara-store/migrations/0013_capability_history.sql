CREATE TABLE IF NOT EXISTS ecosystem_capability_history (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    extension_id TEXT NOT NULL,
    capability TEXT NOT NULL,
    tool TEXT NOT NULL,
    verification_type TEXT NOT NULL,
    state TEXT NOT NULL,
    fingerprint TEXT,
    source TEXT,
    error TEXT,
    verified_at TEXT NOT NULL,
    expires_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_capability_history ON ecosystem_capability_history(workspace_id, extension_id, capability, verified_at DESC);
