# Mapping specification crates → delivered crates

The specification listed ~45 crates. Creating empty crates would be artificial;
the delivered workspace groups responsibilities. Each crate is real and has a
single purpose.

| Specification area | Delivered location |
|---|---|
| `vexelyn-core`, `vexelyn-domain` | `crates/vexelyn-domain` |
| `vexelyn-config` | `crates/vexelyn-domain/src/config.rs` + `~/.config/vexelyn/config.toml` |
| `vexelyn-database`, `vexelyn-migrations` | `crates/vexelyn-store`, `crates/vexelyn-store/migrations` |
| `vexelyn-events` | `crates/vexelyn-domain/src/events.rs`, `crates/vexelyn-store/src/ops.rs` |
| `vexelyn-runtime`, `vexelyn-agents`, `vexelyn-orchestrator` | `crates/vexelyn-runtime` |
| `vexelyn-agent-teams` | domain type + `agent_teams` table + `/teams` API |
| `vexelyn-models`, `vexelyn-providers`, `vexelyn-cli-drivers` | `crates/vexelyn-runtime/src/provider.rs` (CLI driver contract separate) |
| `vexelyn-tools`, `vexelyn-connectors` | `crates/vexelyn-connectors` (registry, Vault auth, safe HTTP); OAuth interactive flow pending |
| `vexelyn-workflows`, `vexelyn-workflow-nodes` | `crates/vexelyn-automation/src/workflow.rs`, `catalog.rs` |
| `vexelyn-scheduler`, `vexelyn-triggers` | `crates/vexelyn-automation/src/scheduler.rs` |
| `vexelyn-computer`, `vexelyn-browser`, `vexelyn-workspaces`, `vexelyn-sandbox` | `crates/vexelyn-world` (Chromium/CDP + Xvfb desktop); terminal/files in API; container/remote/host sessions pending |
| `vexelyn-memory`, `vexelyn-knowledge` | `crates/vexelyn-store` + API/Studio (dedicated service layer is future work) |
| `vexelyn-vault`, `vexelyn-security`, `vexelyn-policy`, `vexelyn-approvals`, `vexelyn-audit` | `crates/vexelyn-trust` |
| `vexelyn-mcp` | `crates/vexelyn-mcp` (stdio/HTTP client, discovery, tools, mock server test) |
| `vexelyn-plugins`, `vexelyn-skills`, `vexelyn-marketplace` | not shipped |
| `vexelyn-notifications` | notification table/API/SSE; no external channels |
| `vexelyn-voice` | not shipped |
| `vexelyn-observability` | `tracing`, events, usage tables, `/usage` |
| `vexelyn-api` | `crates/vexelyn-api` |
| `vexelyn-import-export`, `vexelyn-resource-manager` | partial: backup and resource snapshot schema |
| `vexelyn-desktop`, `vexelyn-server`, `vexelyn-cli` | `apps/vexelyn-desktop`, `apps/vexelyn-server`, `crates/vexelyn-cli` |

## Why this grouping

- Domain types have no I/O and no runtime.
- Persistence is isolated behind `vexelyn-store`.
- Trust has no dependency on providers or UI; it can be audited independently.
- Runtime depends on trust and store, never the reverse.
- Automation depends on runtime and trust.
- API is the only crate that knows HTTP; the desktop binary knows only process
  supervision and the local URL.

The dependency graph is acyclic. This is verified by `cargo tree` and by the
fact that the workspace compiles.
