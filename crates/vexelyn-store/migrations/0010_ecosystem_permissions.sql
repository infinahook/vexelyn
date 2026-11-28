CREATE TABLE IF NOT EXISTS ecosystem_permissions (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    extension_id TEXT NOT NULL,
    permission TEXT NOT NULL,
    status TEXT NOT NULL,
    scope TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL,
    data TEXT NOT NULL,
    expires_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_ecosystem_permissions_extension ON ecosystem_permissions(workspace_id, extension_id, permission);
