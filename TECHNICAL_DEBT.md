# TECHNICAL DEBT

Documented debt is intentional scope, not hidden defects. Each item has a
concrete exit condition.

| ID | Debt | Impact | Exit condition |
|---|---|---|---|
| TD-01 | Mission batches fail fast and lack retry/rollback | a failed parallel task fails the mission; no compensation | per-task retry policy and compensation/rollback |
| TD-02 | Workflow `state` is stored as JSON in `workflow_runs.state` | schema is flexible but not queryable | normalize run state into typed columns when replay requirements stabilize |
| TD-03 | `list_events_since` performs one payload query per row | O(n) queries on large histories | join payload in the main SELECT (the column is already in `events`) |
| TD-04 | Native tools are registered globally, grants are per-agent | risk of future grant drift | tool catalog per workspace + explicit capability descriptors |
| TD-05 | Anthropic is non-streaming | UX difference | implement Messages SSE parser and capability flag |
| TD-06 | Browser/Computer connectors absent | core spec gap | CDP driver + session sandbox with tests |
| TD-07 | OAuth connectors absent | core spec gap | PKCE + Vault tokens + per-connector contract tests |
| TD-08 | MCP, plugins, marketplace absent | extensibility gap | JSON-RPC client, manifest signature, isolated process host |
| TD-09 | Teams have no communication protocol | teams are organizational only | typed mailbox/event channel with per-member grants |
| TD-10 | SSE progress frames can be dropped under backpressure | UI may miss a delta | sequence + client replay; never drop audit events |
| TD-11 | Desktop shell uses Chromium `--app` | no native Chromium embedding | evaluate wry/WebKitGTK or eframe shell without duplicating services |
| TD-12 | SQLite backup uses `VACUUM INTO` but restore is manual | recovery friction | `vexelyn restore` with integrity check and explicit confirmation |
| TD-13 | Provider cost tables are user-supplied/zero | usage cost may be unknown | signed model catalog with prices and currency |
| TD-14 | HTTP SSRF pinning selects the first resolved address | multi-homed providers can fail | happy-eyeballs with per-address validation and retry |
| TD-15 | No `cargo-deny` config/CI yet | licence drift risk | add `deny.toml` + CI job |
| TD-16 | Test count is modest relative to spec | regression risk | grow integration/E2E suites per phase |
| TD-17 | Audit records workflow run events only partially | forensic gap | audit every run start/step/decision/completion |
| TD-18 | Terminal UI is a minimal ANSI renderer | not a full emulator | integrate a licensed terminal emulator or improve parser |
| TD-19 | File UI is text-only | binary workflows missing | upload/download with content-type limits and audit |
| TD-20 | `notifications` has no external channel | limited reach | email/webhook/Telegram adapters with opt-in |
