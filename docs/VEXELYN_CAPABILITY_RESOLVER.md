# VEXELYN Capability Resolver v1

## Livré

`CapabilityResolver` (crates/syntara-runtime/src/capability.rs) résout l'usage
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
- no HTTP/Git/MCP/connector functional verifiers through their registered tools;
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
HTTP certification still uses an isolated local-loopback operation rather than
the registered HTTP tool. Git, MCP and connectors have no functional
verifier and remain non-verified.

Permission, PolicyEngine and approval decisions are still enforced by
`ToolExecutor`/AgentRuntime after the resolver; they are not yet folded into the
capability decision response.
