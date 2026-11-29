CREATE TABLE IF NOT EXISTS ssh_hosts (
    id               TEXT PRIMARY KEY,
    workspace_id     TEXT NOT NULL,
    label            TEXT NOT NULL,
    host             TEXT NOT NULL,
    port             INTEGER NOT NULL DEFAULT 22,
    username         TEXT NOT NULL,
    key_ref          TEXT,
    known_hosts      TEXT NOT NULL DEFAULT '',
    allowed_commands TEXT NOT NULL DEFAULT '[]',
    permissions      TEXT NOT NULL DEFAULT '[]',
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ssh_executions (
    id            TEXT PRIMARY KEY,
    host_id       TEXT NOT NULL,
    workspace_id  TEXT NOT NULL,
    command       TEXT NOT NULL,
    exit_code     INTEGER,
    duration_ms   INTEGER NOT NULL DEFAULT 0,
    success       INTEGER NOT NULL DEFAULT 0,
    error         TEXT,
    stdout_tail   TEXT NOT NULL DEFAULT '',
    stderr_tail   TEXT NOT NULL DEFAULT '',
    created_at    TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ssh_executions_host ON ssh_executions (host_id, created_at);
