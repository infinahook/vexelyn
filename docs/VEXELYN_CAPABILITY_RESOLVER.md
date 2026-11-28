# VEXELYN Capability Resolver v1

## Livré

`CapabilityResolver` (crates/vexelyn-runtime/src/capability.rs) résout l'usage
d'un outil par un agent lié à une extension.

États exposés dans `CapabilityDecision` :

- `declared` : capacité ou permission déclarée dans le manifeste ;
- `verified` : persistée uniquement après vérification explicite. L'empreinte
  SHA-256 couvre extension, version, manifeste, capacité, outil, dépendances et
  version runtime ; TTL 24 h. Une empreinte différente ou une expiration
  invalide la vérification.
- `available` : outil présent dans le registre runtime ;
- `authorized` : permission persistée `granted` non expirée ;
- `executable` : extension active + déclarée + vérifiée + disponible + autorisée.

L'absence d'extension sur l'agent conserve le comportement historique (aucun
contrôle Ecosystem).

Intégration AgentRuntime : `enforce_ecosystem_tool` appelle le résolveur avant
`ToolExecutor`. Un refus est audité (`permission.check_failed`) et bloque
l'outil.

Intégration ModelRouter : après sélection, `resolve_model_capabilities` vérifie
tool calling, vision et streaming requis. Le routeur historique reste
responsable de la sélection.

## Limites

- la vérification est explicite et horodatée (source/version) ;
- une capacité peut être marquée vérifiée sans test fonctionnel du provider,
  uniquement par présence de l'outil ;
- endpoint de vérification ajouté ; pas encore d'API de résolution/consultation complète ;
- pas d'affichage Studio ;
- le ModelRouter ne consulte pas encore un registre de capacités vérifiées
  persistant ;
- pas de tests unitaires de `resolve_model_capabilities`.


## ModelRouter pré-sélection

`RouteRequirements` transporte désormais `needs_streaming`, `needs_embeddings`
et `needs_structured_output`. Le routeur élimine ces modèles avant le scoring.
La validation post-sélection reste une défense supplémentaire.


## Invalidation testée

Le test runtime vérifie qu'après modification de la version d'extension en
SQLite, la vérification existante ne correspond plus à l'empreinte et que
l'exécution est refusée avant effet de bord.

## API diagnostic

`GET /api/v1/ecosystem/extensions/{id}/capabilities` retourne les capacités
déclarées et leurs métadonnées de vérification. Aucune interface Studio n'est
encore branchée.

## Tests TTL

Le test runtime force `expires_at` dans le passé après une vérification
positive, supprime le fichier cible et prouve que le même agent est refusé.


## Functional probes v1.4

Implemented in `capability.rs`:

- filesystem probe for `tool.files.read`, `write`, `list`, `delete` in a
  temporary OS directory, with cleanup;
- terminal probe: isolated `sh -c 'printf vexelyn-probe'`, 5s timeout;
- HTTP probe: local loopback server, status/body validation.

Categories without a probe (Git/MCP/connectors/plugins) are recorded as failed
verification with `no functional verifier`, never as verified.

### Limits

- filesystem probe uses an OS temp directory, not the tool's configured
  allowed roots; it proves OS I/O, not extension-root policy;
- no traversal/symlink-specific probe;
- no Git/MCP/connector/OAuth verifier;
- no history retention policy or concurrency tests;
- Studio panel displays declared/verification data and buttons, but no browser
  E2E test was run.


## Context resolution API v1.5

`GET /api/v1/agents/{id}/capabilities` resolves every tool declared by the
agent in its workspace. The response includes:

- `verification_state`: `verified`, `unknown`, `failed`, `expired`,
  `invalidated`, `unsupported`;
- `blocking_reasons` and `reason_code`;
- declared/verified/available/authorized/compatible/executable;
- fingerprint metadata via the extension capabilities endpoint.

The handler rejects agents outside the active workspace.

`GET /api/v1/ecosystem/extensions/{id}/capabilities` now exposes a computed
`state` (`unknown`, `verified`, `failed`, `unsupported`).

### Remaining limits

- filesystem/terminal/HTTP probes still execute standalone OS operations rather
  than the real `ToolExecutor` tool handlers;
- no symlink/traversal test on the actual filesystem tool;
- Git read and write capabilities are backed by real `git.*` tools and
  temporary repository probes (branch create, add, commit, checkout, restore);
- MCP/connector functional verifiers are absent;
- PolicyEngine/approval results are enforced by ToolExecutor and are not yet
  embedded in the resolver decision;
- no approval/policy evaluation inside the resolver context API;
- no fallback compatibility tests;
- no browser E2E test for the Studio page;
- no concurrency tests or retention policy.


## Real-handler certification v1.6

Filesystem certification now invokes the actual registered `fs.read`,
`fs.write`, `fs.list` and `fs.delete` tools through `ToolRegistry`, inside a
temporary directory under the registry's configured allowed root. The probe is
cleaned up afterwards. It therefore exercises the real path confinement and
tool handlers, not an independent OS write.

Terminal certification now invokes the real registered `shell.exec` tool with
an allowlisted `/usr/bin/printf` command and verifies that `sh` is refused.
HTTP certification now invokes the registered `http.fetch` tool against a local
loopback server when private HTTP is enabled; otherwise it fails closed. Git, MCP and connectors have no functional
verifier and remain non-verified.

Permission, PolicyEngine and approval decisions are still enforced by
`ToolExecutor`/AgentRuntime after the resolver; they are not yet folded into the
capability decision response.


## Security corrections v1.8

- Absolute-path validation now canonicalizes the nearest existing ancestor and
  re-checks containment, fixing a symlink escape where an absolute symlink in an
  allowed root could read outside the root.
- Traversal and symlink escape are covered by
  `filesystem_tool_blocks_traversal_and_symlink_escape`.
- Concurrent verifications are covered by
  `concurrent_terminal_verifications_are_serialized_safely`.
- Fallback candidate filtering now applies tools/vision/streaming/embeddings/
  structured-output/context requirements; test
  `fallbacks_preserve_capability_requirements`.
- Capability history is pruned after 90 days on append.


## Deterministic revocation concurrency

`permission_revoked_during_execution_blocks_next_tool_call` gates the local
provider after the agent run starts, revokes the persisted permission, then
releases the provider. The tool call is refused and the target file is absent.

## Still absent

- Git/MCP/connector functional verifiers: no registered native tool/protocol
  verifier exists in this architecture;
- PolicyEngine/approval decisions are enforced by `ToolExecutor` after the
  resolver; the returned capability decision does not yet include them;
- TOCTOU between path validation and file open remains theoretical; only
  symlink/containment is fixed;
- browser E2E is not available in the environment.


## Git tools v1.10

Registered real tools: `git.status`, `git.diff`, `git.log`, `git.branch.list`,
`git.branch.create`, `git.add`, `git.commit`, `git.checkout`, `git.restore`.
They invoke the `git` binary with separated arguments under the allowed root,
bounded output and a 15s timeout. `tool.git.read` is probed in a temporary git
repository. Write tools are now probed in a temporary repository.


## Policy precheck v1.12

`ToolExecutor::policy_preview` evaluates the same permission and PolicyEngine
path as execution without invoking the handler. AgentRuntime calls it after a
successful capability resolution; a `Deny` blocks before ToolExecutor, while
`RequireApproval` continues to the existing approval flow. The final execution
still re-evaluates policy in `ToolExecutor`.


## MCP and connector diagnostics v1.13

- `GET /api/v1/mcp/servers/{id}/capabilities` exposes discovered MCP tools as
  `unknown` (connected) or `requires_user_action` (disconnected), always
  `verified=false`, `executable=false`, with a SHA-256 schema fingerprint.
- `GET /api/v1/connectors/{id}/capabilities` distinguishes disabled,
  OAuth-consent-required, auth-missing and configured-but-uncertified states.
  Connectors are never reported executable/verified here.

These are honest diagnostics, not functional certification or execution.


## MCP execution policy v1.14

MCP `call` now evaluates `PolicyEngine` with an `mcp.call` ActionRequest before
invoking the MCP client. `Deny` returns 403; `RequireApproval` returns a 409
`approval_required` and does not execute. This closes the previous direct-call
policy bypass, though MCP tools are still not certified through the resolver.


## Policy fields in agent resolution v1.15

`GET /agents/{id}/capabilities` now evaluates `ToolExecutor::policy_preview`
for each declared tool and adds `policy_allowed`, `approval_required`,
`approval_granted` and `policy_reason` to the capability decision. The runtime
still re-evaluates policy at execution.


## MCP approvals v1.17

When PolicyEngine returns `RequireApproval` for `mcp.call`, a durable approval
request is created and the API returns 409 with its `approval_id`. The MCP call
is not executed. Consumption/execution after approval is not yet wired.


Test `mcp_call_requires_and_consumes_approval` uses the local mock MCP server:
first call returns 409, creates a pending approval; after approval the call
executes with the approval id and consumes it.


## Connector policy v1.19

`POST /connectors/{id}/request` now evaluates PolicyEngine as
`connector.request` (ExternalCommunication). Deny blocks; require-approval
creates a durable approval and returns 409 with its id; a subsequent request
with `approval_id` validates fingerprint/workspace, executes, and marks the
approval executed or failed.


Test `connector_request_requires_and_consumes_approval` proves the connector
request is blocked pending approval, then executes with the approved
`approval_id` and consumes it.


## Linux openat2 confinement v1.21

`fs.read`, `fs.write`, `fs.list` and `fs.delete` now use `openat2` with
`RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS` (directory
handles for listing and `unlinkat` for deletion), closing the validate-then-open
race for the filesystem tools on Linux.


The Studio Capabilities page now also lists discovered MCP tool states/fingerprints
and connector diagnostics, read from the real APIs.


## MCP schema-change detection v1.26

On reconnect, the MCP manager compares tool names and input schemas with the
last discovery. A change sets `last_error` to require re-verification; no
capability is auto-certified.


## OAuth local flow v1.29

`crates/vexelyn-connectors/tests/oauth_local.rs` exercises PKCE authorization URL
generation, the local token endpoint exchange, and Vault persistence. The test
does not use production credentials.


## MCP agent gateway v1.30

`mcp.call` is now a real ToolRegistry tool backed by the existing McpManager.
Agents reach MCP only through ToolExecutor policy/approval; the gateway accepts
`server`, `tool` and `arguments`. Extension-linked agents still require
`tool.mcp.execute` verification, which remains unsupported (honest negative).


## MCP functional proof v1.32

`POST /mcp/servers/{id}/capabilities/{tool}/verify` performs a real MCP call
under PolicyEngine/approval, then records a 24h functional proof bound to the
tool schema fingerprint. The capabilities endpoint reports `verified=true` only
while fingerprint/expiry match; `executable` stays false because execution
still requires policy/approval.


Expired MCP proofs are reported as `state=expired`, `verified=false`, with a
re-verification reason; test coverage extends the functional-proof test.


## MCP proof enforcement v1.34

The agent-facing `mcp.call` gateway now requires a valid functional proof for
the exact server/tool/schema fingerprint before invocation. Missing, stale or
expired proofs fail closed. The test covers unverified refusal and post-expiry
refusal through the real tool handler.


## MCP gateway capability v1.35

Extension capability `tool.mcp.execute` now has a functional probe for the
registered `mcp.call` gateway. Per-tool schema proofs remain enforced inside the
gateway before any remote call, so certifying the gateway is not a blanket
certification of every discovered MCP tool.


## Connector functional proof v1.36

`POST /connectors/{id}/capabilities/verify` executes the connector request under
policy/approval, records a fingerprint-bound 24h proof, and the diagnostics
endpoint reports `verified=true` only while the fingerprint/expiry match.
Disabled/consent states still take precedence; `executable` remains false.


## Browser E2E v1.37

`real_chromium_renders_capability_api_response` starts a real axum server, loads
a page in headless Chromium, performs an authenticated same-origin capability
API fetch, and asserts the DOM result. It does not click through the full Studio
UI; it proves the browser/backend path.


`studio_assets_render_in_headless_chromium` loads the real Studio assets in
Chromium from a local static server and asserts VEXELYN renders. It does not
exercise authenticated Studio navigation; the separate Chromium API test covers
the real backend fetch.


`studio_navigation_works_via_chromium_cdp` drives Chromium through CDP: loads
the authenticated Studio root, waits for the VEXELYN shell, invokes
`S.nav('capabilities')`, and asserts the Capabilities page renders. It does not
click verification/history controls.


`studio_capabilities_verify_click_via_chromium_cdp` goes beyond navigation:
with a real registered extension it clicks the Studio **Vérifier** button, waits
for the verified state, clicks **Historique**, and confirms the modal opens.
This test caught and now covers the extension-id bug (`manifest.id` fallback)
that previously left the panel empty.
