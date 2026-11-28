# ACCEPTANCE MATRIX

The ten scenarios from the specification are tracked here. A scenario is only
`VERIFIED` when it was actually run end to end against the installed build.

| # | Scenario | State | What was actually validated | Gap |
|---|---|---|---|---|
| 1 | First start | PARTIAL | server boots, workspace/token created, provider CRUD, agent creation, error path without provider | live model answer requires user key |
| 2 | Multi-agent | VERIFIED (mock provider) | 3 agents, planner DAG, three independent tasks executed in parallel in 970 ms, merged report | no inter-agent conversation channel; live model requires user provider |
| 3 | Computer Use | VERIFIED (local) | isolated Xvfb desktop: launch, screenshot, click, type, key, close; API and Studio | container/remote/host modes not shipped |
| 4 | Approval | PARTIAL | policy, fingerprint, approve/reject API, workflow pause/resume code | not yet exercised with a real external side effect |
| 5 | Workflow | VERIFIED (manual/API) | created a 2-node DAG, ran it, output persisted | UI canvas run verified visually |
| 6 | Memory | PARTIAL | create/search/delete API; restart persistence via SQLite | not yet automated E2E across restart |
| 7 | Connector | VERIFIED (mock OAuth) | GitHub API test, `/zen` request, OAuth authorization URL, S256 PKCE, callback token exchange, Bearer use and refresh path | no real provider client credentials |
| 8 | Recovery | PARTIAL | interrupted mission/task recovery marks non-idempotent tasks uncertain; backup/restore verified with service stop/restart | not yet a killed in-flight mission |
| 9 | Security | PARTIAL | auth, path traversal, SSRF classification, vault ciphertext, audit tamper, approval drift, plugin manifest escape/checksum | plugin process is isolated but not hard-sandboxed; no browser injection test |
| 10 | Installation | VERIFIED (user-local) | installer script, desktop entry, systemd user unit, installed binaries, service active, Studio loaded, `syntara doctor` green; .deb built and extract-checked | .deb not installed system-wide (user-local chosen to avoid root) |

## Minimum acceptance for this release

- `cargo test --workspace` green.
- `cargo build --workspace --release` green.
- `syntara start`, Studio loads, agent CRUD works, workflow runs.
- No feature advertised as available if its API returns `unsupported`.
- Data survives a server restart.
