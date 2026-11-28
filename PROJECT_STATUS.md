# PROJECT STATUS

**Product:** SYNTARA  
**Version:** 0.15.0  
**Date:** 2026-11-27  
**Repository:** `https://github.com/arbigenix/syntara`  
**Platform validated:** Debian GNU/Linux 13, x86_64, Wayland session

This file is the factual status. A feature is not listed as done because code
exists somewhere: it must be wired to the API/Studio and covered by a test.

## Implemented and tested

| Area | State | Evidence |
|---|---|---|
| Domain types, IDs, state machines, DAG validation | TESTED | `cargo test -p syntara-domain` |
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
| Missions/planner/executor | INTEGRATED/TESTED | validated DAG, bounded parallel ready batches, approval pause; mock-provider parallel mission completed in 970 ms for three 0.9 s tasks |
| Workflow DAG engine | TESTED/INTEGRATED | API test runs a real workflow |
| Workflow Studio canvas | INTEGRATED | visual editor in Studio, save/run |
| Scheduler | TESTED | cron/interval/once unit tests |
| Memory + FTS5 | TESTED | search test |
| Knowledge ingestion + FTS5 | INTEGRATED | API endpoints |
| SSE events | INTEGRATED | server stream + Studio listener |
| API auth (Bearer + HttpOnly cookie, Host/Origin checks) | TESTED | API auth test |
| CLI | INTEGRATED | built; commands hit the same API |
| Files explorer | TESTED | API confinement test + Studio |
| Terminal | INTEGRATED | real PTY over WebSocket, manually verified |
| Browser (Chromium/CDP) | INTEGRATED/TESTED | real Chromium launched, navigate/observe/click/type/screenshot API and Studio; live test |
| Computer (Xvfb desktop) | INTEGRATED/TESTED | local Xvfb + Openbox + Chromium; container mode wraps Chromium in bubblewrap; screenshot/click/type/close; live tests |
| MCP client | INTEGRATED/TESTED | stdio/HTTP JSON-RPC, initialize, tools/list, tools/call, mock-server test |
| MCP server mode | INTEGRATED | `syntara mcp serve` read-only stdio server exposing meta/agents/missions/workflows/approvals/memory/usage |
| Backup & restore | INTEGRATED/TESTED | `syntara backup`, read-only integrity validation, pre-restore safety copy, atomic replace, service restart and health check |
| Connectors | INTEGRATED/TESTED | explicit HTTP registry, Vault auth, SSRF-safe request/test, OAuth 2.0/PKCE callback, token refresh; mock OAuth test |
| Plugins | INTEGRATED/TESTED | local manifest, checksum, copied files, Ed25519 signatures + trusted keys, bubblewrap sandbox, MCP stdio, enable/start/call |
| Marketplace | PARTIAL | local signed catalogue, typed entry validation, install via PluginManager; no remote distribution |
| Installer / desktop entry / systemd unit | VERIFIED | installed to `~/.local`, service active, `.deb` and tarball release assets |

## Partial

| Area | What is partial |
|---|---|
| Mission execution | Bounded parallel batches up to `max_parallel` (8 max). A failed task fails the mission; automatic retry/rollback is not implemented. |
| Model routing | No embeddings, cost catalog is user-supplied, circuit breaker is simple (3 failures / 60 s). |
| Anthropic | Non-streaming only; streaming capability is declared false. |
| Planner | Depends entirely on a configured provider. No deterministic planner fallback is presented as AI. |
| Workflow AI generation | Draft only; validation happens, but complex prompts may produce invalid graphs and fail explicitly. |
| Terminal | Real PTY, minimal ANSI rendering (not a full terminal emulator). One session per WebSocket. |
| Files | Text files only in the preview; binary upload/download is not exposed. |
| Teams | CRUD and mission membership; inter-agent communication protocol is not implemented. |
| Providers | Catalog UI and capabilities; live testing requires user credentials. No AWS Bedrock/Vertex SDK integration yet. |
| Scheduler | Mission templates supported through payload; no missed-run backfill UI. |
| Notifications | Local center + external webhook/Telegram channels, async dispatch, Vault tokens, test action; email SMTP not implemented. |

## Not available in v0.4.0

- Computer remote/host modes (host stays disabled by default); container is bubblewrap Chromium, not a full VM.
- Persistent browser/computer profiles and per-agent ownership.
- Native Gmail/Calendar/Slack/Notion action schemas beyond generic HTTP.
- Per-provider OAuth presets (each provider still needs its client ID/secret).
- MCP resources/prompts and mutating MCP tools (server is read-only).
- Remote marketplace distribution and plugin revocation lists (local signed catalogue is implemented).
- Voice.
- Bounded parallel mission scheduler and automatic rollback.
- AppImage/RPM packages and Windows/macOS builds.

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
last run. Current suite: 73 tests (70 run by default, 3 live browser/computer/container tests ignored in CI).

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
