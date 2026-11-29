# IMPLEMENTATION MATRIX

Legend: NOT_STARTED · DESIGNED · IMPLEMENTING · IMPLEMENTED · INTEGRATED ·
TESTED · VERIFIED · BLOCKED.

| # | Capability | State | Notes / evidence |
|---|---|---|---|
| 1 | Persistent agents | INTEGRATED/TESTED | CRUD, status, tools, versions; API test |
| 2 | Agent Builder | INTEGRATED | Studio form, tools, model, limits |
| 3 | Multi-agent teams | PARTIAL | team CRUD + mission membership; no inter-agent channel |
| 4 | Orchestrator | IMPLEMENTED | LLM planner, validated DAG, modes affect prompt/budget |
| 5 | Mission task graph | INTEGRATED | persistence, resume, idempotence flags, cycle detection |
| 6 | Parallel task execution | INTEGRATED/TESTED | bounded batches via `join_all`, max 8; mock-provider 3×0.9 s mission completed in 970 ms |
| 7 | Providers | INTEGRATED | OpenAI-compatible + Anthropic; registry/router |
| 8 | Streaming | INTEGRATED | SSE provider stream → SSE Studio |
| 9 | Model router | TESTED | capability/cost/local selection, failures |
| 10 | Agent CLI drivers | DESIGNED | contracts separated; no CLI driver shipped |
| 11 | Computer Use | INTEGRATED/TESTED (local) | isolated Xvfb desktop: screenshot, click, type, key, close; container/remote/host not shipped |
| 12 | Terminal | INTEGRATED/TESTED | real PTY via portable-pty + WebSocket; persistent sessions with replay ring, tabs, splits, palette, agent console, system monitor, Git/Cargo dock, artifacts and command→workflow; CDP + integration tests |
| 13 | File explorer | TESTED | confined roots, traversal/symlink/sensitive checks |
| 14 | Browser automation | INTEGRATED/TESTED | Chromium CDP: launch, navigate, observe, click, type, JS eval, screenshot, close; live test |
| 15 | Workflow engine | TESTED | DAG, branches, HTTP/files/LLM/agent/approval nodes, `shell_command` executed through `shell.exec` |
| 16 | Workflow canvas | INTEGRATED | drag nodes, add links, config, save, run |
| 17 | AI workflow generation | IMPLEMENTED | JSON schema, validation, always Draft |
| 18 | Connectors (OAuth) | INTEGRATED/TESTED | authorization URL, S256 PKCE, one-time state, callback, token exchange, refresh, Vault storage |
| 19 | HTTP tool | TESTED | SSRF filter, pinned DNS, no redirects |
| 20 | MCP | INTEGRATED/TESTED | client + read-only stdio server (`vexelyn mcp serve`), initialize, tools/list, tools/call; mock/CLI tests |
| 21 | Plugins/marketplace | NOT_STARTED | capability false; no downloaded code executed |
| 22 | Memory | TESTED | 8 kinds, trust levels, provenance, FTS5 |
| 23 | Knowledge | INTEGRATED | text/MD/JSON/CSV/HTML ingestion, chunking, FTS5 |
| 24 | Vault | TESTED | XChaCha20-Poly1305 + Argon2id, auto-lock, audit |
| 25 | Policy engine | TESTED | deterministic, risk-based, builtin protections |
| 26 | Approvals | TESTED/INTEGRATED | fingerprint, TTL, one-use, resume |
| 27 | Audit | TESTED | SHA-256 chain + verify endpoint |
| 28 | Scheduler | INTEGRATED | cron/once/interval, timezone, persistence |
| 29 | Notifications | PARTIAL | local center + SSE; no external channels |
| 30 | Resource manager | PARTIAL | snapshot schema/endpoint; no admission control |
| 31 | Desktop shell | IMPLEMENTED | Rust binary, Chromium --app, server supervision |
| 32 | API | INTEGRATED | REST + SSE + WS + OpenAPI subset |
| 33 | CLI | INTEGRATED | start/stop/status/doctor/agents/missions/workflows/... |
| 34 | Auth | TESTED | Bearer, HttpOnly cookie, Host/Origin checks |
| 35 | Backup | INTEGRATED/TESTED | manual + automatic backups with retention, read-only integrity check |
| 36 | Restore | INTEGRATED/TESTED | `vexelyn restore --yes`, pre-restore safety backup, atomic replace, service restart, health check |
| 37 | Packaging | IMPLEMENTED | user install script + .desktop + systemd; .deb and portable tarball per release |
| 38 | Tests | 87 | unit + API integration; 4 live browser/computer/container/remote tests ignored by default |
| 39 | Docs | INTEGRATED | architecture, audits, API, security, status |
| 40 | E2E scenarios 1–10 | PARTIAL | see ACCEPTANCE_MATRIX.md |
