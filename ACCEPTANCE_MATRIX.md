# ACCEPTANCE MATRIX

The ten scenarios from the specification are tracked here. A scenario is only
`VERIFIED` when it was actually run end to end against the installed build.

| # | Scenario | State | What was actually validated | Gap |
|---|---|---|---|---|
| 1 | First start | PARTIAL | server boots, workspace/token created, provider CRUD, agent creation, error path without provider | live model answer requires user key |
| 2 | Multi-agent | PARTIAL | teams CRUD, mission planner/executor code, agent delegation through tasks | no inter-agent conversation channel; planner needs provider |
| 3 | Computer Use | PARTIAL | real Chromium session: launch, navigate to a form, type, click, screenshot, close; API and Studio | host Chromium, not a container-isolated computer; no desktop mouse/keyboard |
| 4 | Approval | PARTIAL | policy, fingerprint, approve/reject API, workflow pause/resume code | not yet exercised with a real external side effect |
| 5 | Workflow | VERIFIED (manual/API) | created a 2-node DAG, ran it, output persisted | UI canvas run verified visually |
| 6 | Memory | PARTIAL | create/search/delete API; restart persistence via SQLite | not yet automated E2E across restart |
| 7 | Connector | NOT_STARTED | — | no OAuth connector |
| 8 | Recovery | TESTED (unit) | interrupted mission/task recovery marks non-idempotent tasks uncertain | not yet tested against a killed real process |
| 9 | Security | PARTIAL | auth, path traversal, SSRF classification, vault ciphertext, audit tamper, approval drift | no browser injection test; no plugin sandbox |
| 10 | Installation | VERIFIED (user-local) | installer script, desktop entry, systemd user unit, installed binaries, service active, Studio loaded, `syntara doctor` green; .deb built and extract-checked | .deb not installed system-wide (user-local chosen to avoid root) |

## Minimum acceptance for this release

- `cargo test --workspace` green.
- `cargo build --workspace --release` green.
- `syntara start`, Studio loads, agent CRUD works, workflow runs.
- No feature advertised as available if its API returns `unsupported`.
- Data survives a server restart.
