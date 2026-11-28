CREATE TABLE IF NOT EXISTS ecosystem_extensions (
    id TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    version TEXT NOT NULL,
    status TEXT NOT NULL,
    data TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (workspace_id, id)
);
CREATE INDEX IF NOT EXISTS idx_ecosystem_extensions_kind ON ecosystem_extensions(workspace_id, kind);
CREATE INDEX IF NOT EXISTS idx_ecosystem_extensions_status ON ecosystem_extensions(workspace_id, status);
CREATE TABLE IF NOT EXISTS ecosystem_capabilities (
    workspace_id TEXT NOT NULL,
    extension_id TEXT NOT NULL,
    capability TEXT NOT NULL,
    verified INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (workspace_id, extension_id, capability)
);
CREATE INDEX IF NOT EXISTS idx_ecosystem_capabilities_name ON ecosystem_capabilities(workspace_id, capability);
