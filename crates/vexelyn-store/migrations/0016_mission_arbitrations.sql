CREATE TABLE IF NOT EXISTS mission_arbitrations (
    id          TEXT PRIMARY KEY,
    mission_id  TEXT NOT NULL,
    task_a      TEXT NOT NULL,
    task_b      TEXT NOT NULL,
    decision    TEXT NOT NULL,
    rationale   TEXT NOT NULL,
    evidence    TEXT NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mission_arbitrations_mission
    ON mission_arbitrations (mission_id, created_at);
