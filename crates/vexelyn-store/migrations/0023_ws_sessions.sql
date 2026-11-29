CREATE TABLE IF NOT EXISTS ws_sessions (
    id                TEXT PRIMARY KEY,
    workspace_id      TEXT NOT NULL,
    app_id            TEXT,
    url               TEXT NOT NULL,
    headers           TEXT NOT NULL DEFAULT '{}',
    status            TEXT NOT NULL DEFAULT 'created',
    messages_sent     INTEGER NOT NULL DEFAULT 0,
    messages_received INTEGER NOT NULL DEFAULT 0,
    last_error        TEXT,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    closed_at         TEXT
);

CREATE INDEX IF NOT EXISTS idx_ws_sessions_workspace
    ON ws_sessions (workspace_id, created_at);
