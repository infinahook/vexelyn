# VEXELYN

**Local-first autonomous AI workspace — agents, missions, workflows and a trust boundary that does not trust the model.**

VEXELYN is a new Rust project: a local server, a CLI, a desktop shell and a
local Studio. It runs on SQLite, binds to `127.0.0.1` by default, and keeps
policy, approvals, secrets and audit outside the model.

![Dashboard](docs/assets/dashboard.png)

![Browser](docs/assets/browser.png)

![Computer](docs/assets/computer.png)

![Computer container](docs/assets/computer-container.png)

![MCP](docs/assets/mcp.png)

![Connectors](docs/assets/connectors.png)

![Plugins](docs/assets/plugins.png)

![Marketplace](docs/assets/marketplace.png)

## Status

**v0.39.10 — branch lifecycle.** The core vertical slice works and is tested:
persistent agents, missions with a task graph, a workflow DAG engine,
deterministic policy, one-use approvals, an encrypted Vault, an audit hash
chain, providers, memory, knowledge, scheduler, SSE, CLI and Studio. A real Chromium browser via CDP, an isolated Xvfb desktop, a bubblewrap
Chromium container mode, opt-in host desktop control, remote SSH computer mode, and an explicit MCP client are available. See
[`PROJECT_STATUS.md`](PROJECT_STATUS.md) and
[`IMPLEMENTATION_MATRIX.md`](IMPLEMENTATION_MATRIX.md). No missing feature is
simulated.

## What works now

- **Agents** — persistent definitions, tools, model parameters, limits,
  activation, versions, test runs, conversations.
- **Providers** — OpenAI-compatible endpoints (OpenAI, Ollama `/v1`,
  OpenRouter, DeepSeek, Groq, Together, xAI, Mistral, custom), Anthropic
  Messages. API keys are Vault references, never stored in the provider row.
- **Model router** — capability filtering, local preference, cost and failure
  tracking. Clear error when no provider is configured.
- **Missions** — planner produces a validated DAG, tasks persist, bounded
  parallel ready-task batches, resume after approval, factual report synthesis.
- **Workflows** — versioned DAG, visual Studio (drag nodes, add links, config
  JSON), node catalogue, execution steps, pause on approval, resume, generated
  drafts from a prompt (never auto-activated).
- **Trust** — server-side `PolicyEngine`, risk levels, approvals bound to a
  SHA-256 fingerprint of the exact action, Vault (XChaCha20-Poly1305 +
  Argon2id), hash-chained audit, secret redaction.
- **Memory & knowledge** — provenance and trust levels, FTS5 search, text
  ingestion and chunking.
- **Operations** — scheduler (cron/once/interval), local notifications plus
  external webhook/Telegram/email channels with persistent retry, per-channel
  retry policy, bulk replay, archive/dead-letter and a delivery console, usage,
  SSE event stream, API token/cookie auth, rate-safe request limits, CLI.
- **Backup & restore** — integrity-checked SQLite backups, automatic retention
  interval, pre-restore safety copy, atomic replacement, service restart and
  health verification.
- **MCP** — stdio and HTTP JSON-RPC client, explicit connection, tool discovery,
  authenticated call API, approval-gated agent tools, and `syntara mcp serve`
  read-only MCP server over stdio.
- **Plugins** — local manifest install with checksum, copy into the data dir,
  declared permissions, **bubblewrap sandbox** (no network unless granted,
  filesystem read-only unless granted), explicit enable/start and
  approval-gated `plugin.call`, Ed25519 signatures, trusted publisher keys and
  a local and remote marketplace catalogue with publisher-key and artifact
  revocation propagated from signed catalogs; remote catalogs require an Ed25519
  signature header, archives are checksummed/bounded and plugin signatures are
  verified.
- **Connectors** — explicit HTTP/GitHub/GitLab/Slack/Notion-style entries,
  Vault-backed auth, SSRF-safe requests, OAuth 2.0 + PKCE authorization and
  callback, token refresh, test and request API/Studio.
- **Files, terminal, browser & computer** — confined file explorer, real PTY,
  Chromium CDP, isolated Xvfb desktop, bubblewrap Chromium container mode, and
  screenshot/click/type/key actions.
- **Studio** — 24-section navigation, dark/light, French/English labels,
  responsive.

## Agent mailbox CLI

```bash
syntara agent message <agent-id> "Please review task 3" --from <sender-agent-id>
syntara agent inbox <agent-id>
```

## Quick start

Requirements: Linux x86_64, Rust stable, Chromium (desktop window optional).

```bash
git clone https://github.com/arbigenix/syntara.git
cd syntara
./scripts/install.sh
syntara start          # starts the server and opens the Studio
syntara doctor
```

Then open **Providers**, add Ollama or an OpenAI-compatible endpoint, unlock
the Vault, store the API key, and test the connection. Create an agent and run
it from **Assistant**.

Local URLs:

- Studio: <http://127.0.0.1:8787>
- Health: <http://127.0.0.1:8787/healthz>
- OpenAPI: <http://127.0.0.1:8787/api/v1/openapi.json>

The access token is generated at first start and stored in
`~/.local/share/syntara/api-token` with mode `0600`. The Studio receives it as
a `SameSite=Strict` HttpOnly cookie; CLI and API clients use
`Authorization: Bearer`.

## Architecture

```
Studio (local SPA)      CLI `syntara`        external API
        └──────────────────┬──────────────────────┘
                    syntara-server (Axum)
          ┌───────────────┼─────────────────┐
    syntara-runtime  syntara-automation  syntara-trust
    agents/missions  workflows/scheduler policy/approvals/vault/audit
          └───────────────┼─────────────────┘
                    syntara-store (SQLite)
                    syntara-domain (types/contracts)
```

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and
[`docs/research/ARCHITECTURE_DECISIONS.md`](docs/research/ARCHITECTURE_DECISIONS.md).

## Security model in one paragraph

The server, not the prompt, enforces permissions. Every tool call is typed,
its risk is taken from the tool descriptor, and the deterministic policy engine
returns allow / deny / require-approval. An approval stores a fingerprint of
the canonical action; the executor recomputes it immediately before execution
and rejects any drift. Secrets are encrypted at rest and never returned to a
model. External content is wrapped as data. Audit events form a SHA-256 chain.
Host computer control is disabled by default. See [`SECURITY.md`](SECURITY.md).

## Tests

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

The repository includes domain, storage, trust, provider, workflow, scheduler
and API integration tests, including approval fingerprint drift, audit
tampering, path traversal, SSRF address classification and auth.

## Packages

The latest release provides a Debian package and a portable Linux archive:

- `syntara_0.39.10_amd64.deb`
- `syntara-0.39.10-linux-x86_64.tar.gz`
- `syntara-0.39.10-1.x86_64.rpm`
- `syntara-0.39.10-x86_64.AppImage`
- `SHA256SUMS`

<https://github.com/arbigenix/syntara/releases/latest>

The recommended installation remains `./scripts/install.sh` (user-local, no
root, builds from source).

## Documentation

- [VEXELYN branding and compatibility](docs/VEXELYN_BRANDING.md)

- [Installation](docs/INSTALL.md)
- [API](docs/API.md)
- [Plugins](docs/PLUGINS.md)
- [MCP server](docs/MCP_SERVER.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Security](docs/SECURITY.md)
- [Project status](PROJECT_STATUS.md)
- [Implementation matrix](IMPLEMENTATION_MATRIX.md)
- [Acceptance matrix](ACCEPTANCE_MATRIX.md)
- [Technical debt](TECHNICAL_DEBT.md)
- [Delivery report](DELIVERY_REPORT.md)
- [Research audits](docs/research/)
- [Implementation map](docs/IMPLEMENTATION_MAP.md)

## Licence

Apache License 2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

VEXELYN is an independent project. It is not affiliated with OpenMausBot, NOD,
n8n, OpenAI, Anthropic, Ollama or any other provider.
