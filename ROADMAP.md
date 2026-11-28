# ROADMAP

## 0.1.0 — Foundation (current)

- Rust workspace, SQLite, API, CLI, desktop shell, Studio.
- Agents, providers, router, tools, missions, workflows, approvals, Vault,
  audit, memory, knowledge, scheduler, files, PTY terminal.
- Security tests and API integration tests.

## 0.2.0 — Browser (shipped)

- Chromium CDP driver: launch, navigate, DOM/text observation, click/type, JS
  evaluation, screenshot, close.
- Browser Studio and authenticated screenshot endpoint.
- Browser tools for agents, approval-gated at external-communication risk.

## 0.3.0 — Computer (shipped)

- Isolated Xvfb + Openbox + Chromium desktop.
- Screenshot, click, type, key and close through xdotool.
- Computer Studio and authenticated API.
- Approval-gated computer tools for agents.

## 0.4.0 — Container & remote computer

- Docker/Podman sessions, remote SSH, host (off by default).
- Observation stream with redaction and backpressure.
- E2E scenario 8 on an isolated session.

## 0.5.0 — Connectors (shipped)

- OAuth 2.0 + PKCE, refresh/revoke, Vault-held tokens, scope display.
- Gmail, Google Calendar, GitHub, Slack, Notion, generic HTTP connector.
- MCP client over stdio/SSE, tools marked external-untrusted, server mode.
- SSRF/DNS tests per connector.

## 0.8.0 — Teams & collaboration

- Inter-agent mailbox with explicit grants and audit.
- Team templates: research, dev, marketing, admin, analysis, finance, support,
  documents, automation.
- Mission cancellation and retry policies across parallel batches.
- Mission resume after process kill, idempotence tests.

## 0.10.0 — Extensions (plugins shipped, marketplace pending)

- Signed plugin manifest, permission scopes, isolated process host.
- Skills, SDK templates, local marketplace index.
- Import/export of agents, teams and workflows.

## 1.0.0 — Distribution

- `.deb`, `.rpm`, Arch package, AppImage, portable tarball.
- GitHub Actions matrix, reproducible releases, checksums.
- Auto-update with signature verification and rollback.
- Windows/macOS builds.

## 1.0.0 — Production

- Threat model review, external security audit.
- Backup/restore with integrity checks.
- Prometheus/OTLP metrics, log rotation.
- Accessibility audit, complete FR/EN translation.
- 10/10 acceptance scenarios verified.
