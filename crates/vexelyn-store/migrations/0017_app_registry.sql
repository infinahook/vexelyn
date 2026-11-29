CREATE TABLE IF NOT EXISTS app_registry (
    id               TEXT PRIMARY KEY,
    workspace_id     TEXT NOT NULL,
    name             TEXT NOT NULL,
    description      TEXT NOT NULL DEFAULT '',
    category         TEXT NOT NULL DEFAULT 'other',
    vendor           TEXT NOT NULL DEFAULT '',
    version          TEXT NOT NULL DEFAULT '0.0.0',
    kind             TEXT NOT NULL,
    manifest         TEXT NOT NULL,
    capabilities     TEXT NOT NULL,
    auth_kind        TEXT NOT NULL DEFAULT 'none',
    connector_id     TEXT,
    extension_id     TEXT,
    plugin_id        TEXT,
    mcp_server_id    TEXT,
    status           TEXT NOT NULL,
    connection_state TEXT NOT NULL DEFAULT 'disconnected',
    last_error       TEXT,
    favorite         INTEGER NOT NULL DEFAULT 0,
    tags             TEXT NOT NULL DEFAULT '[]',
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_registry_workspace
    ON app_registry (workspace_id, status, kind);

CREATE TABLE IF NOT EXISTS app_versions (
    app_id     TEXT NOT NULL,
    version    TEXT NOT NULL,
    manifest   TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (app_id, version)
);

CREATE TABLE IF NOT EXISTS app_events (
    id         TEXT PRIMARY KEY,
    app_id     TEXT NOT NULL,
    kind       TEXT NOT NULL,
    detail     TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_events_app
    ON app_events (app_id, created_at);
