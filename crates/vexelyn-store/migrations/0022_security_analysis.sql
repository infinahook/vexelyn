CREATE TABLE IF NOT EXISTS security_scans (
    id           TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    app_id       TEXT NOT NULL,
    version      TEXT NOT NULL DEFAULT '',
    kind         TEXT NOT NULL DEFAULT 'connector',
    checks       TEXT NOT NULL DEFAULT '[]',
    findings     TEXT NOT NULL DEFAULT '[]',
    score        REAL NOT NULL DEFAULT 0,
    decision     TEXT NOT NULL DEFAULT 'review',
    tools        TEXT NOT NULL DEFAULT '[]',
    sources      TEXT NOT NULL DEFAULT '[]',
    limits_note  TEXT NOT NULL DEFAULT '',
    created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_security_scans_app ON security_scans (app_id, created_at);

CREATE TABLE IF NOT EXISTS security_advisories (
    id         TEXT PRIMARY KEY,
    source     TEXT NOT NULL,
    ecosystem  TEXT NOT NULL,
    package    TEXT NOT NULL,
    range      TEXT NOT NULL,
    severity   TEXT NOT NULL,
    summary    TEXT NOT NULL DEFAULT '',
    fixed      TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_security_advisories_package
    ON security_advisories (ecosystem, package);
