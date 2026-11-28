PRAGMA foreign_keys = OFF;
CREATE TABLE attachments_shared (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    message_id TEXT,
    original_name TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    storage_name TEXT NOT NULL,
    extracted_text TEXT,
    extraction_status TEXT NOT NULL,
    created_at TEXT NOT NULL
);
INSERT INTO attachments_shared SELECT id, workspace_id, conversation_id, message_id, original_name, media_type, size, sha256, storage_name, extracted_text, extraction_status, created_at FROM attachments;
DROP TABLE attachments;
ALTER TABLE attachments_shared RENAME TO attachments;
CREATE INDEX IF NOT EXISTS idx_attachments_conversation ON attachments(conversation_id, created_at);
CREATE INDEX IF NOT EXISTS idx_attachments_message ON attachments(message_id);
CREATE INDEX IF NOT EXISTS idx_attachments_storage ON attachments(storage_name);
PRAGMA foreign_keys = ON;
