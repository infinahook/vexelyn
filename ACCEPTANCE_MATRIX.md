# ACCEPTANCE MATRIX

The ten scenarios from the specification are tracked here. A scenario is only
`VERIFIED` when it was actually run end to end against the installed build.

| # | Scenario | State | What was actually validated | Gap |
|---|---|---|---|---|
| 1 | First start | PARTIAL | server boots, workspace/token created, provider CRUD, agent creation, error path without provider | live model answer requires user key |
| 2 | Multi-agent | VERIFIED (mock provider) | 3 agents, planner DAG, three independent tasks executed in parallel in 970 ms, merged report | no inter-agent conversation channel; live model requires user provider |
| 3 | Computer Use | VERIFIED (local) | isolated Xvfb desktop: launch, screenshot, click, type, key, close; API and Studio | container/remote/host modes not shipped |
| 4 | Approval | PARTIAL | policy, fingerprint, approve/reject API, workflow pause/resume code | not yet exercised with a real external side effect |
| 5 | Workflow | VERIFIED (manual/API) | created a 2-node DAG, ran it, output persisted | UI canvas run verified visually |
| 6 | Memory | PARTIAL | create/search/delete API; restart persistence via SQLite | not yet automated E2E across restart |
| 7 | Connector | VERIFIED (mock OAuth) | GitHub API test, `/zen` request, OAuth authorization URL, S256 PKCE, callback token exchange, Bearer use and refresh path | no real provider client credentials |
| 8 | Recovery | PARTIAL | interrupted mission/task recovery marks non-idempotent tasks uncertain; backup/restore verified with service stop/restart | not yet a killed in-flight mission |
| 9 | Security | PARTIAL | auth, path traversal, SSRF classification, vault ciphertext, audit tamper, approval drift, plugin manifest escape/checksum | plugin process is isolated but not hard-sandboxed; no browser injection test |
| 10 | Installation | VERIFIED (user-local) | installer script, desktop entry, systemd user unit, installed binaries, service active, Studio loaded, `vexelyn doctor` green; .deb built and extract-checked | .deb not installed system-wide (user-local chosen to avoid root) |

## Terminal Command Center (branch `feat/terminal-command-center`)

| Check | State | Evidence | Gap |
|---|---|---|---|
| Real PTY, Unicode, ANSI, Ctrl+C, resize, detach/reattach | VERIFIED (headless Chromium) | `terminal_supports_pty_unicode_ansi_resize_and_cleanup` + updated `web/test/terminal_cdp.mjs` | live GUI session not re-checked by hand |
| Multi-session tabs + split panes | VERIFIED (headless Chromium) | `terminal_command_center_ui_via_chromium_cdp` | max 2 panes per tab (no nested layouts) |
| Agent console shows real output, never the user PTY | VERIFIED | `terminal_activity_console_shows_real_agent_execution` (mock provider execution, no leak) | live provider not configured here |
| Persisted history, secret masking, replay of closed sessions | VERIFIED (Rust integration) | `terminal_session_lifecycle_replay_and_history`, `terminal_history_masks_secrets_before_persisting` | no embeddings search |
| System monitor with real data | VERIFIED locally | CDP asserts CPU/load percentages; 6 integration tests; GTX 1660 Ti observed | AMD/Intel GPU metrics absent |
| Git + Cargo | VERIFIED locally | 6 integration tests with a temp repo; real `cargo fmt --check` job through HTTP | no push/remote operations by design |
| Artifacts | VERIFIED | agent→artifact E2E: mock provider emits `fs.write`, no file before approval, real file after, ledger + inventory agree; 2 artifact tests | no artifact deletion/compare UI |
| Terminal → workflow | VERIFIED | commands become a draft workflow, run pauses per shell step for approval, resumes and produces real `printf` output | no visual editor shortcut from the terminal (opens Workflows page) |
| Mission launcher from terminal | PARTIAL | form → real planner with explicit validation (no agent → message, no provider → provider error) | no planner-driven mission run because no provider/agent is configured here |
| Terminal assistant | VERIFIED (mock provider) | deterministic risk analyser; provider-less request returns 503 with a hint; with a local mock provider the answer goes through AgentRuntime and a persisted execution | no real model credentials on this machine |
| Phase S central mission scenario | VERIFIED (mock provider) | real Rust demo project: planner → 3 tasks → git.status → cargo test (real failure output) → approval per sensitive step → MISSION_REPORT.md artifact with provenance → terminal consultation; agent commands absent from the user PTY | no real model credentials; UI dock render of this exact mission not driven by CDP (routes verified in Rust) |

## Minimum acceptance for this release

- `cargo test --workspace` green.
- `cargo build --workspace --release` green.
- `vexelyn start`, Studio loads, agent CRUD works, workflow runs.
- No feature advertised as available if its API returns `unsupported`.
- Data survives a server restart.
