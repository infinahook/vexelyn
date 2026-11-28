# SYNTARA — Delivery Report

## v0.38.0 production-hardening branch (unreleased)

Branch: `feat/v0.38-production-hardening`  
Base: v0.37.0 (`41787ed`)  
Status: v0.38.2 installed. v0.39.2 local branch adds durable attachment rows/files, authenticated download/delete/list APIs and conversation cleanup. PDF extraction, multimodal history re-injection, message editing/regeneration/deletion, cancellation and browser E2E remain pending.

Changes in this branch:

- plugin sandbox `--clearenv` and `--cap-drop ALL`;
- remote SSH `StrictHostKeyChecking=yes` (unknown hosts fail);
- Computer API action audit events without logging typed text/coordinates;
- bounded provider retry (3 attempts, non-streaming);
- authenticated `/api/v1/metrics`;
- audit, architecture, security, validation and provider documentation;
- 86 default tests / 90 total, clippy clean, release build clean;
- `.deb`, RPM, AppImage and tarball built under `dist/` but not published.

Known gaps remain: real SSH host validation, real Telegram/SMTP/provider
validation, seccomp/VM plugin isolation, automatic mission rollback, public
marketplace index, native desktop UI, macOS/Windows packages, Studio E2E tests.

---

Date: 2026-11-28
Version: 0.37.0
Repository: https://github.com/arbigenix/syntara
Release: https://github.com/arbigenix/syntara/releases/tag/v0.37.0
Commit at release: `41787ed`

This report records what was actually built, run, and verified on the delivery
machine. It is deliberately explicit about what is partial or absent.

## Delivered

- Rust workspace: domain, SQLite store, trust/policy/audit/Vault, runtime,
  automation, world, MCP, connectors, plugins, notifications, API, CLI, server,
  desktop shell.
- Local HTTP API on `127.0.0.1:8787`, token + HttpOnly cookie auth, Host/Origin
  checks, request limits.
- Agents, providers, model router, conversations, teams, missions with bounded
  parallel task batches, workflows, scheduler, executions, memory, knowledge,
  usage and SSE events.
- PolicyEngine, one-use approvals bound to action fingerprints, hash-chained
  audit, Vault XChaCha20-Poly1305 + Argon2id.
- Files, PTY terminal, Chromium CDP browser, local Xvfb desktop, bubblewrap
  Chromium container, opt-in host display and SSH remote computer modes.
- MCP client (stdio/HTTP), MCP read-only server (`syntara mcp serve`), connector
  registry with Vault auth and OAuth 2.0/PKCE, plugin installer with Ed25519
  signatures, trusted/revoked keys, artifact revocation, bubblewrap sandbox and
  local/remote signed marketplace.
- Local + external notifications (webhook, Telegram, SMTP), persistent queue,
  retry policy, bulk replay, dead-letter archive.
- Automatic SQLite backups with retention, integrity check, pre-restore safety
  copy, atomic restore, service restart and health check.
- CLI, Studio (web UI), Chromium desktop shell, `.deb`, RPM, AppImage and
  tarball.

## Verified on the delivery machine

- Installed `syntara 0.37.0`; systemd user service active at
  `http://127.0.0.1:8787`.
- 83 tests run by default, all passing; 4 live tests are ignored by default
  (browser, local Xvfb, container, remote fake-SSH).
- `cargo fmt --check` and `cargo clippy --workspace --all-targets
  --all-features -- -D warnings` pass.
- GitHub Actions CI passes on the release commit.
- Browser live test: Chromium/CDP screenshot of `example.com`.
- Computer live tests: local Xvfb and bubblewrap container screenshots.
- Remote computer test: fake-SSH end-to-end launch/screenshot/action/close.
- Connectors: real GitHub API test and `/zen` request.
- OAuth: mock PKCE token/resource servers; token storage and refresh.
- MCP: mock stdio server and CLI `mcp serve` end-to-end.
- Plugins: signed `hello`, bubblewrap network isolation test, revoked key and
  artifact refusal, local/remote marketplace install.
- Notifications: mock webhook 500→200 retry, SMTP mock delivery, archive.
- Backups: manual and automatic creation, retention pruning, real restore with
  service stop/restart and health check.
- Packages built and inspected: `syntara_0.37.0_amd64.deb`,
  `syntara-0.37.0-linux-x86_64.tar.gz`, `syntara-0.37.0-1.x86_64.rpm`,
  `syntara-0.37.0-x86_64.AppImage`, `SHA256SUMS`.

## Partial / not delivered

- Application desktop: `syntara-desktop` is a Chromium `--app` shell, not a
  native egui/Qt UI.
- Marketplace: local/remote signed catalogues exist, but there is no public
  marketplace service, signed index, expiry or revocation propagation daemon.
- Plugins: bubblewrap is the isolation boundary; no seccomp/VM, no per-plugin
  network/filesystem ACL beyond declared permissions.
- Remote computer: verified with a fake SSH runner, not a real remote host.
- Host computer: verified against a dedicated Xvfb display, not a physical
  desktop session.
- Notifications: SMTP tested with a local mock only; Telegram not tested with a
  real bot.
- No macOS or Windows packages; no RPM install into a chroot (host chroot
  permission denied); AppImage GUI not launched headless.
- Agent inbox: team ACL is flat; no per-topic/direction rules; budget is fixed.
- No Windows/macOS CI matrix.

## Reproduction

```bash
git clone https://github.com/arbigenix/syntara.git
cd syntara
./scripts/install.sh
syntara doctor
syntara status
cargo test --workspace
```

Release assets:

```text
syntara_0.37.0_amd64.deb
syntara-0.37.0-linux-x86_64.tar.gz
syntara-0.37.0-1.x86_64.rpm
syntara-0.37.0-x86_64.AppImage
SHA256SUMS
```

## Security notes

- Never commit Vault secrets or API tokens.
- API tokens are generated with 0600 permissions; Vault secrets are encrypted.
- Plugin signatures prove the publisher key; the sandbox limits execution. Both
  are required for remote marketplace installs.
- Host/remote computer modes are high-risk and opt-in; host is disabled by
  default.
