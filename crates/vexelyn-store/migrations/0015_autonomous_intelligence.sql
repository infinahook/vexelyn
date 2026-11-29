CREATE TABLE IF NOT EXISTS mission_goals (
    mission_id   TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    spec         TEXT NOT NULL,
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mission_plans (
    id                 TEXT PRIMARY KEY,
    mission_id         TEXT NOT NULL,
    version            INTEGER NOT NULL,
    plan               TEXT NOT NULL,
    rationale          TEXT NOT NULL,
    estimated_tokens   INTEGER NOT NULL DEFAULT 0,
    estimated_cost_usd REAL NOT NULL DEFAULT 0,
    source             TEXT NOT NULL,
    created_at         TEXT NOT NULL,
    UNIQUE (mission_id, version)
);

CREATE INDEX IF NOT EXISTS idx_mission_plans_mission
    ON mission_plans (mission_id, version);

CREATE TABLE IF NOT EXISTS mission_verifications (
    id          TEXT PRIMARY KEY,
    mission_id  TEXT NOT NULL,
    task_id     TEXT,
    state       TEXT NOT NULL,
    reason      TEXT NOT NULL,
    evidence    TEXT NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mission_verifications_mission
    ON mission_verifications (mission_id, created_at);

CREATE TABLE IF NOT EXISTS mission_repairs (
    id          TEXT PRIMARY KEY,
    mission_id  TEXT NOT NULL,
    task_id     TEXT NOT NULL,
    attempt     INTEGER NOT NULL,
    strategy    TEXT NOT NULL,
    error       TEXT NOT NULL,
    outcome     TEXT,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mission_repairs_mission
    ON mission_repairs (mission_id, created_at);
