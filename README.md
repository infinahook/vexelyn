<p align="center">
  <img src="assets/branding/app-icon.svg" width="96" alt="VEXELYN">
</p>

<h1 align="center">VEXELYN</h1>

<p align="center"><strong>Local-first research. Real tools. Evidence you can inspect.</strong></p>

<p align="center">
VEXELYN is an agentic research workspace for Linux: web search, deep research,
document RAG, data analysis and autonomous work behind a security boundary that
never trusts the model.
</p>

---

VEXELYN is a Rust platform for running autonomous AI work on your own machine.
It combines a local server, a Studio SPA, a native desktop shell and a CLI on top
of SQLite. Models can propose actions; the runtime decides whether those actions
are declared, verified, permitted, approved and executable.

The project is under active development. The current base is **v0.39.10** and
its status is tracked factually in [PROJECT_STATUS.md](PROJECT_STATUS.md).

![VEXELYN Studio dashboard](docs/assets/dashboard.png)

## Why VEXELYN

- **Local-first** — binds to `127.0.0.1` by default; data stays in SQLite.
- **No prompt-level security** — policy, approvals, secrets and audit sit
  outside the model.
- **Real execution** — tools, PTY, files, browser, MCP and connectors are wired
  to real services, not simulated UI.
- **Provider freedom** — OpenAI-compatible endpoints, Anthropic Messages,
  Ollama and custom gateways.
- **Extensible by design** — extensions, plugins, skills and MCP servers share
  the same permission and audit path.

## What is in the base

| Area | Delivered |
| --- | --- |
| **Agents** | Persistent definitions, tools, model parameters, limits, versions, conversations, test runs |
| **Missions** | Planner-generated DAG, persisted tasks, bounded parallel batches, approval pause/resume, reports |
| **Workflows** | Versioned DAG, Studio editor, schedules, execution history, approval pause/resume |
| **Providers** | OpenAI-compatible, Anthropic, Ollama, OpenRouter, DeepSeek, Groq, Together, xAI, Mistral, custom endpoints |
| **Routing** | Capability filtering, local preference, cost/failure tracking, fallback-compatible requirements |
| **Trust** | Server-side PolicyEngine, risk levels, one-use approvals bound to canonical action fingerprints, encrypted Vault, hash-chained audit |
| **Ecosystem** | Extension registry/lifecycle, permissions, approval-backed grants, runtime enforcement, capability verification with fingerprints and TTL |
| **Tools** | Confined filesystem, shell, Git, HTTP, browser, MCP, plugins and connectors behind typed descriptors |
| **Chat & Research** | Web search providers, page extraction, Deep Research, source citations and evidence panels |
| **Documents** | PDF, DOCX, XLSX, PPTX, text, code, JSON, CSV, Markdown; page-aware retrieval and folder search |
| **Data** | Deterministic math, CSV statistics, SVG charts, bubblewrap Python sandbox |
| **Media** | Vision, audio transcription and image generation when a provider advertises the capability |
| **Terminal** | Real PTY sessions over WebSocket |
| **Browser / Computer** | Chromium CDP, isolated Xvfb desktop, opt-in host control |
| **Memory** | Provenance, trust levels, FTS5 search, document ingestion |
| **Operations** | Scheduler, notifications, backups, restore verification, usage, SSE |
| **Interfaces** | Studio, CLI, versioned HTTP API, native Linux desktop shell |

### Chat & Research

The Chat is a research runtime, not a prompt wrapper. A message can select a mode
(Auto, Direct, Web, Deep Research, Documents, Analysis, Agent) and the existing
AgentRuntime decides which tools to invoke through the Capability Engine,
PolicyEngine and ToolExecutor.

- real SearXNG and DeepSeek Search providers, with explicit unavailable states;
- `web.open` / `web.find` page extraction with SSRF and redirect protection;
- `research.gather` for bounded multi-query Deep Research;
- persisted plans, reports, sources and resumable research executions;
- citation links rendered from persisted assistant metadata;
- attachment and folder RAG with page and `path:line` provenance;
- deterministic calculations, CSV summaries, SVG charts and an isolated Python
  sandbox (bubblewrap, no network);
- live tool activity in the Chat over SSE.

See [CHAT_RESEARCH.md](docs/CHAT_RESEARCH.md).

### Capability Engine

The Ecosystem permission path is enforced at execution time, not at agent
creation:

```text
AgentRuntime → CapabilityResolver → permissions/policy → ToolExecutor → handler
```

A capability can be declared, registered, functionally probed, fingerprinted,
authorized and executable — each a separate state. Filesystem, terminal, HTTP,
Git, MCP and connector proofs now run through their real handlers, with
fingerprint-bound 24h validity, explicit expiration and fail-closed behavior.
Studio exposes verification, history and diagnostics; Chromium CDP tests cover
navigation and the verify/history controls. Agents also get `web.search`
(DeepSeek Search API) alongside `http.fetch` and the browser tools.

See [CHAT_RESEARCH.md](docs/CHAT_RESEARCH.md),
[VEXELYN_CAPABILITY_RESOLVER.md](docs/VEXELYN_CAPABILITY_RESOLVER.md) and
[ECOSYSTEM_SECURITY_VERIFICATION.md](docs/ECOSYSTEM_SECURITY_VERIFICATION.md).

## Screenshots

| Mission control | Browser |
| --- | --- |
| ![Dashboard](docs/assets/dashboard.png) | ![Browser](docs/assets/browser.png) |

| Agents | MCP |
| --- | --- |
| ![Agents](docs/assets/agents.png) | ![MCP](docs/assets/mcp.png) |

| Connectors | Marketplace |
| --- | --- |
| ![Connectors](docs/assets/connectors.png) | ![Marketplace](docs/assets/marketplace.png) |

## Install

Requirements: Linux x86_64, Rust stable, Chromium (optional desktop window).

```bash
git clone https://github.com/arbigenix/vexelyn.git
cd vexelyn
./scripts/install.sh --enable-service
vexelyn doctor
```

The installer is user-local and does not require root. It installs:

- `~/.local/bin/vexelyn`
- `~/.local/bin/vexelyn-server`
- `~/.local/bin/vexelyn-desktop`
- a user systemd unit and desktop entry
- a system icon

Start or restart:

```bash
systemctl --user restart vexelyn.service
vexelyn open
```

Studio: <http://127.0.0.1:8787>  
Health: <http://127.0.0.1:8787/healthz>  
OpenAPI: <http://127.0.0.1:8787/api/v1/openapi.json>

On first start an API token is generated at
`~/.local/share/vexelyn/api-token` with mode `0600`. The Studio receives it as
an HttpOnly cookie; API clients use a Bearer token.

## First run

1. Open **Providers** and add Ollama or an OpenAI-compatible endpoint.
2. Unlock the Vault and store the provider key.
3. Test the provider connection.
4. Create an agent under **Agents**.
5. Run it from **Assistant**, choose a research mode, or create a **Mission**.

### Optional Vault auto-unlock

Normal start keeps the Vault locked until you enter its passphrase. To unlock it
automatically after each boot, enrol the passphrase once with host-bound
`systemd-creds`:

```bash
./scripts/enroll-vault.sh
```

It writes `~/.config/vexelyn/vault.pass` with mode `0600` and a service drop-in
that points the server at it. The Vault then unlocks at startup without a
prompt. This is a local single-user trade-off: anyone who can read that file as
your account can decrypt the Vault, so do not use it on a shared machine.

## Architecture

```text
Studio SPA            CLI `vexelyn`          HTTP API
      └───────────────────┬──────────────────────┘
                 vexelyn-server (Axum)
        ┌──────────────┼──────────────┬─────────────┐
  vexelyn-runtime  vexelyn-automation  vexelyn-trust
  agents/missions  workflows/scheduler policy/vault/approvals/audit
        └──────────────┼──────────────┴─────────────┘
                 vexelyn-store (SQLite)
                 vexelyn-domain (contracts)
```

Historical crate, binary, schema and environment names remain `vexelyn*` for
compatibility with existing databases and deployments. See
[VEXELYN_BRANDING.md](docs/VEXELYN_BRANDING.md).

## Security model

The server enforces permissions; the prompt does not.

- Tools are typed and carry risk from their descriptor.
- PolicyEngine returns allow / deny / require approval.
- Approvals are one-use and bound to a SHA-256 fingerprint of the canonical
  action; drift is rejected immediately before execution.
- Extension permissions are re-read on every protected execution.
- A revoked permission, disabled extension, stale fingerprint or expired
  capability verification blocks execution.
- Storage or resolution failures are fail-closed.
- Vault: XChaCha20-Poly1305 + Argon2id; secrets are never returned to models.
- Audit is a SHA-256 hash chain.
- SSRF checks and path confinement apply to network and filesystem tools.
- Host computer control is opt-in and disabled by default.

Read [SECURITY.md](SECURITY.md).

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

```bash
cargo run -p vexelyn-server -- --no-open
cargo run -p vexelyn-cli -- doctor
```

## Documentation

- [Project status](PROJECT_STATUS.md)
- [Implementation matrix](IMPLEMENTATION_MATRIX.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Installation](docs/INSTALL.md)
- [API](docs/API.md)
- [Security](SECURITY.md)
- [Chat & Research](docs/CHAT_RESEARCH.md)
- [Capability Engine](docs/VEXELYN_CAPABILITY_RESOLVER.md)
- [Ecosystem security verification](docs/ECOSYSTEM_SECURITY_VERIFICATION.md)
- [Providers and models](docs/PROVIDERS.md)
- [Plugins](docs/PLUGINS.md)
- [MCP](docs/MCP_SERVER.md)
- [Branding](docs/VEXELYN_BRANDING.md)
- [Research decisions](docs/research/)

## Status and limits

VEXELYN is not finished. The current base does **not** claim:

- external provider integrations without a configured provider;
- production OAuth/provider credentials exercised in tests;
- desktop packaging validated on every Linux distribution;
- universal GUI control beyond supported runtimes.

The Capability Engine closes with local deterministic proofs: filesystem,
terminal, HTTP, Git, MCP and connectors are verified through real handlers, and
the Studio verify/history path is covered by a real Chromium CDP test. Chat
research, Deep Research and persisted source rendering are also covered by
end-to-end tests. External providers and credentials remain deployment-specific.

See [PROJECT_STATUS.md](PROJECT_STATUS.md) and
[TECHNICAL_DEBT.md](TECHNICAL_DEBT.md) for the factual list.

## Licence

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

VEXELYN is an independent project and is not affiliated with OpenMausBot, NOD,
n8n, OpenAI, Anthropic, Ollama or any other provider.
