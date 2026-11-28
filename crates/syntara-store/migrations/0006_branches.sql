CREATE TABLE IF NOT EXISTS branches (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    parent_branch_id TEXT,
    fork_message_id TEXT,
    archived INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
ALTER TABLE messages ADD COLUMN branch_id TEXT;
ALTER TABLE conversations ADD COLUMN active_branch_id TEXT;
INSERT OR IGNORE INTO branches (id, conversation_id, parent_branch_id, fork_message_id, archived, created_at, updated_at)
SELECT 'initial-' || id, id, NULL, NULL, 0, created_at, updated_at FROM conversations;
UPDATE messages SET branch_id = (SELECT id FROM branches WHERE conversation_id = messages.conversation_id AND parent_branch_id IS NULL LIMIT 1) WHERE branch_id IS NULL;
UPDATE conversations SET active_branch_id = (SELECT id FROM branches WHERE conversation_id = conversations.id AND parent_branch_id IS NULL LIMIT 1) WHERE active_branch_id IS NULL;
CREATE INDEX IF NOT EXISTS idx_branches_conversation ON branches(conversation_id, created_at);
CREATE INDEX IF NOT EXISTS idx_messages_branch ON messages(branch_id, created_at);
