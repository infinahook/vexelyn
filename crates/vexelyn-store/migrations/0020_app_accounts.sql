CREATE TABLE IF NOT EXISTS app_accounts (
    id           TEXT PRIMARY KEY,
    app_id       TEXT NOT NULL,
    label        TEXT NOT NULL,
    connector_id TEXT NOT NULL UNIQUE,
    created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_accounts_app ON app_accounts (app_id);
