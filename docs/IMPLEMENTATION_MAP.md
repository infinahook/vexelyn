# Mapping specification crates → delivered crates

The specification listed ~45 crates. Creating empty crates would be artificial;
the delivered workspace groups responsibilities. Each crate is real and has a
single purpose.

| Specification area | Delivered location |
|---|---|
| `syntara-core`, `syntara-domain` | `crates/syntara-domain` |
| `syntara-config` | `crates/syntara-domain/src/config.rs` + `~/.config/syntara/config.toml` |
| `syntara-database`, `syntara-migrations` | `crates/syntara-store`, `crates/syntara-store/migrations` |
| `syntara-events` | `crates/syntara-domain/src/events.rs`, `crates/syntara-store/src/ops.rs` |
| `syntara-runtime`, `syntara-agents`, `syntara-orchestrator` | `crates/syntara-runtime` |
| `syntara-agent-teams` | domain type + `agent_teams` table + `/teams` API |
| `syntara-models`, `syntara-providers`, `syntara-cli-drivers` | `crates/syntara-runtime/src/provider.rs` (CLI driver contract separate) |
| `syntara-tools`, `syntara-connectors` | `crates/syntara-connectors` (registry, Vault auth, safe HTTP); OAuth interactive flow pending |
| `syntara-workflows`, `syntara-workflow-nodes` | `crates/syntara-automation/src/workflow.rs`, `catalog.rs` |
| `syntara-scheduler`, `syntara-triggers` | `crates/syntara-automation/src/scheduler.rs` |
| `syntara-computer`, `syntara-browser`, `syntara-workspaces`, `syntara-sandbox` | `crates/syntara-world` (Chromium/CDP + Xvfb desktop); terminal/files in API; container/remote/host sessions pending |
| `syntara-memory`, `syntara-knowledge` | `crates/syntara-store` + API/Studio (dedicated service layer is future work) |
| `syntara-vault`, `syntara-security`, `syntara-policy`, `syntara-approvals`, `syntara-audit` | `crates/syntara-trust` |
| `syntara-mcp` | `crates/syntara-mcp` (stdio/HTTP client, discovery, tools, mock server test) |
| `syntara-plugins`, `syntara-skills`, `syntara-marketplace` | not shipped |
| `syntara-notifications` | notification table/API/SSE; no external channels |
| `syntara-voice` | not shipped |
| `syntara-observability` | `tracing`, events, usage tables, `/usage` |
| `syntara-api` | `crates/syntara-api` |
| `syntara-import-export`, `syntara-resource-manager` | partial: backup and resource snapshot schema |
| `syntara-desktop`, `syntara-server`, `syntara-cli` | `apps/syntara-desktop`, `apps/syntara-server`, `crates/syntara-cli` |

## Why this grouping

- Domain types have no I/O and no runtime.
- Persistence is isolated behind `syntara-store`.
- Trust has no dependency on providers or UI; it can be audited independently.
- Runtime depends on trust and store, never the reverse.
- Automation depends on runtime and trust.
- API is the only crate that knows HTTP; the desktop binary knows only process
  supervision and the local URL.

The dependency graph is acyclic. This is verified by `cargo tree` and by the
fact that the workspace compiles.
