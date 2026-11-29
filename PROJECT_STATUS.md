# PROJECT STATUS

**Product:** VEXELYN  
**Version:** 0.41.2 (branch `feat/terminal-command-center`: Terminal Command Center, unreleased)  
**Date:** 2026-11-29  
**Repository:** `https://github.com/arbigenix/vexelyn`  
**Platform validated:** Debian GNU/Linux 13, x86_64, Wayland session

This file is the factual status. A feature is not listed as done because code
exists somewhere: it must be wired to the API/Studio and covered by a test.

## Implemented and tested

| Area | State | Evidence |
|---|---|---|
| Domain types, IDs, state machines, DAG validation | TESTED | `cargo test -p vexelyn-domain` |
| SQLite schema + migrations | TESTED | store tests create a real DB from migrations |
| Agents CRUD + versions | INTEGRATED/TESTED | API integration test |
| Conversations + messages | INTEGRATED | API + Studio assistant |
| Provider registry + OpenAI-compatible client + Anthropic | IMPLEMENTED | mock-free code, router tests; live provider requires user key |
| Model router | TESTED | fallback/default model tests |
| Tool registry, path confinement, SSRF filter | TESTED | unit tests + API file test |
| Policy engine | TESTED | host deny, balanced mode, tool grants |
| Approvals + fingerprint | TESTED | domain + store lifecycle; API endpoints |
| Vault encryption | TESTED | Argon2id + XChaCha20 round-trip, ciphertext check |
| Audit hash chain | TESTED | tamper detection test |
| Missions/planner/executor | INTEGRATED/TESTED | validated DAG, bounded batches, task provenance, budgets, approval pause/resume, ledger verification, fail-closed recovery |
| Mission crash recovery | TESTED | interrupted execution becomes `uncertain`; automatic replay is refused |
| Chat → Mission | INTEGRATED/TESTED | Studio mode creates and plans a mission |
| Agent delegation | INTEGRATED/TESTED | supervisor delegates to a worker with a separate execution |
| Workflow approval/scheduler | INTEGRATED/TESTED | agent node, approval resume and a due schedule firing a workflow |
| Memory workspace isolation | TESTED | FTS and fallback queries filter by workspace |
| Workflow DAG engine | TESTED/INTEGRATED | agent node, approval pause/resume and scheduler tests |
| Workflow Studio canvas | INTEGRATED | visual editor in Studio, save/run; mission graph CDP test |
| Scheduler | TESTED | cron/interval/once unit tests + workflow fire test |
| Memory + FTS5 | TESTED | search test |
| Knowledge ingestion + FTS5 | INTEGRATED | API endpoints |
| SSE events | INTEGRATED | server stream + Studio listener |
| API auth (Bearer + HttpOnly cookie, Host/Origin checks) | TESTED | API auth test |
| CLI | INTEGRATED | built; commands hit the same API |
| Files explorer | TESTED | API confinement test + Studio |
| Terminal | INTEGRATED/TESTED | real PTY over WebSocket; persistent sessions, replay ring, tabs, splits, palette; CDP `terminal_cdp.mjs` + `terminal_command_center_cdp.mjs`; `terminal_command_center` suite |
| System monitor | INTEGRATED/TESTED | `/proc` CPU/memory/load, `statvfs` disks, network rates, thermal/hwmon, NVIDIA `nvidia-smi` (explicit unavailable state), processes + owner-bound signals with audit; 6 integration tests |
| Developer integration | INTEGRATED/TESTED | Git status/diff/log/branches + guarded stage/commit/stash, Cargo check/build/test/fmt/clippy/doc jobs with streamed output and diagnostics; 6 integration tests |
| Terminal assistant | INTEGRATED/TESTED | dedicated tool-less `Terminal Assistant` agent through AgentRuntime, five modes, deterministic risk analyser; provider-less request returns 503 with a hint; E2E with a local mock provider |
| Terminal history | INTEGRATED/TESTED | persisted sessions/commands (secrets masked), command search, live and closed-session replay |
| Terminal artifacts | INTEGRATED/TESTED | files written by successful `fs.write` calls, provenance, SHA-256, preview/download, confinement; `artifacts` suite + agent→artifact E2E |
| Terminal workflows | INTEGRATED/TESTED | commands → draft workflow with `shell_command` nodes executed by the workflow engine, one approval per sensitive step; E2E test with real `printf` output |
| Terminal mission launcher | INTEGRATED | objective/agent/mode/budget → real planner; explicit refusal when no agent or provider exists |
| Phase S central scenario | TESTED (mock provider) | `terminal_phase_s_e2e`: demo Rust project, Git, Cargo, 3-task mission, approvals, report artifact, PTY isolation |
| Browser (Chromium/CDP) | INTEGRATED/TESTED | real Chromium launched, navigate/observe/click/type/screenshot API and Studio; live test |
| Computer (Xvfb desktop) | INTEGRATED/TESTED | local, bubblewrap container, opt-in host, remote SSH via Xvfb; screenshot/click/type/close |
| MCP client | INTEGRATED/TESTED | stdio/HTTP JSON-RPC, initialize, tools/list, tools/call, mock-server test |
| MCP server mode | INTEGRATED | `vexelyn mcp serve` read-only stdio server exposing meta/agents/missions/workflows/approvals/memory/usage |
| Backup & restore | INTEGRATED/TESTED | manual/automatic backups, retention, integrity validation, pre-restore safety copy, atomic replace, health check |
| Connectors | INTEGRATED/TESTED | explicit HTTP registry, Vault auth, SSRF-safe request/test, OAuth 2.0/PKCE callback, token refresh; mock OAuth test |
| Plugins | INTEGRATED/TESTED | manifest, checksum, Ed25519, trusted/revoked keys, revoked artifacts, bubblewrap sandbox |
| Marketplace | INTEGRATED/TESTED | local + remote catalogue, mandatory Ed25519 catalog header, SHA-256 archive check, bounded extraction, plugin trust |
| Installer / desktop entry / systemd unit | VERIFIED | installed to `~/.local`, service active, `.deb` and tarball release assets |

## Partial

| Area | What is partial |
|---|---|
| Mission execution | Bounded parallel batches up to `max_parallel` (8 max). A failed task fails the mission; automatic retry/rollback is not implemented. |
| Model routing | No embeddings, cost catalog is user-supplied, circuit breaker is simple (3 failures / 60 s). |
| Anthropic | Non-streaming only; streaming capability is declared false. |
| Planner | Depends entirely on a configured provider. No deterministic planner fallback is presented as AI. |
| Workflow AI generation | Draft only; validation happens, but complex prompts may produce invalid graphs and fail explicitly. |
| Terminal | Real PTY with xterm.js rendering. Sessions persist while detached, but a server restart ends them (the buffer is still replayable). No tmux-style reattach after backend restart. |
| Files | Text files only in the preview; binary upload/download is not exposed. |
| Teams | CRUD, mailbox, inbox injection with 12k budget before each step/resume, team-restricted messaging, live event. |
| Providers | Catalog UI and capabilities; live testing requires user credentials. No AWS Bedrock/Vertex SDK integration yet. |
| Scheduler | Mission templates supported through payload; no missed-run backfill UI. |
| Notifications | Local center + channels, queue, per-channel retry, bulk replay, archive/dead-letter |

## Not available in v0.40.0

- Computer remote SSH requires passwordless SSH, known_hosts and remote Xvfb/Openbox/Chromium/xdotool/ImageMagick; container is bubblewrap Chromium, not a full VM.
- Persistent browser/computer profiles and per-agent ownership.
- Native Gmail/Calendar/Slack/Notion action schemas beyond generic HTTP.
- Per-provider OAuth presets (each provider still needs its client ID/secret).
- MCP resources/prompts and mutating MCP tools (server is read-only).
- Signed marketplace revocation revocation index and expiry.
- Voice.
- Automatic rollback of failed mission batches.
- Terminal semantic search: history is textual (LIKE), no embeddings.
- GPU metrics beyond NVIDIA `nvidia-smi` (AMD/Intel utilisation).
- Windows/macOS builds and native desktop UI.

These are advertised as unavailable in the Studio and in
`IMPLEMENTATION_MATRIX.md`. No empty module is presented as operational.

## Reproductibility

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

Test count is reported in `CHANGELOG.md` and the final delivery report after the
last run. Current suite: 177 tests (173 run by default, 4 live browser/computer/container/remote tests ignored in CI).

## Known operational constraints

- No AI provider is bundled. Configure Ollama or an API endpoint.
- The browser runs a host Chromium process with a dedicated profile; it is not
  a container-isolated desktop.
- Computer container mode wraps Chromium in bubblewrap but keeps Xvfb/Openbox
  and input tools local; it is not a full Docker/VM boundary. Remote and host
  desktop modes remain unavailable.
- A provider key requires an initialized/unlocked Vault.
- The Studio is served by the Rust server; it is not a standalone static site.
- The desktop shell opens Chromium in `--app` mode; if Chromium is absent it
  falls back to the default browser. It does not impose Electron.
