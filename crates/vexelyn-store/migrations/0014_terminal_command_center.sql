CREATE TABLE IF NOT EXISTS terminal_sessions (
    id            TEXT PRIMARY KEY,
    workspace_id  TEXT NOT NULL,
    title         TEXT NOT NULL,
    shell         TEXT NOT NULL,
    cwd           TEXT NOT NULL,
    cols          INTEGER NOT NULL,
    rows          INTEGER NOT NULL,
    status        TEXT NOT NULL DEFAULT 'open',
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    closed_at     TEXT
);

CREATE INDEX IF NOT EXISTS idx_terminal_sessions_workspace
    ON terminal_sessions (workspace_id, created_at DESC);

CREATE TABLE IF NOT EXISTS terminal_commands (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL,
    command     TEXT NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_terminal_commands_session
    ON terminal_commands (session_id, created_at DESC);

CREATE TABLE IF NOT EXISTS terminal_recordings (
    session_id  TEXT PRIMARY KEY,
    bytes       BLOB NOT NULL,
    size        INTEGER NOT NULL,
    updated_at  TEXT NOT NULL
);
