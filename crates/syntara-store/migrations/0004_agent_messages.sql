CREATE TABLE IF NOT EXISTS agent_messages (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    from_agent_id TEXT NOT NULL,
    to_agent_id TEXT NOT NULL,
    mission_id TEXT,
    body TEXT NOT NULL,
    read INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_agent_messages_inbox ON agent_messages(to_agent_id, read, created_at);
