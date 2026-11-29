CREATE TABLE IF NOT EXISTS app_validations (
    id         TEXT PRIMARY KEY,
    app_id     TEXT NOT NULL,
    level      TEXT NOT NULL,
    checks     TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_validations_app
    ON app_validations (app_id, created_at);
