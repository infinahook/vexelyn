CREATE TABLE IF NOT EXISTS app_drafts (
    id          TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    kind        TEXT NOT NULL,
    request     TEXT NOT NULL,
    manifest    TEXT NOT NULL,
    status      TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_drafts_workspace
    ON app_drafts (workspace_id, created_at);
