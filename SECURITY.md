# Security policy

VEXELYN acts on behalf of its user and stores secrets. Please report
vulnerabilities privately.

## Reporting

Use GitHub private vulnerability reporting on the repository:
`https://github.com/arbigenix/vexelyn/security/advisories/new`.

Include the version, commit, platform, a minimal reproduction with synthetic
data, and the impact. Do not include real secrets or personal data. We aim to
acknowledge within 3 working days and provide an initial assessment within 10.

## Supported versions

| Version | Supported |
|---|---|
| `main` | yes |
| latest release | yes |
| older releases | no |

## Security boundaries

- The server binds to `127.0.0.1` by default. Exposing it requires explicit
  configuration and authentication.
- API access requires a random local token, presented as a Bearer header or a
  `SameSite=Strict` HttpOnly cookie. Cookie mutations require a matching
  Origin, and the Host header must be a configured local address (DNS
  rebinding defence).
- Every model/tool action is evaluated by a deterministic policy engine. The
  model cannot change policies.
- Approvals are bound to a SHA-256 fingerprint of the canonical action. The
  executor re-validates status, expiry and fingerprint before running.
- Secrets are encrypted with XChaCha20-Poly1305; the key is derived with
  Argon2id. The model sees opaque references, not values.
- The audit log is a SHA-256 hash chain; `/api/v1/audit/verify` validates it.
- File tools are confined to configured roots. Traversal, symlink escapes and
  a deny-list of sensitive paths are refused.
- HTTP tools resolve the host once, reject private/loopback/link-local/
  metadata addresses, pin the validated IP, and do not follow redirects.
- Host computer control is disabled by default.
- Plugin execution is not enabled in v0.1.0. No downloaded code runs.

## Known limitations

- The model can still be manipulated by prompt injection. The boundary limits
  consequences; it does not make the model trustworthy.
- The Vault is only as strong as the passphrase and the local machine. There
  is no HSM.
- The local API token lives on the same filesystem as the database; a local
  process running as the same user can read it.
- SSE drops non-durable progress frames under backpressure; durable audit
  events are never intentionally dropped.
- Computer Use local mode runs Xvfb, Openbox and Chromium on the host with an
  isolated display. It is not a container/VM isolation boundary; host desktop
  mode remains disabled.
- Browser and computer pages are untrusted data. They can reach network
  resources reachable from the host; the browser is not an SSRF boundary.
- Each channel can cap attempts (1–20) and set its backoff base; the worker
  honors these limits.
- Archived deliveries are terminal and never retried; archiving does not
  delete audit-relevant event data.
- Bulk replay is an explicit API/UI action and only resets `failed`
  deliveries; it does not inject new events.
- Delivery retries are explicit API/UI actions and reset the attempt budget;
  no arbitrary event can be injected.
- Notification deliveries are persisted with attempts and next-attempt time;
  failed deliveries retry up to five times before being marked failed.
- Email uses STARTTLS and optional SMTP credentials stored in Vault; webhooks
  and Telegram use pinned HTTP clients; channel tokens
  are Vault references. Delivery is asynchronous and failures are logged.
- Automatic backups use the same local SQLite file and are not encrypted at
  rest; protect the data directory permissions.
- Restore is destructive and requires `--yes`; it validates the backup, creates
  a pre-restore safety copy and only then atomically replaces the database.
- A signed catalog can add publisher/artifact revocations; they are applied
  only after signature verification and cannot un-revoke.
- A remote catalog must carry an `X-Vexelyn-Signature` Ed25519 signature over
  the raw bytes, verified against a trusted plugin key before parsing.
- Remote marketplace archives are size-limited, SHA-256 checked, extracted
  with traversal/link/entry/size guards, and still require a trusted plugin
  signature. Catalogue JSON is bounded to 1 MiB.
- The marketplace accepts only signed packages with a trusted publisher
  key; unsigned packages are rejected and entries cannot escape the
  marketplace root.
- Plugin signatures are Ed25519 over the manifest+entrypoint digest. A signed
  plugin is refused unless its publisher key is explicitly trusted; revoked
  publisher keys are skipped and their installed plugins cannot start; revoked
  artifact checksums are refused at install and start. Unsigned plugins are
  marked as such.
- Agent-to-agent messages require shared team membership; user messages do
  not.
- Message bodies are not included in the live event payload by default.
- Agent messages are untrusted content, labelled as such in prompts. The
  `agent.message` sender id comes from the execution context, not from tool
  arguments.
- Remote computer mode executes commands over SSH with the local SSH agent/key
  and `BatchMode=yes`; no password is stored. Host key checking is
  `accept-new`.
- Host computer mode controls the real `DISPLAY`; it is disabled by default and
  requires explicit `host_computer_enabled` configuration. Treat it as the
  highest-risk computer mode.
- Computer container mode runs Chromium under bubblewrap with no home, a
  writable profile bind, read-only system paths and an explicit X11 socket.
  It is not a full VM isolation boundary.
- Plugins run under bubblewrap: network is unshared unless `network` is
  declared, the copied plugin directory is read-only unless
  `filesystem:write` is declared, and home is not mounted. Start refuses to
  run unsandboxed if `bwrap` is missing. Plugins require explicit install,
  checksum verification, enable and start. Never install a plugin you do not
  trust.
- OAuth uses Authorization Code + PKCE S256, a one-time expiring state, an
  exact redirect URI and Vault-stored tokens. The callback route is public but
  grants nothing without a valid state and code.
- Connectors use a configured base URL and relative paths; path escapes, private
  network targets (unless explicitly allowed), redirects and oversized bodies
  are refused. Tokens are Vault references. Interactive OAuth is not shipped.
- The MCP server exposed by `vexelyn mcp serve` is read-only and uses the local
  API token. MCP clients run as the same local user; stdin/stdout is the only
  channel.
- MCP servers execute local commands (stdio) or receive HTTP requests. They are
  untrusted external capabilities; they are never connected automatically,
  their tool results are data, and agent calls are policy-gated.
- Connectors, plugins and marketplace remain unavailable and are not simulated.
- The HTTP client pins the first resolved address; IPv6-only or multi-homed
  providers may need explicit configuration.
- Sequential mission execution is implemented; bounded parallel scheduling is
  on the roadmap.

## Research rules

Test only installations and accounts you own. Use synthetic data. Do not
attack third-party services or access other people's data.
