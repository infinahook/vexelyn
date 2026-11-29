<p align="center">
  <img src="assets/branding/app-icon.svg" width="104" alt="VEXELYN">
</p>

<h1 align="center">VEXELYN</h1>

<p align="center"><strong>Autonomous work you can inspect.</strong></p>

<p align="center">
A local-first agent platform in Rust. Missions, workflows, tools and models run
through one runtime, behind server-side policy, approvals and a persistent
evidence ledger.
</p>

<p align="center">
  <a href="https://github.com/arbigenix/vexelyn/releases"><img alt="version" src="https://img.shields.io/badge/version-0.42.0-6e56cf"></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-000000">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-2f81f7">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-2ea043">
</p>

---

## v0.42 — Terminal command center

- **Persistent PTY sessions** — a shell survives navigation and reload; the
  server replays a bounded buffer, so the screen comes back.
- **Multi-session workspace** — tabs, rename, horizontal/vertical splits with a
  draggable divider, each pane on its own PTY.
- **Agent control center** — real SSE tool events, the persisted execution
  ledger, mission follow with tasks/executions and explain/cancel/resume.
- **Mission launcher** — objective, agent, mode and budget straight to the real
  planner; explicit refusal when no agent or provider exists.
- **Linux system monitor** — CPU per core, load, memory, disks, network,
  thermal sensors, NVIDIA GPU and processes, all from kernel interfaces, with
  owner-bound signals behind confirmation and audit.
- **Git & Cargo** — status/diff/log/branches, guarded stage/commit/stash, and
  cargo check/build/test/fmt/clippy/doc with real streamed output and
  `file:line` diagnostics.
- **Terminal assistant** — a tool-less `Terminal Assistant` agent through
  AgentRuntime, plus a deterministic command risk analyser.
- **Artifacts** — files really written by successful `fs.write` calls, with
  provenance, SHA-256, preview and bounded download.
- **Command → workflow** — typed commands become a draft workflow whose
  `shell_command` steps run through `shell.exec` (policy + one-use approvals).
- **History & replay** — persisted sessions, masked commands, search and replay
  of live or closed sessions.

## v0.41 — Terminal, live execution and compact sources

- **Real xterm.js PTY** — ANSI colours, Unicode, selection, cursor, 8k
  scrollback, copy/paste and dynamic resize.
- **Binary PTY transport** — output is no longer lossy per-chunk UTF-8.
- **Session lifecycle** — reconnect, new session, clear, close and full
  process-tree cleanup, including background jobs.
- **Agent activity console** — live SSE tool events plus persisted executions,
  with agent, mission, task, command, stdout/stderr, exit code and result.
- **Strict separation** — the user shell stays a user shell; agent commands
  remain on AgentRuntime/PolicyEngine/ToolExecutor and are never injected into
  the interactive PTY.

## v0.40 — Autonomous orchestration

This release turns the existing engines into one system rather than a set of
adjacent features:

- **Mission DAG** — planner output with dependencies, per-task capabilities,
  model provenance, permissions, budgets and persisted results.
- **Approval-safe execution** — a sensitive action suspends without side
  effects, then resumes through the same mission or workflow after approval.
- **Crash recovery that refuses unsafe replay** — interrupted work becomes
  `uncertain`; the runtime does not blindly repeat a non-idempotent action.
- **Evidence verification** — a task is `verified` only when its persisted
  execution matches the reported result.
- **Agent delegation** — supervisors can delegate to workers with independent
  permissions and execution rows.
- **Workflows with agents, approvals and schedules** — the scheduler runs the
  same workflow engine, not a second orchestration path.
- **Workspace-isolated memory** — memory retrieval is filtered by workspace.
- **Chat → Mission** — a mission can start directly from the Chat surface.
- **Studio as control room** — mission graph, verification states, recovery,
  sources and approval decisions.

The full integration matrix and remaining limits are in
[INTEGRATION_AUDIT.md](docs/architecture/INTEGRATION_AUDIT.md) and
[PROJECT_STATUS.md](PROJECT_STATUS.md).

![VEXELYN Studio dashboard](docs/assets/dashboard.png)

## Why VEXELYN

- **One runtime, many surfaces.** Chat, missions, workflows, delegation and the
  scheduler all execute through `AgentRuntime`, `CapabilityResolver`,
  `PolicyEngine` and `ToolExecutor`.
- **Local-first by default.** The server binds to `127.0.0.1`; state lives in
  SQLite under your account.
- **Security is outside the prompt.** Tool risk, permission checks, approvals
  and secrets never depend on the model behaving well.
- **Evidence is persisted.** Executions, sources, task outputs and verification
  states can be inspected after the run.
- **Providers are interchangeable.** OpenAI-compatible endpoints, Anthropic,
  Ollama, OpenRouter, DeepSeek and custom gateways share capability-aware
  routing.
- **Extensible without bypassing policy.** Native tools, MCP, connectors,
  extensions and plugins use the same controlled path.

## The execution path

```mermaid
flowchart TD
    U[Studio · Chat · CLI] --> A[AgentRuntime]
    A --> P[Task planner]
    P --> M[Mission DAG executor]
    M --> R[CapabilityResolver]
    R --> PE[PolicyEngine]
    PE -->|allow| T[ToolExecutor]
    PE -->|require approval| AP[One-use approval]
    AP -->|approved| T
    T --> X[Native tools · MCP · connectors]
    T --> W[Workflow engine · scheduler]
    M --> L[(SQLite execution ledger)]
    L --> V[Evidence verification]
    V --> S[Mission report in Studio]
```

A model can propose an action. It cannot grant itself the capability, skip the
policy decision, reuse an approval for different parameters, or declare an
unverified result as verified.

## What is in the base

| Area | Delivered |
| --- | --- |
| **Missions** | Planner DAG, dependencies, bounded batches, per-task provenance, budgets, approval pause/resume, fail-closed recovery, reports |
| **Agents** | Persistent definitions, tools, model profiles, versions, delegation, conversations, test runs |
| **Workflows** | Versioned DAG, Studio editor, agent nodes, schedules, run history, approval pause/resume |
| **Security** | PolicyEngine, risk levels, one-use fingerprint-bound approvals, encrypted Vault, hash-chained audit |
| **Capabilities** | Resolution, permission enforcement, functional verification, fingerprints, expiry and revocation |
| **Tools** | Confined filesystem, shell/PTY, Git, HTTP, browser, MCP, plugins and connectors |
| **Terminal** | xterm.js PTY, ANSI/Unicode, dynamic resize, persistent sessions with replay, tabs, splits, palette, process-tree cleanup |
| **Agent console** | Live SSE tool activity plus persisted executions, outputs, exit codes and errors; mission follow, cancel and resume |
| **System monitor** | CPU per core, memory, disks, network, thermal sensors, NVIDIA GPU and processes — real kernel interfaces only |
| **Developer** | Git status/diff/log/branches and guarded actions; Cargo check/build/test/fmt/clippy/doc with streamed output |
| **Research** | Web search, page extraction, Deep Research, citations, persisted sources and evidence |
| **Documents** | PDF, DOCX, XLSX, PPTX, text, code, JSON, CSV, Markdown; page-aware RAG |
| **Data** | Deterministic calculations, CSV statistics, charts and an isolated Python sandbox |
| **Providers** | Capability-filtered routing, fallback requirements, usage and failures |
| **Operations** | Scheduler, notifications, backups/restore, usage, SSE events |
| **Interfaces** | Studio SPA, CLI, versioned HTTP API, Linux desktop shell |

## Proof, not decoration

The orchestration work is covered by end-to-end tests that use deterministic
providers and temporary workspaces, not by endpoint-only checks:

| Proof | What it exercises |
| --- | --- |
| `central_scenario_web_change_approval_and_verification` | Research → approval-gated change → resume → document check → report |
| `mission_planner_executes_dependency_graph_end_to_end` | Planner, DAG order, tool execution and persisted tasks |
| `studio_mission_graph_renders_via_chromium_cdp` | Real Studio mission graph in Chromium |
| `chat_agent_delegates_to_another_agent` | Supervisor → worker delegation with separate executions |
| `workflow_runs_an_agent_node_end_to_end` | Workflow node executing through AgentRuntime |
| `workflow_waits_for_approval_and_resumes_after_approval` | No side effect before approval; completion after it |
| `scheduler_fires_a_workflow` | Due schedule → real workflow run |
| `studio_approval_button_decides_pending_action` | Approval decision from the actual Studio page |
| `memory_search_is_workspace_isolated` | No cross-workspace memory leakage |

Run the same checks locally:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

## Install

Requirements: Linux x86_64, Rust stable, SQLite/OpenSSL development packages.
Chromium is optional for the desktop shell and browser tools.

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

```bash
systemctl --user status vexelyn.service
systemctl --user restart vexelyn.service
vexelyn open
```

| Surface | URL |
| --- | --- |
| Studio | <http://127.0.0.1:8787> |
| Health | <http://127.0.0.1:8787/healthz> |
| OpenAPI | <http://127.0.0.1:8787/api/v1/openapi.json> |

On first start an API token is generated at
`~/.local/share/vexelyn/api-token` with mode `0600`. The Studio receives it as
an HttpOnly cookie; API clients use a Bearer token.

## First run

1. Open **Providers** and add Ollama or an OpenAI-compatible endpoint.
2. Unlock the Vault to store the provider key.
3. Test the provider connection.
4. Create an agent under **Agents**.
5. Run it from **Assistant**, choose a research mode, or create a **Mission**.

Optional Vault auto-unlock after boot:

```bash
./scripts/enroll-vault.sh
```

This writes `~/.config/vexelyn/vault.pass` with mode `0600` and a service
drop-in. It is a local single-user trade-off: anyone who can read that file as
your account can decrypt the Vault.

## Security model

- Tools are typed and carry risk from their descriptor.
- Policy returns allow, deny or require approval.
- Approvals are single-use and bound to a SHA-256 fingerprint of the canonical
  action; changed parameters invalidate them.
- Extension permissions are re-read on every protected execution.
- Revoked permissions, disabled extensions, stale fingerprints and expired
  capability proofs fail closed.
- Vault uses XChaCha20-Poly1305 with Argon2id; secrets are never returned to
  models.
- Audit is a SHA-256 hash chain.
- SSRF checks and path confinement apply to network and filesystem tools.
- Host computer control is opt-in and disabled by default.

Read [SECURITY.md](SECURITY.md).

## Screenshots

| Mission control | Agents |
| --- | --- |
| ![Dashboard](docs/assets/dashboard.png) | ![Agents](docs/assets/agents.png) |

| Browser | MCP |
| --- | --- |
| ![Browser](docs/assets/browser.png) | ![MCP](docs/assets/mcp.png) |

| Terminal command center | System monitor |
| --- | --- |
| ![Terminal](docs/assets/terminal-command-center.png) | ![System](docs/assets/terminal-system.png) |

| Connectors | Marketplace |
| --- | --- |
| ![Connectors](docs/assets/connectors.png) | ![Marketplace](docs/assets/marketplace.png) |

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

## Documentation

- [Project status](PROJECT_STATUS.md)
- [Integration audit](docs/architecture/INTEGRATION_AUDIT.md)
- [Implementation matrix](IMPLEMENTATION_MATRIX.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Installation](docs/INSTALL.md)
- [API](docs/API.md)
- [Security](SECURITY.md)
- [Chat & Research](docs/CHAT_RESEARCH.md)
- [Capability Engine](docs/VEXELYN_CAPABILITY_RESOLVER.md)
- [Providers and models](docs/PROVIDERS.md)
- [Plugins](docs/PLUGINS.md)
- [MCP](docs/MCP_SERVER.md)
- [Changelog](CHANGELOG.md)

## Status and limits

VEXELYN is actively developed. The current base does **not** claim:

- external provider integrations without a configured provider and credentials;
- production OAuth/provider credentials exercised in CI;
- desktop packaging validated on every Linux distribution;
- universal GUI control beyond supported runtimes;
- verification stronger than the persisted execution ledger for every task
  type.

Workflow and scheduler proofs are separate from the central mission scenario.
Crash recovery deliberately requires human review for interrupted
non-idempotent work.

See [PROJECT_STATUS.md](PROJECT_STATUS.md) and
[TECHNICAL_DEBT.md](TECHNICAL_DEBT.md) for the factual list.

## Licence

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

VEXELYN is an independent project and is not affiliated with OpenMausBot, NOD,
n8n, OpenAI, Anthropic, Ollama or any other provider.
