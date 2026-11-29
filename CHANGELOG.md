# Changelog

## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Autonomous intelligence engine

### Added

- Deterministic **goal specification** (intent, complexity, constraints,
  success criteria, deliverables, required capabilities, risks, missing
  information, assumptions) persisted per mission and injected into the planner
  as data.
- **Agent selection** with explainable scores/reasons persisted in plan
  version 1, plus a capability coverage report and `mission.capability_gap`
  events.
- **Model route hints** derived from the goal and applied to the planner route.
- **Versioned plans** (`mission_plans`) written by the real planner, exposed
  through the API.
- **Evidence-based verification** (`mission_verifications`): ledger equality,
  tool outcomes, shell exit codes, written files with size/SHA-256 and persisted
  sources; task and mission-level states.
- **Bounded repair** (`mission_repairs`): idempotent tasks below their attempt
  ceiling are retried with the real error in the prompt; non-idempotent
  failures stay fail-closed.
- **Resource-aware concurrency**: `max_parallel` is capped by measured
  `/proc/meminfo` and `/proc/loadavg`, with an explicit
  `mission.resource_limit` event.
- Mission intelligence API: `/missions/{id}/spec`, `/plans`, `/verifications`,
  `/repairs`, `/timeline`.
- **Context engineering**: per-task prompt assembled with a character budget,
  head/tail compression, dependency quotas, working memory (recent repairs and
  completed tasks) and workspace-scoped memory hits.
- **Mission budgets**: the executor refuses to start a batch once the mission
  budget is exhausted (0.0 budget included), fails the mission explicitly and
  emits `mission.budget_exceeded`; `GET /missions/{id}/budget` exposes
  budget/spent/remaining; replanning an exhausted mission is refused (409).
- **Evidence arbitration**: `POST /missions/{id}/arbitrate` compares two task
  executions by their persisted proofs (ledger, exit codes, file SHA-256,
  sources), stores a motivated decision (`mission_arbitrations`), emits
  `mission.arbitrated` and exposes it in the timeline. Ambiguous evidence always
  produces `manual_review`, never an arbitrary vote.
- **Explicit replanning**: `POST /missions/{id}/replan` on a failed or paused
  mission keeps completed tasks, re-plans the remaining work with the failure
  context, validates the merged graph, records a new plan version
  (`source=replan`), resets the mission to ready (report cleared) and emits
  `mission.replanned`.
- **Dynamic model routing**: an agent with no pinned provider/model is routed by
  `ModelRouter` at task execution (`min_context` 4096, tools capability when the
  agent has tools); the decision (`provider_id`, `provider_name`, `model`,
  reason) is stored on the task and emitted as `mission.model_selected`.
- **VRAM-aware concurrency**: `parallel_limit` reads NVIDIA VRAM via
  `nvidia-smi` (60 s cache) and caps at one task when VRAM is ≥ 90% used.
- **Explicit reviewer task**: `POST /missions/{id}/review` appends one task
  depending on every task, chosen with the agent ranking (preferring a
  non-producer), receiving an evidence ledger digest (ledger state, exit codes,
  file SHA-256, source counts) and recorded as plan version v2
  (`source=review_task`).
- **Studio Intelligence view**: goal specification, plan versions with agent
  selection/coverage/route, verification evidence and the mission timeline,
  wired to the real endpoints.

### Tests

- 10 cognitive unit tests (classification, ranking, coverage, route hints,
  evidence, resource caps, repair policy).
- `objective_is_specified_planned_repaired_and_verified`: real mission with a
  deliberate provider failure, bounded repair, approvals, evidence verification,
  ordered timeline and report.

## [0.42.0] — 2026-11-29 — Terminal Command Center

### Added

- Server-side terminal sessions: a PTY survives page navigation, WebSocket
  detach and browser reload; attaching replays a bounded 256 KiB ring buffer
  so the screen comes back exactly as it was.
- Multi-session terminal: tabs, per-session titles (rename), independent
  shells, a hard `terminal.max_sessions` limit and cleanup of sessions that
  nobody is attached to.
- Divisible panes: horizontal and vertical splits with a draggable divider,
  each pane attached to its own PTY, refitted on every layout change.
- Terminal dock: Assistant, Agents (real SSE tool events plus the persisted
  execution ledger), Système, Git & Cargo, Historique.
- Mission follow from the terminal: choose a mission, read its tasks,
  executions and errors, explain its activity through the assistant, cancel or
  resume it through the existing mission routes.
- Linux system monitor: CPU (overall, per core, load, frequency), memory and
  swap, disks by `statvfs`, network rates, thermal/hwmon sensors, NVIDIA GPU via
  `nvidia-smi` (explicitly unavailable when absent) and a process list with
  owner-bound `SIGTERM`/`SIGKILL` behind `confirm: true` and audited.
- Developer integration: Git status/diff/log/branches plus guarded
  stage/unstage/commit/stash actions, and Cargo check/build/test/fmt/clippy/doc
  jobs with real streamed output, exit code and `file:line` diagnostics.
- Terminal assistant: OpenAI-compatible generation/explanation/diagnosis/fix/
  script prompts executed through `AgentRuntime` by a dedicated
  `Terminal Assistant` agent that has **no tools and no permissions**, plus a
  deterministic command risk analyser (delete, overwrite, privilege, network
  fetch piped to a shell, secrets paths, force push, fork bomb, redirections).
- Command palette (`Ctrl/Cmd+Shift+K` inside the terminal, `Ctrl/Cmd+K`
  elsewhere) over implemented actions only.
- Intelligent history: persisted sessions, recorded commands with secret
  masking, command search, and replay of live or closed session buffers.
- Artifact manager: files really written by a successful `fs.write` tool call
  are inventoried with provenance (execution, mission, task, agent), size,
  SHA-256, media type, confinement check, text preview and bounded download.
  A file that disappeared is not claimed; a path outside the allowed roots is
  never listed.
- Terminal → workflow: the last commands of a session become a draft workflow
  whose steps are the new `shell_command` node kind, executed through the
  existing workflow engine and `shell.exec` (PolicyEngine + one-use approval per
  step). Shell operators are refused so composition stays explicit.
- `NodeKind::ShellCommand` in the domain and workflow engine.
- Mission launcher in the terminal: objective, agent, mode, budget, real
  planner call; explicit guidance when no agent or provider exists.

### Fixed

- The terminal over-counted rows and columns because the fit addon measured the
  padded border box; the host no longer carries padding, so the PTY grid matches
  the visible canvas.
- `.xterm-screen { height: 100% }` stretched the screen layer past the last row;
  the geometry now belongs to xterm.
- A fixed `calc(100vh - 245px)` height pushed the shell below the fold; the
  workspace fills the viewport and is recomputed from its real top offset.
- The first `fit()` ran before `onResize` was registered, so dimensions were
  never reported and the first resize frame was dropped. Handlers are
  registered before `open()` and the real size is pushed on attach.
- Recreating a pane for a session that already had an xterm orphaned the
  canvas (black or frozen split); panes are now persistent DOM nodes toggled
  with `display: none`.

### Tests

- New `terminal_command_center` suite: session lifecycle, replay, persistence,
  secret masking, limits, shell/cwd validation, risk classification and
  provider-less assistant degradation.
- New Chromium CDP coverage: tabs, split panes with both PTYs connected and
  fitted, palette, real system percentages, persisted command search, the
  artifacts empty state, workflow creation from typed commands and the risk
  analyser, plus viewport/screen-vs-host geometry assertions.
- Phase S central scenario E2E: a real Rust project in a temporary workspace,
  a real three-task mission (planner → git.status → cargo test → report),
  one approval per sensitive step, a report artifact with provenance, and the
  proof that the agent commands never reach the user PTY.
- Assistant E2E: a local OpenAI-compatible mock answers the assistant question
  through the real provider registry and AgentRuntime; the execution is
  persisted and retrievable.
- New artifact suite and an agent→artifact E2E: a local OpenAI-compatible mock
  emits one `fs.write` call; the test proves no file exists before the
  approval, that the write is executed after approval, that the execution
  ledger records it, and that the artifact appears with its hash and preview.
- Updated `terminal_cdp.mjs` for detach/reattach replay and the new DOM.

## [0.41.2] — 2026-11-29

### Changed

- Chat sources are now a compact, collapsed disclosure: one summary line with
  the source count, expandable in place with a bounded scroll area. Long source
  titles and snippets no longer take over the conversation.

### Fixed

- Replaced native white scrollbars with dark, translucent scrollbars across the
  Studio, including the chat log and sources list.
- Contained long source links and snippets so they cannot create a horizontal
  scrollbar.

## [0.41.1] — 2026-11-29

### Fixed

- Headless Chromium dump-DOM tests now use `--disable-dev-shm-usage`, a
  10-second virtual-time budget and a 20-second process timeout, avoiding
  empty DOM results on resource-constrained CI runners.

## [0.41.0] — 2026-11-28

### Added

- Vendored xterm.js 5.5.0 and the fit addon for a real terminal renderer with
  ANSI colours, Unicode, selection, cursor, scrollback and dynamic resizing.
- Terminal toolbar: reconnect, new session, clear, copy, paste, close and font
  size, plus live connection and dimensions status.
- Agent activity console in Studio, fed by the persisted execution ledger and
  live SSE tool events. It shows agent, mission, task, tool, command, output,
  exit code, duration, errors and final result.
- `GET /executions?limit=` workspace-scoped summaries with parsed tool calls.

### Fixed

- PTY output is sent as binary frames instead of lossy per-chunk UTF-8 strings.
- PTY dimensions are negotiated at WebSocket open and updated with xterm resize.
- Closing a terminal kills the shell plus descendant processes, including
  background jobs, instead of leaving orphans.
- Tool SSE events now carry agent, mission and task correlation identifiers.
- Removed the stale Studio placeholder claiming the PTY was not connected.

### Tests

- Expanded Chromium CDP terminal E2E: prompt, exact output, multiple commands,
  multiline, ANSI, Unicode, Ctrl+C, resize, reconnect, close/new and orphan
  cleanup.
- Added live activity console E2E with a real AgentRuntime execution, a waiting
  approval event, and proof that the user PTY never receives the agent command.

## [0.40.3] — 2026-11-28

### Fixed

- Streaming OpenAI-compatible providers now decode encoded tool names
  (`web__search` → `web.search`) before registry lookup. This fixes every tool
  reporting `unknown tool` in Chat when the selected provider streams.
- Chat tool activity updates only its activity strip and witness instead of
  re-rendering the whole page, removing the flicker during long runs.

### Added

- A small black VEXELYN witness with a whale-fluke tail, animated while the
  agent is reasoning or using tools, with the current activity label.

### Tests

- Added `streaming_tool_call_names_are_decoded_before_execution`.
- Suite: 172 passed, 4 live tests ignored, 0 failed.

## [0.40.2] — 2026-11-28

### Fixed

- CDP tests resolve the browser through `VEXELYN_CHROMIUM`, then fall back to
  `google-chrome`, `chromium` or `chromium-browser`.
- CI sets `VEXELYN_CHROMIUM=google-chrome`, matching the browser available on
  GitHub-hosted Ubuntu runners.

## [0.40.1] — 2026-11-28

### Fixed

- Chromium CDP tests now launch each browser with an isolated
  `--user-data-dir`. Parallel tests no longer race on Chromium's default
  profile, which caused the GitHub Actions test job to fail with refused
  DevTools connections.

## [0.40.0] — 2026-11-28

Autonomous orchestration base: the existing engines now execute through one
runtime and one evidence path.

### Added

- Mission task provenance: required capabilities, selected model, permissions
  and accumulated budget.
- Mission result verification against the persisted execution ledger
  (`verified`, `unverified`, `failed`).
- Fail-closed crash recovery endpoint and Studio action: interrupted executions
  become `uncertain` and are never replayed automatically.
- Chat → Mission handoff from the Studio composer.
- Agent-to-agent delegation proof with independent worker execution.
- Workflow agent nodes, workflow approval pause/resume and scheduler workflow
  proof.
- Studio mission graph and browser approval tests through Chromium CDP.
- Integration audit at `docs/architecture/INTEGRATION_AUDIT.md`.

### Fixed

- Memory search now requires and filters by workspace, including FTS retrieval.
- `ActionRequest.risk` uses the registered tool risk instead of a placeholder.
- Agent delegation is bounded to four concurrent worker executions.

### Security

- Sensitive workflow actions produce no side effect before approval.
- Approval fingerprints remain single-use and parameter-bound.
- Cross-workspace memory contamination is covered by a regression test.

### Validation

- 171 tests passed, 4 live tests ignored, 0 failed.
- `cargo fmt --all --check`, clippy with `-D warnings`, workspace tests and
  release build pass.

## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — DeepSeek web search

### Changed

- `web.search` now uses the DeepSeek Search API and the Vault-backed DeepSeek
  provider key; the DuckDuckGo implementation was removed.

## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio verify click E2E

### Fixed

- Capabilities UI used a non-existent top-level extension id; it now falls back
  to `manifest.id`.

### Added

- Chromium CDP test clicking Vérifier, checking the verified state, clicking
  Historique and confirming the modal opens.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio navigation via CDP

### Added

- Chromium CDP test navigating the real Studio to the Capabilities page.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio root response test

### Added

- HTTP test proving the axum root serves the VEXELYN Studio HTML.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio browser smoke

### Added

- Headless Chromium smoke test loading the real Studio assets.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Real Chromium API E2E

### Added

- Headless Chromium test loading a page from the real axum server and rendering
  an authenticated capability API response.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Connector functional proof

### Added

- Connector capability verification via a real policy/approval-gated request,
  with fingerprint-bound 24h proof and verified-state diagnostics.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP gateway capability certification

### Added

- `tool.mcp.execute` verifies the registered MCP gateway; per-tool proofs remain
  enforced at execution.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP proof enforcement in agent gateway

### Added

- `mcp.call` refuses execution without a valid, unexpired, fingerprint-matched
  functional proof.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Expired MCP proof reporting

### Added

- MCP capability diagnostics report expired functional proofs distinctly.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP functional verification

### Added

- MCP per-tool verification via a real policy/approval-gated call, with
  fingerprint-bound 24h proof history and verified-state reporting.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP agent gateway

### Added

- Registered `mcp.call` tool backed by McpManager, executed only through
  ToolExecutor policy/approval.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Local OAuth flow test

### Added

- PKCE OAuth authorization-code flow against a local token endpoint, storing the
  token in an isolated test Vault.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP success audit

### Added

- Successful MCP calls emit an `mcp.call_completed` audit event without
  arguments or secrets.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP schema-change test

### Added

- Integration test proving reconnect detects a changed stored MCP tool schema
  and flags re-verification.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP schema change detection

### Added

- Reconnect detects MCP tool/schema changes and flags prior proofs for
  re-verification.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio MCP/connector diagnostics

### Added

- Capabilities page lists discovered MCP tools and connector states from the
  real backend APIs; no browser E2E was run.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP schema fingerprint

### Added

- MCP capability diagnostics include a deterministic schema fingerprint, still
  non-certified/non-executable.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Approval invariant tests

### Added

- Domain tests rejecting changed parameters, expired approvals and consumed
  approvals.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — openat2 for filesystem read/write

### Added

- Linux `openat2` confinement for fs.read/fs.write with RESOLVE_BENEATH,
  NO_SYMLINKS and NO_MAGICLINKS.

- fs.list/fs.delete now use secured directory handles and `unlinkat`.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Connector approval flow test

### Added

- Local HTTP connector test proving approval blocking, approval, execution and
  consumption through the real API.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Connector request policy

### Fixed

- Connector requests no longer bypass PolicyEngine; deny and require-approval
  are enforced, with durable approvals and consumption.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP approval flow test

### Added

- Integration test proving MCP call blocked pending approval and executed once
  approved through the real mock MCP server.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP approval consumption

### Added

- MCP call accepts an approved `approval_id`, validates fingerprint/workspace,
  executes, then marks the approval executed or failed.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Durable MCP approval request

### Added

- `mcp.call` creates a durable Approval request on require-approval and returns
  its id, without executing the call.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Policy fields in capability decisions

### Added

- Agent capability resolution includes real PolicyEngine preview fields
  (`policy_allowed`, `approval_required`, `approval_granted`, reason).
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP call policy enforcement

### Fixed

- MCP call no longer bypasses PolicyEngine: deny and require-approval states
  block execution before the MCP client is invoked.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — MCP/connector capability diagnostics

### Added

- Workspace-scoped MCP and connector capabilities endpoints with explicit
  non-certified/requires-user-action states.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Policy precheck

### Added

- ToolExecutor::policy_preview and AgentRuntime policy precheck before tool
  execution, sharing the same permission/PolicyEngine path.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Git write certification

### Added

- Functional probe for `tool.git.write` using temporary branch create, add,
  commit, checkout and restore through real git tools.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Real Git tools

### Added

- Native git.status/diff/log/branch list/branch create/add/commit/checkout/
  restore tools with bounded output, timeout and path validation.
- `tool.git.read` capability probe and `git.read`/`git.write` permissions.

### Limits

- Git write tools are not functionally probed; MCP/connector verifiers remain
  absent; PolicyEngine/approval state is not yet in the resolver response.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Deterministic revocation test

### Added

- Gated-provider integration test proving revocation between run start and
  tool execution blocks fs.write.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — HTTP tool certification and symlink fix

### Added

- HTTP capability verification through the real `http.fetch` tool.
- Traversal/symlink escape regression test and 90-day capability-history retention.
- Fallback candidate capability filtering and test.
- Concurrent verification integration test.

### Fixed

- Absolute-path validation canonicalized only lexically, allowing a symlink
  inside an allowed root to read outside it.

### Limits

- Git/MCP/connectors still have no functional verifier; PolicyEngine/approval
  state is not embedded in resolver decisions; browser E2E not run.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Real terminal certification

### Added

- `terminal.exec` verification now drives the registered shell tool, checks
  output and confirms interpreter refusal.
- Integration test `ecosystem_terminal_capability_uses_real_tool_probe`.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Real filesystem certification

### Changed

- Filesystem capability probes now invoke the real registered tools inside the
  configured allowed root, with cleanup.
- Removed the independent temporary-directory filesystem probe.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Capability context API and states

### Added

- Explicit verification states (`unknown`, `verified`, `failed`, `expired`,
  `invalidated`, `unsupported`) and structured blocking reasons.
- `GET /api/v1/agents/{id}/capabilities` contextual resolution with workspace
  enforcement.
- Extension capability state in diagnostics and Studio.
- Runtime test asserting the agent capability decision.

### Limits

- Probes do not yet traverse the real ToolExecutor handlers; fallback,
  concurrency, Git/MCP/connector and browser E2E remain incomplete.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — GitHub base page

### Changed

- Rewrote the repository landing page for VEXELYN: product positioning,
  capability table, Capability Engine path, security model, installation,
  architecture and factual limits.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Functional probes and capability Studio

### Added

- Functional filesystem/terminal/local-HTTP probes for capability verification.
- Persistent capability verification history table and API.
- Studio Capabilities page with real backend verification and history actions.

### Limits

- Git/MCP/connector functional verifiers and fallback tests remain absent.
- Filesystem probe does not exercise tool allowed roots.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Capability TTL and diagnostics

### Added

- Direct TTL-expiry runtime test: expired verification blocks fs.write.
- Capability diagnostics endpoint metadata (verified/fingerprint/expiry).
- ModelRouter pre-filters performance is covered by a direct test.

### Not delivered

- Functional per-category verifiers (filesystem/terminal/HTTP/Git/MCP).
- Studio capability panel, resolution API, fallback-compatibility tests.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Capability verification invalidation

### Added

- SHA-256 capability fingerprint over extension manifest/version/tool/runtime,
  24h TTL and invalidation test via extension version change.
- `verified_at`, `expires_at`, `fingerprint`, `verification_type` storage.
- Explicit capability verification API metadata and extension capability
  diagnostics endpoint.
- Runtime test proving unverified capability refusal and post-version-change
  invalidation.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Capability verification and model pre-filtering

### Added

- Explicit capability verification endpoint with timestamp/source/version.
- `verified` is no longer set by tool registration alone.
- RouteRequirements streaming/embeddings/structured-output pre-filters and test.

### Not delivered

- Full capability resolution API/UI, provider functional probes, direct model
  capability persistence.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — CapabilityResolver v1

### Added

- Central CapabilityResolver for agent tools with declared/verified/available/
  authorized/executable decisions.
- Verified capability persistence in `ecosystem_capabilities`.
- AgentRuntime tool enforcement uses the resolver before ToolExecutor.
- ModelRouter post-resolution capability validation (tools, vision, streaming).
- Tool capability mapping tests.

### Not delivered

- Capability resolution API and Studio view.
- Explicit verification endpoint/provider probes.
- Persisted verified model capability registry in ModelRouter.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — VEXELYN identity

### Changed

- Visible product identity renamed to VEXELYN across Web Studio, Desktop,
  packaging metadata, README and docs.
- Brand palette moved to anthracite/graphite/coral/gold.
- New VEXELYN wordmark and application icon; legacy VEXELYN logo preserved.

### Preserved

- crate and binary names, SQLite identifiers, API paths, `VEXELYN_*` env vars,
  package/service filenames and installed data compatibility.

### Missing

- supplied cat mascot image was not available; no substitute mascot invented.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Runtime fail-closed and cross-workspace proof

### Added

- Real SQLite permission-row corruption test proving fail-closed execution.
- Two-AppState runtime test proving workspace A writes while B is refused.

### Closure

- B.1 critical runtime guarantees (fail-closed storage, cross-workspace runtime
  enforcement) are demonstrated. Non-blocking limitations remain documented.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Multi-workspace isolation proof

### Added

- `build_state_with_workspace` and `Database::create_workspace` for isolated
  builds sharing one SQLite database.
- API isolation test across two workspaces: cross-extension lookup, cross-agent
  attachment, permission visibility and independent revocation.

### Not verified

- Cross-workspace runtime execution, SQLite read failure fail-closed, approval
  cross-workspace, full lifecycle in one test.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Runtime refusal audit

### Added

- AgentRuntime writes `permission.check_failed` audit events for ecosystem
  denials (inactive extension, undeclared or ungranted permission).
- Runtime test asserts the refusal audit event.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Runtime disable and approval refusal proofs

### Added

- Same-agent runtime test after extension disable.
- Approval rejection and already-processed approval reuse tests.

### Not verified

- Multi-workspace isolation and SQLite read failure.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Runtime tool permission proof

### Added

- Integration test traversing AgentRuntime, ecosystem enforcement, ToolExecutor
  and a real `fs.write` handler with a local HTTP provider tool call.
- Authorized file effect, denied file absence and same-agent revocation proof.

### Not verified

- Disabled extension during execution, multi-workspace isolation, SQLite read
  failure.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Permission approval verification

### Added

- Integration test for persistent approval -> grant -> revoke -> SQLite rebuild.

### Fixed

- Permission upsert now updates the serialized `data` JSON, so revocation is
  observed after reload/rebuild.

### Not verified

- Runtime tool execution/denial, extension-disable during mission,
  multi-workspace and storage-error tests.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Persistent permission approvals

### Added

- `RequireApproval` creates a durable `Approval` for `ecosystem.permission`.
- Approval endpoint grants exactly the approved extension/permission after
  workspace, active-extension and declaration checks.
- Audit events for approval request/grant.

### Not delivered

- Approval grant/reject integration test, runtime tool-effect test,
  multi-workspace tests, storage-error refusal test.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Permission runtime enforcement

### Added

- Optional `Agent.ecosystem_extension_id` with API validation (extension must be
  registered and active).
- Runtime check before every mapped tool call: active extension, declared
  permission, persisted granted permission, expiry.
- File, terminal, network and MCP/plugin permission mapping.

### Not delivered

- Persistent human approval requests for `RequireApproval`.
- ModelRouter capability verification, capability resolver, scopes.
- Runtime integration test with an actual tool call and extension.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Ecosystem Tranche B (partial)

### Added

- `ecosystem_permissions` migration and storage.
- Permission request endpoint using the existing PolicyEngine.
- Grant/deny/approval-required outcomes, revocation and audit events.
- API to list extension permissions.

### Not delivered

- Capability verification/resolver, AgentRuntime/tool/ModelRouter enforcement,
  permission scopes, persistent approval flow, Studio/CLI.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Ecosystem Foundation Tranche A

### Added

- Typed extension manifest/record/status contracts and validation.
- SQLite `ecosystem_extensions` and `ecosystem_capabilities` registry.
- API register/list/get/validate/activate/disable/delete and capability lookup.
- Dependency presence/version/cycle checks; workspace isolation.
- Two API lifecycle tests.

### Not delivered

- Granted permissions/PolicyEngine integration.
- Runtime adapters (AgentRuntime, ModelRouter, tools, MCP, connectors).
- Studio Ecosystem UI, CLI, package signing/install execution.
- Capability verification.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Runtime fallback (partial)

### Added

- `complete_with_fallback` used by the non-streaming AgentRuntime path.
- Ordered fallback routes resolved through the existing ModelRouter with the
  same capability requirements.
- Up to three attempts per model with 250/500 ms backoff, cancellation checks
  and attempt records in `model_snapshot.attempts`.

### Not delivered

- Typed error classification, structured Retry-After, streaming fallback,
  attempts SQLite table/API, deterministic fallback HTTP tests.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — HTTP overrides and frontend serialization tests

### Added

- Agent override HTTP capture in the local-provider integration test.
- `web/assets/agent-form.js`, used by Studio, with explicit/inherited
  serialization.
- Six Node frontend tests covering inheritance, single/multiple overrides,
  return to inheritance, legacy explicit agents and profile changes.

### Limitations

- No DOM/browser E2E test; frontend tests cover the serialization module used by
  the form, not rendered controls.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Studio inheritance and snapshot/payload

### Added

- Studio per-field "Personnaliser" controls; inherited fields are no longer
  serialized as explicit agent parameters.
- `parameters_explicit=false` permits returning an agent to profile inheritance.
- Snapshot/payload parameter comparison in the HTTP capture test.

### Limitations

- No HTTP test for agent-level overrides yet.
- No provider compatibility matrix.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Profile → provider payload proof

### Added

- HTTP capture integration test proving profile generation parameters reach the
  OpenAI-compatible request body.
- Per-field `parameter_overrides` on agents; runtime merges profile fields
  individually when not overridden.
- `reasoning_effort` forwarded to the OpenAI-compatible payload.

### Limitations

- Agent Studio form still sends full parameters, so profile inheritance is
  bypassed for agents saved through the form unless overrides are supplied by
  API clients.
- No agent-override HTTP test and no provider compatibility matrix test.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Profile parameters and resolution audit

### Added

- Completion requests carry `top_p`, frequency/presence penalties and
  reasoning effort to providers.
- Profile generation parameters are merged into the effective agent only when
  the agent has no explicit parameters.
- Snapshots include profile name, updated-at version and SHA-256 fingerprint.
- Studio profile form exposes temperature, top_p and max tokens.

### Limitations

- No test proves provider receives profile temperature; snapshot assertions
  cover model/profile/fingerprint only.
- Fallback, multi-agent mission tests and E2E remain pending.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Model Profiles v2.1

### Added

- Persistent `model_profiles` table and JSON profiles.
- Profile CRUD, duplicate endpoint and deletion guard when agents reference it.
- Built-in profiles seeded once per workspace.
- Runtime profile resolution: mode/provider/model/fallbacks/capabilities are
  inherited from the profile only when absent on the agent.
- Execution snapshot includes the profile id.
- Studio profile page and agent profile selector.
- API test `model_profile_crud_and_duplicate`; deterministic runtime test now
  exercises a fixed profile and checks the snapshot.

### Limitations

- Fallback execution still not attempted.
- Profile generation parameters are not merged into the completion request.
- No multi-agent mission test or browser E2E.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Agent Model Management v2 (partial)

### Added

- Immutable-per-execution `model_snapshot` in `ExecutionState`, populated when
  the router resolves the provider/model.
- `GET /api/v1/executions/{id}` returns the execution and its snapshot with
  workspace isolation.

### Not delivered

- Model profile persistence/CRUD and profile-based resolution.
- Runtime fallback attempts and typed fallback error classification.
- Multi-agent mission/parallel deterministic tests.
- Studio profile management and snapshot display.
## [Unreleased]

### App Ecosystem (branche feat/universal-app-ecosystem)

- **App Registry** (migration 0017) : fiches persistantes, versions, événements,
  recherche, favoris, états lifecycle.
- **API `/ecosystem/apps`** : connecteur REST réel via ConnectorManager, import
  OpenAPI déterministe, enregistrement extensions/plugins/MCP, test de connexion,
  capacités avec l'outil d'exécution réel, enable/disable, désinstallation propre
  (connecteur/extension/plugin + secret Vault créé par l'app).
- **`/ecosystem/overview`** : compteurs réels (apps, connecteurs, extensions,
  plugins, MCP, échecs) et événements récents.
- **Capability bridge** : les applications connectées et leurs capacités sont
  injectées dans le prompt système de l'agent (plafonné, traitées comme données),
  exécutées par `connector.request` sous PolicyEngine/approbation, et retirées
  automatiquement après désinstallation ; `/agents/{id}/capabilities` expose
  `applications`.
- **Extension Validation Engine** : niveaux unverified → manifest_validated →
  security_checked → integration_tested → certified (signature requise), calculés
  uniquement sur les contrôles réellement passés, persistés (`0018`).
- **Ecosystem Intelligence** : `GET /ecosystem/intelligence` — diagnostics
  explicables, recommandations sans installation automatique, couverture des
  capacités connectées.
- **Discover/Marketplace unifié** : `GET /ecosystem/discover` et
  `POST /ecosystem/discover/{id}/install` réutilisent `MarketplaceManager` ;
  seuls les plugins signés sont installables, l'installation crée la fiche d'app.
- **Retry borné connecteur** : GET/HEAD relancés jusqu'à 2 fois sur 502/503/504
  ou erreur réseau (backoff 100/200 ms), POST jamais rejoué ; test serveur qui
  répond 503 deux fois puis 200.
- **Rate limit connecteur** : `min_interval_ms` appliqué par le manager avec
  refus explicite, persistance au manifeste et à l'import, expiration testée.
- **Quarantaine** : `POST /apps/{id}/quarantine|restore` désactive réellement le
  connecteur/l'extension/le plugin, rend les capacités non exécutables et retire
  l'app de la découverte agent ; la restauration exige un nouveau test.
- **GraphQL** : `POST /apps/{id}/graphql` (query/variables, chemin configurable)
  exécuté via le chemin politique/approbation existant, avec événement d'app.
- **Recommandations marketplace** : l'intelligence propose les extensions
  signées du catalogue non installées, sans installation automatique.
- **E2E OAuth multi-comptes** : deux comptes réellement autorisés via provider
  local, isolation des connecteurs/jetons, défaut et révocation par compte.
- **Validation finale** : 296 tests exécutés (0 échec, 4 ignorés
  préexistants), clippy workspace propre, release build OK, CDP étendu aux
  écrans Marketplace/Connecteurs/Plugins/MCP/Assistant.
- **Hardening DNS WebSocket** : connexion épinglée sur l'adresse validée
  (Host/SNI d'origine), plus de TOCTOU ; revalidation à chaque reconnexion ;
  tests d'épinglage/reconnexion.
- **Watchdog runtime autonome** : arrêt à expiration sans aucun appel, état
  persistant et audit ; test plugin réel dédié.
- **Runtime quotas réels** : profils restricted/standard/trusted/development,
  prlimit RAM/CPU, timeout d'init, watchdog `max_runtime_seconds`, vue `enforced`
  (appliqué vs configuré), test plugin réel sous bwrap+prlimit.
- **Studio Écosystème étendu** : onglets Accounts, WebSocket, SSH, Security
  Center, Runtime Monitor, Certification, branchés sur les API réelles (CDP).
- **CLI étendue** : comptes, analyse de répertoire, scans, WebSocket, SSH,
  runtime, certification, quarantaine/restauration.
- **SSH Connector Engine** : OpenSSH strict (`StrictHostKeyChecking=yes`,
  known_hosts obligatoire, aucune confiance automatique), clé privée Vault en
  fichier 0600 temporaire, allow-list de commandes, timeout, historique
  `0024_ssh_hosts`, API + politique/approbations ; réseau local PARTIAL (pas de
  sshd disponible).
- **WebSocket Connector Engine** : sessions bornées (max 32), ws/wss TLS,
  auth Vault, validation SSRF, limite de taille, heartbeat, fermeture,
  reconnexion explicite, API + PolicyEngine/approbations, persistance
  `0023_ws_sessions`, tests serveur local + API.
- **Security Analysis Engine** : analyse manifeste/statique (motifs JS/Python/
  shell), dépendances (Cargo.lock/package-lock/yarn/pnpm), avis **locaux**
  importables, score explicable, décision `block` avec quarantaine automatique,
  rapports persistés (`0022_security_analysis`) et niveau de certification basé
  sur les contrôles réellement exécutés.
- **Comptes enrichis** (`0021_app_account_metadata`) : identité distante,
  display, propriétaire, scopes, dates, compte par défaut, disconnect et
  révocation avec statut persisté ; tests dédiés.
- **Analyse statique légère** : la validation signale les méthodes destructives
  (DELETE/PUT/PATCH) et les permissions sensibles, sans bloquer l'installation.
- **Comptes multiples** : `/apps/{id}/accounts` crée un connecteur + secret
  Vault dédiés par compte, avec OAuth start par compte et suppression propre ;
  migration `0020_app_accounts`.
- **Génération de squelette** : `vexelyn plugin new <nom> <dir>` crée un plugin
  MCP stdio fonctionnel (`hello.echo`), validé et packagé ensuite.
- **Packaging plugin** : `vexelyn plugin pack` produit une archive tar.gz
  déterministe + SHA-256, refuse symlinks et manifestes invalides ; test
  d'extraction réelle dans le crate plugins.
- **Validation locale de plugin** : `vexelyn plugin validate <dir>` vérifie le
  manifeste, l'entrypoint et calcule le checksum ; exemple de manifeste corrigé
  au format réel (`plugin.json`).
- **Sauvegarde en masse** : `GET /apps/export` (`vexelyn.apps/v1`) et
  `POST /apps/import-bulk` (connecteurs recréés, extensions réenregistrées,
  erreurs par entrée), testés par cycle export → désinstallation → import.
- **CLI manifeste** : `vexelyn ecosystem list|validate|import|export` et
  `POST /apps/validate` (validation sans installation ni réseau).
- **API key en header** : `api_key_header` (ex. `X-API-Key`) envoyé depuis le
  Vault au lieu de `Bearer`, conservé à l'import ; le test de connexion échoue
  désormais sur HTTP >= 400 au lieu de considérer un 404 comme connecté.
- **Révocation OAuth** : `POST /apps/{id}/oauth/revoke` appelle l'endpoint de
  révocation du provider quand il est configuré, supprime le secret du Vault et
  repasse le connecteur en non configuré ; E2E avec provider local.
- **Refresh OAuth explicite** : `POST /apps/{id}/oauth/refresh` force l'échange
  `refresh_token`, remplace le token au Vault et permet les appels suivants ;
  E2E avec provider local qui n'accepte que le token rafraîchi.
- **OAuth callback vérifié** : E2E avec provider local (code exchange → Vault →
  appel connecteur authentifié), token jamais rendu.
- **MCP read/get** : `resources/read` et `prompts/get` exposés par l'API, en
  plus de la découverte.
- **MCP ressources/prompts** : découverte `resources/list` et `prompts/list`
  exposée par `GET /mcp/servers/{id}/resources|prompts` (lecture seule).
- **Édition de l'allow-list MCP** : `POST /apps/{id}/allowed-tools` (tri,
  dédoublonnage, liste vide = tous), effet immédiat côté manager, manifeste mis
  à jour, événement ; bouton Studio dans la modale capacités.
- **OAuth par application** : `POST /apps/{id}/oauth/start` délègue au
  `ConnectorManager` (PKCE + state), secret client optionnel stocké au Vault ;
  l'URL d'autorisation n'expose jamais de secret. Callback/refresh restent ceux
  des connecteurs existants.
- **GitHub reference manifest** : `docs/ecosystem/examples/github-app.json`
  (GitHub REST lecture) importable ; l'import préserve désormais le type
  d'authentification déclaré, donc l'absence de credential Vault est signalée
  honnêtement (niveau plafonné à `manifest_validated`).
- **MCP allow-list visible** : les capacités d'app MCP exposent `allowed`,
  `executable` et la raison ; un outil hors allow-list n'est jamais marqué
  exécutable.
- **MCP per-tool allow-list** : `allowed_tools` par serveur, refus Forbidden des
  outils non listés dans le manager ; l'appel API reste soumis à la politique.
- **Import/export de manifeste** : `GET /apps/{id}/export` (`vexelyn.app/v1`,
  sans secret) et `POST /apps/import` (connecteur recréé, extension enregistrée,
  formats/kind invalides rejetés).
- **Studio Écosystème vérifié en CDP** : test Chromium réel (données réelles,
  actions test/vérification, absence de valeurs fictives).
- **App Builder IA** : `POST /ecosystem/builder/draft` (AgentRuntime réel, prompt
  strict, extraction JSON, validation) ; brouillons persistés (`0019`) ;
  installation uniquement après `accept_permissions`, rejet explicite possible.
- **SDK/exemples** : `docs/ecosystem/PLUGIN_SDK.md` + 3 manifestes d'exemple.
- **Studio « Écosystème »** : vue Overview + registre, formulaire connecteur REST,
  import OpenAPI, test, capacités, favoris, activation/désactivation, désinstallation. — Agent Model Management

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Per-agent `model_mode`: inherit, fixed, automatic, quality, speed, economy.
- Per-agent `required_capabilities`, `fallback_models` storage and validation.
- Central resolver `agent_route_requirements`: fixed/inherit retain provider/model,
  automatic clears them, vision/tools/long_context/local constrain routing.
- Runtime now routes every agent execution through the resolver.
- Studio agent form: selection mode, provider, real model selector filtered by
  provider.
- Unit test for resolver behavior and fixed-mode deterministic execution.

### Limitations

- Profiles are not persisted or exposed; no profile CRUD.
- Fallbacks are stored/validated but not yet attempted by the runtime.
- Quality/Speed/Economy currently map to automatic routing; no latency/cost
  telemetry-based ranking.
- No per-execution immutable resolution snapshot beyond existing message
  metadata.
- No browser E2E.
## [0.39.10.1] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- `0007_attachment_shared_storage.sql`: removes the `storage_name` UNIQUE
  constraint so multiple attachment rows can reference one physical file.
- Shared-file branch deletion test: deleting one branch removes only its
  reference; the sibling reference and physical file survive; GC removes zero.
- GC hardening: storage-name allowlist, symlink/non-file skip, invalid and
  failed counters, filesystem deletion errors no longer abort the scan.

### Limitations

- No test for hash mismatch/empty/truncated/large file policy.
- No filesystem failure injection or rollback simulation.
- GC remains orphan-scan based; no quarantine table.
- No browser E2E.

### Tests

- 104 tests total: 100 run by default, 4 ignored live tests.
## [0.39.10] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Transactional branch deletion removing branch-scoped messages and attachment
  rows, with active-branch fallback.
- Refusal to delete the last branch, a branch with children, or a branch from
  another conversation.
- Studio delete action with explicit consequences and confirmation.
- Orphan attachment garbage collector (`POST /storage/gc`) and per-file reference
  count check before physical deletion.
- API test for deleting a fork, preserving the initial branch, and refusing to
  delete the last branch.
- Idempotent orphan GC test.

### Limitations

- No explicit attachment GC test for shared/orphan/missing/hash-error cases.
- No filesystem failure injection or transaction interruption test.
- Branch deletion is not cascading: children must be removed first.
- No browser E2E or restart process test.
- Multimodal regeneration and DOCX/XLSX/PPTX/OCR remain pending.
## [0.39.9.1] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Deterministic context-aware provider responses allow verifying the exact
  history sent by branch continuation.
- Integration assertions: continuing on the initial branch contains the first
  response and not the variant response; continuing on the variant contains the
  variant response and not the first.
- Legacy pre-0006 migration test: applies the real 0001–0005 schema, inserts a
  conversation with two messages, runs the project migrations, and verifies the
  initial branch, active branch, message association and readable history.

### Tests

- 103 tests total: 99 run by default, 4 ignored live tests.
## [0.39.9] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Regeneration no longer deletes the previous assistant response.
- A regeneration creates a new branch forked at the originating user message,
  copies the prior branch history and inserts the new response into that branch.
- The previous branch and its response remain accessible through the branch bar.
- Studio shows a variant count when multiple branches share a fork message.
- Continuation uses the active branch, so selecting an earlier variant changes
  the context used by subsequent messages.
- Deterministic in-process provider (`deterministic.invalid`) and integration
  test producing two distinct responses, switching branches and reading both.

### Limitations

- No deterministic provider-backed test of two completed regenerated variants;
  without a provider, regeneration creates the branch but no assistant message.
- Regeneration does not reconstruct image/document payloads.
- No pre-0006 migration test or browser E2E.
- Branch deletion still leaves messages.
- DOCX/XLSX/PPTX/OCR absent.
## [0.39.8] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Studio branch bar: active branch selector, branch count, parent/fork
  indication, archive/restore controls and a branch comparison modal.
- Branch selection calls `PUT /active-branch`, reloads branch messages and
  preserves active selection after reload.
- Comparison uses the common message prefix before the fork instead of
  positional comparison of unrelated arrays.
- Archiving the active branch moves the active pointer to its parent/initial
  branch before archiving.
- Studio edit reloads the new forked branch created by the backend.

### Limitations

- No Playwright/browser E2E test.
- No pre-0006 migration test on a hand-built database.
- Branch deletion UI remains unavailable; backend deletion still leaves branch
  messages.
- Response variants/regeneration branching absent.
- DOCX/XLSX/PPTX/OCR absent.

### Tests

- 101 tests total: 97 run by default, 4 ignored live tests.
## [0.39.7] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- SQLite migration `0006_branches.sql`: `branches` table, `messages.branch_id`,
  `conversations.active_branch_id`, initial branch for every existing
  conversation, message association and active branch.
- Branch store operations: create/get/list, set active, archive/restore, delete,
  branch-scoped message listing.
- Branch API: list/create branches, branch messages, active branch, archive,
  restore, delete.
- Editing a user message now creates a new branch, copies the preceding context,
  inserts a new message version and keeps the original branch untouched.
- Conversation/message reads and prompt history use the active branch.
- Integration test proving original branch retains five messages and the fork
  contains the two-message context.

### Limitations

- Regeneration still replaces the last response; no response variants yet.
- No frontend branch navigation UI.
- Branch deletion does not yet remove its messages; deletion rules need
  completion.
- Migration has not been tested against a hand-built pre-0006 database.
- No browser E2E, no isolated process restart.
- DOCX/XLSX/PPTX/OCR absent.

### Tests

- 101 tests total: 97 run by default, 4 ignored live tests.
## [0.39.6] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Integration test rebuilding `AppState` against the same temporary data
  directory: conversation and durable attachment survive the rebuild, SHA-256
  is preserved.

### Not delivered

- No branch/version schema: edit/delete still remove later messages.
- No real browser E2E suite.
- No isolated server process restart test or execution recovery after crash.
- Multimodal regeneration remains incomplete.
- DOCX/XLSX/PPTX/OCR remain absent.

### Tests

- 99 tests total: 95 run by default, 4 ignored live tests.
## [0.39.5] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Client-generated execution IDs passed to the chat run endpoint, available
  before the provider call returns.
- Per-execution cancellation flags in `AgentRuntime`; `cancel` marks the exact
  execution, checks run at loop/stream boundaries, and late responses are not
  persisted as completed.
- Functional Studio **Arrêter** button targeting the prepared execution ID.
- Streaming loop aborts consumption and returns a cancelled outcome.

### Limitations

- Non-streaming provider HTTP requests cannot always be physically aborted;
  the local task stops consuming and does not persist a late completion.
- No branch/version model: editing/deleting still removes later messages.
- Regeneration does not reconstruct multimodal attachments.
- No browser E2E and no isolated restart test.
- DOCX/XLSX/PPTX/OCR remain absent.
- DeepSeek HTTP 401 remains external.

### Tests

- 98 tests total: 94 run by default, 4 ignored live tests.
## [0.39.4] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- `PUT /api/v1/messages/{id}` edits a user message, persists the new content
  and removes later messages to keep the branch coherent.
- `DELETE /api/v1/messages/{id}` removes the target and later messages, and
  cleans their attachments.
- `POST /api/v1/conversations/{id}/regenerate` removes the last assistant
  response and regenerates it from the preceding user message.
- `POST /api/v1/executions/{id}/cancel` records cancellation through the
  existing AgentRuntime.
- Studio actions: Modifier, Supprimer, Régénérer.
- API regression test for edit/delete.

### Limitations

- Cancellation is persisted at execution state level but does not physically
  abort an in-flight provider HTTP request; no stop button is shown in Studio
  because no execution id exists before the synchronous run returns.
- Regeneration does not rebuild previous image/document payloads.
- No browser E2E suite and no isolated service-restart test.
- DOCX/XLSX/PPTX/OCR remain absent.
- DeepSeek 401 remains an external credential problem.

### Tests

- 98 tests total: 94 run by default, 4 ignored live tests.
## [0.39.3] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Real PDF upload and text extraction with `pdf-extract` 0.7.12.
- PDF page markers (`--- Page N ---`), 10 MB and 100-page limits, invalid
  signature/encrypted/corrupt errors and `needs_ocr` status for empty text.
- PDF accepted by the Studio attachment picker and sent as base64.
- SHA-256 verification on attachment download.
- Persisted document text and images are re-injected into later chat turns:
  last 8 attachments, 30k characters of document context, last 3 images.
- API test using a real generated PDF fixture with page text.

### Limitations

- DOCX/XLSX/PPTX/RTF/ODT/ODS/HTML extraction remains unimplemented.
- OCR is not implemented.
- No service-restart integration test; no browser E2E.
- Message editing, regeneration, deletion and generation cancellation remain
  unimplemented.
- DeepSeek provider key still returns HTTP 401; not changed.

### Tests

- 97 tests total: 93 run by default, 4 ignored live tests.
## [0.39.2] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Durable attachment storage in `attachments/` under the VEXELYN data directory,
  with a SQLite `attachments` table (migration `0005_attachments.sql`).
- Attachment metadata: original name, sanitized storage name, MIME type, size,
  SHA-256, conversation/message links, extraction status and timestamp.
- Authenticated endpoints:
  - `GET /api/v1/conversations/{id}/attachments`
  - `GET /api/v1/attachments/{id}`
  - `DELETE /api/v1/attachments/{id}`
- Conversation deletion removes associated attachment rows and files.
- Chat displays durable attachments with download links after reload.
- API test covering storage, sanitized name, download content and linking.

### Limitations

- PDF and office document extraction remain unimplemented.
- Previous images are not re-injected from persisted attachments into later
  turns.
- Message editing, regeneration, deletion, generation cancellation and browser
  E2E tests remain unimplemented.
- No real multimodal/provider call was validated (DeepSeek key returns 401).

### Tests

- 96 tests total: 92 run by default, 4 ignored live tests.
## [0.39.1] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- PNG/JPEG/WebP image input, preview, multi-image support and clipboard-compatible
  file selection.
- Real image validation: MIME allowlist, size limit, base64 decoding and magic
  byte checks.
- OpenAI-compatible multimodal `image_url` content parts and Anthropic image
  source blocks.
- Vision-aware routing (`needs_vision`) and a backend check that refuses images
  for a text-only selected model.
- Tests for multimodal payload construction and invalid image signatures.

### Limitations

- Attachments (text and images) are still not durably stored as files; only
  message metadata is persisted.
- PDF/DOCX/XLSX/PPTX extraction is not implemented.
- Message editing, regeneration, deletion, generation cancellation and browser
  E2E tests remain absent.
- No real multimodal provider call was validated because the configured
  DeepSeek key returns HTTP 401.

### Tests

- 95 tests total: 91 run by default, 4 ignored live tests.
## [0.39.0] — 2026-11-28

Branch: `feat/v0.39-product-experience` (local; not pushed or released)

### Added

- Chat conversation history is now sent to the agent (last 40 user/assistant
  messages), instead of only the current prompt.
- Per-conversation provider/model selection, overridable per request and
  persisted in the conversation.
- Model selector in the Assistant composer backed by configured providers and
  models; unavailable models are disabled.
- Text/code/JSON/CSV/Markdown attachments: client-side selection, drag/drop,
  size/type limits, preview chips, backend validation and prompt inclusion.
- Message copy action; assistant messages display the selected model.
- Attachment metadata displayed on conversation messages.
- Conversation search and rename (`PUT /conversations/{id}`).
- API test for unsupported attachment rejection.

### Limitations

- Images and PDFs are rejected by the backend in this branch; multimodal image
  payloads and PDF extraction are not delivered.
- Regeneration, message editing/deletion and conversation rename/search are not
  delivered.
- No browser E2E test suite.
- Attachments are not persisted as files or linked as durable entities; they
  are sent as message content and only metadata is stored.

### Tests

- 93 tests total: 89 run by default, 4 ignored live tests.
## [0.38.2] — 2026-11-28

### Added

- `DELETE /api/v1/conversations/{id}` deletes a conversation and its messages
  transactionally.
- Studio Assistant and Conversations pages expose a delete action with
  confirmation; deleting the active conversation clears the chat view.
- API regression test for deletion and subsequent 404.

### Tests

- 92 tests total: 88 run by default, 4 ignored live tests.
## [0.38.1] — 2026-11-28

### Fixed

- Provider tool names are encoded to `[a-zA-Z0-9_-]` at the OpenAI-compatible
  and Anthropic boundaries (`fs.list` → `fs__list`) and decoded from responses.
  DeepSeek and strict OpenAI-compatible endpoints no longer reject VEXELYN's
  dotted tool names with HTTP 400.
- Added regression test for tool-name encoding/decoding.

### Tests

- 91 tests total: 87 run by default, 4 ignored live tests.
## [0.38.0] — 2026-11-28

Branch: `feat/v0.38-production-hardening`  
Base: v0.37.0 (`41787ed`)

### Security

- Plugin sandbox now uses `bwrap --clearenv` and `--cap-drop ALL` so host
  environment variables and capabilities are not inherited.
- Remote SSH uses `StrictHostKeyChecking=yes`; unknown hosts fail explicitly.
- Computer API actions write an audit event (`computer.action`) without logging
  typed text or coordinates.

### Reliability / observability

- Non-streaming provider completions retry up to 3 times with short backoff,
  but only transient errors are retried (auth/404/invalid requests stop).
- SSH target validation rejects option injection (`-o...`, `@`, `:`, separators).
- Failed Computer actions are audited with result `error`.
- Authenticated Prometheus-style `/api/v1/metrics` endpoint.
- Audit report, architecture, security and validation documents added.

### Documentation

- `docs/V038_AUDIT.md`, `docs/V038_ARCHITECTURE.md`,
  `docs/V038_SECURITY.md`, `docs/V038_VALIDATION.md`, `docs/PROVIDERS.md`.

### Tests

- 90 tests total: 86 run by default, 4 ignored live tests.

### Not done in this branch

- Full Studio E2E browser tests.
- Real SSH host, real Telegram/SMTP, real provider validation.
- seccomp/VM isolation for plugins.
- Automatic mission rollback and public marketplace index.
- Native desktop UI and macOS/Windows packages.
## [0.37.0] — 2026-11-28

### Added

- CLI `vexelyn agent message <to> <body> [--from <agent>]`.
- CLI `vexelyn agent inbox <id>`.
- README CLI examples for the agent mailbox.

### Limitations

- CLI sender defaults to the user; agent-to-agent CLI sends are subject to the
  same shared-team ACL.

### Tests

- 87 tests total: 83 run by default, 4 ignored live tests.

## [0.36.0] — 2026-11-28

### Added

- Inbox prompt formatting capped at 12,000 characters and 2,000 characters per
  message.
- Pure `format_inbox` helper with boundary test.

### Limitations

- Messages beyond the budget are marked read and not shown.
- No per-agent configurable inbox budget.

### Tests

- 87 tests total: 83 run by default, 4 ignored live tests.

## [0.35.0] — 2026-11-28

### Added

- Unread team messages are checked before every agent model step, so messages
  arriving during a long execution are injected without waiting for a restart.

### Limitations

- A message consumed during a step is not repeated in the same execution.
- Inbox bodies still count toward prompt size without a separate budget.

### Tests

- 86 tests total: 82 run by default, 4 ignored live tests.

## [0.34.0] — 2026-11-28

### Added

- Unread team messages are also injected when an approved execution is
  resumed.
- `agent.message` emits a live `agent.message` event; Studio toasts it.
- Inbox helper centralizes read/mark-read semantics.

### Limitations

- Messages are still one-shot per start/resume.
- Live event payload exposes agent ids, not message bodies.

### Tests

- 86 tests total: 82 run by default, 4 ignored live tests.

## [0.33.0] — 2026-11-28

### Added

- Agent-to-agent messaging requires both agents to share a team.
- User messages remain allowed without team membership.
- API 403 and tool failure for cross-team messages.
- API test for allowed/denied messaging.

### Limitations

- Team membership is flat; no per-direction or per-topic rules.
- Team deletion does not remove historical messages.

### Tests

- 86 tests total: 82 run by default, 4 ignored live tests.

## [0.32.0] — 2026-11-28

### Added

- Persistent agent mailbox (`agent_messages`) with inbox/history API.
- Unread messages injected as clearly marked untrusted context into the next
  agent prompt, then marked read.
- `agent.message` tool for agent-to-agent messages, with execution context
  injected by the runtime (not user arguments).
- Studio team member buttons open a message composer/inbox.
- Store and API round-trip tests.

### Limitations

- Inbox context is one-shot and not included in resumed executions.
- Agents can message any agent; no per-team ACL yet.

### Tests

- 85 tests total: 81 run by default, 4 ignored live tests.

## [0.31.0] — 2026-11-28

### Added

- Remote SSH computer mode: starts Xvfb/Openbox/Chromium on a remote host,
  forwards screenshots and xdotool actions over SSH, and kills remote PIDs.
- `computer.remote_host`, `computer.remote_user`, `computer.remote_port`
  configuration.
- Studio remote mode option when configured.
- Fake-SSH live test proving launch/screenshot/action/close plumbing.

### Limitations

- Requires passwordless SSH, host keys and remote dependencies.
- Remote display numbers are randomized, not reserved.
- No remote file transfer or X11 forwarding; only command execution.
- Fake-SSH test is not a real remote host test.

### Tests

- 83 tests total: 79 run by default, 4 ignored live tests.

## [0.30.0] — 2026-11-28

### Added

- Automatic SQLite backups (`backup_interval_hours`, default 24) with retention
  (`max_backups`) and pruning.
- `/api/v1/backups` list/manual-trigger API.
- Backup service retention test.

### Limitations

- Backup interval is hours-only.
- No backup encryption at rest.
- Automatic worker has no UI configuration yet.

### Tests

- 82 tests total: 79 run by default, 3 ignored live tests.

## [0.29.0] — 2026-11-28

### Added

- Dead-letter archive status for notification deliveries.
- Bulk archive endpoint and Studio action; single-delivery archive.
- Archive test proving archived deliveries are no longer due.

### Limitations

- No retention policy or export.
- Archived deliveries remain in the same table.

### Tests

- 81 tests total: 78 run by default, 3 ignored live tests.

## [0.28.0] — 2026-11-28

### Added

- Bulk replay endpoint `POST /notification-deliveries/retry-failed`.
- Studio "Relancer les échecs" action.
- Store/manager bulk reset and test coverage.

### Limitations

- No separate dead-letter archive.
- Bulk replay resets all failed deliveries regardless of channel policy.

### Tests

- 80 tests total: 77 run by default, 3 ignored live tests.

## [0.27.0] — 2026-11-28

### Added

- Signed catalogs may carry `revocations.keys` and `revocations.checksums`.
- Revocations are applied only after catalog signature verification; they can
  add revocations but never un-revoke.
- Test verifies catalog checksum revocation propagation.

### Limitations

- No revocation expiry or catalog revocation index.
- A trusted catalog can revoke other publishers; trust is transitive by design.

### Tests

- 80 tests total: 77 run by default, 3 ignored live tests.

## [0.26.0] — 2026-11-28

### Added

- AppImage builder (`scripts/package-appimage.sh`) using the AppImage runtime
  and `mksquashfs`.
- AppDir with `AppRun`, desktop entry, icon and all three binaries.
- AppImage extraction test (`--appimage-extract`) verified.

### Limitations

- AppImage runtime binary is not vendored; the script downloads it if absent.
- AppImage was extracted and its binary executed, but the GUI was not launched
  in this headless session.
- macOS/Windows packages remain unavailable.

### Tests

- 80 tests total: 77 run by default, 3 ignored live tests.

## [0.25.0] — 2026-11-28

### Added

- RPM spec and `scripts/package-rpm.sh`.
- RPM payload verified with `rpm -qpl` (binary, desktop file, icon, docs,
  sample plugin).

### Limitations

- AppImage and native Windows/macOS packages are not built.
- `rpmbuild` is not installed by default on the Debian host; the script reports
  the required packages.
- RPM root-install test was blocked by host chroot permissions; payload was
  inspected, not installed into a chroot.

### Tests

- 80 tests total: 77 run by default, 3 ignored live tests.

## [0.24.0] — 2026-11-28

### Added

- Per-channel notification retry policy: `retry_max_attempts` (1–20) and
  `retry_base_seconds`.
- Worker honors channel limits instead of the fixed five attempts.
- Studio retry fields and card summary.
- Test proving a max-attempts=1 channel fails after one delivery and is not
  retried again.

### Limitations

- No bulk replay or separate dead-letter archive.

### Tests

- 80 tests total: 77 run by default, 3 ignored live tests.

## [0.23.0] — 2026-11-28

### Added

- Artifact checksum revocation persisted in `revoked-checksums.json`.
- Revoked artifacts cannot be installed and installed copies cannot start.
- API/CLI/Studio controls for revoking, unrevoking and listing artifacts.
- Test for install/start refusal after checksum revocation.

### Limitations

- Revocation lists are local; no propagation to remote catalogs.
- No revocation expiry.

### Tests

- 79 tests total: 76 run by default, 3 ignored live tests.

## [0.22.0] — 2026-11-28

### Added

- Delivery console in Notifications: event/channel, status, attempts, last error.
- Manual retry endpoint `POST /notification-deliveries/{id}/retry` resets a
  delivery to pending with a fresh attempt budget.
- UI "Relancer" action.
- Retry test asserts attempt reset.

### Limitations

- Per-channel retry policy is not configurable.
- No bulk replay or dead-letter archive.

### Tests

- 78 tests total: 75 run by default, 3 ignored live tests.

## [0.21.0] — 2026-11-28

### Added

- Plugin publisher key revocation persisted in `revoked-keys.json`.
- Revoked keys are skipped during signature verification and installed plugins
  signed by them refuse to start.
- Trusting a revoked key is refused.
- CLI `plugin revoke`, `unrevoke`, `revoked`.
- Studio revocation controls and badge.
- Revocation test.

### Limitations

- Revocation is by publisher key, not by individual plugin digest.
- No revocation expiry or propagation to remote catalogs.

### Tests

- 78 tests total: 75 run by default, 3 ignored live tests.

## [0.20.0] — 2026-11-28

### Added

- Persistent notification delivery queue in SQLite.
- Background worker (10 s) with exponential backoff, max 5 attempts and
  per-delivery error capture.
- `GET /api/v1/notification-deliveries` observability.
- Retry test (500 then 200) proving pending → sent.

### Limitations

- No dead-letter UI or per-channel retry policy configuration.
- Worker interval is fixed.

### Tests

- 77 tests total: 74 run by default, 3 ignored live tests.

## [0.19.0] — 2026-11-28

### Added

- Remote catalog signature requirement: raw catalog bytes must carry
  `X-Vexelyn-Signature`, an Ed25519 signature by a trusted plugin key.
- Catalog signature verification before JSON parsing or installation.
- Tests for trusted signed catalog and missing-signature rejection.

### Limitations

- No catalog revocation list or key rotation.
- Signature header is transport metadata; TLS is still required for privacy.

### Tests

- 76 tests total: 73 run by default, 3 ignored live tests.

## [0.18.0] — 2026-11-28

### Added

- Remote marketplace catalogues (`{plugins:[...]}`) with pinned HTTP fetch and
  1 MiB limit.
- Remote plugin archive install: 20 MiB download limit, SHA-256 verification,
  gzip/tar extraction with traversal/link/entry/size limits and signed-plugin
  requirement.
- Studio "Charger un catalogue" action and remote/local badges.
- End-to-end remote marketplace test with a local HTTP catalog and signed
  archive.

### Limitations

- No signed catalog index or revocation list; plugin signatures are still the
  trust anchor.
- No download resume/cache beyond the in-memory catalogue.

### Tests

- 74 tests total: 71 run by default, 3 ignored live tests.

## [0.17.0] — 2026-11-28

### Added

- Opt-in host computer mode using the current `DISPLAY`; disabled unless
  `security.host_computer_enabled = true`.
- Studio launch modal with local/container/host choices.
- Mode-aware session lifecycle (host has no Xvfb/Openbox children).
- Host mode screenshot verified against a dedicated Xvfb display.

### Limitations

- Remote SSH mode remains unavailable.
- Host mode controls a real desktop; it is high-risk and opt-in.

### Tests

- 74 tests total: 71 run by default, 3 ignored live tests.

## [0.16.0] — 2026-11-28

### Added

- SMTP email notification channel with STARTTLS, optional username/password in
  Vault, From/To validation and async delivery.
- Local mock SMTP server test asserting the delivered body.
- Email fields in the Studio channel form and channel cards.

### Limitations

- No notification retry queue/backoff; SMTP delivery failures are logged.

### Tests

- 74 tests total: 71 run by default, 3 ignored live tests.

## [0.15.0] — 2026-11-28

### Added

- `computer` container mode: Chromium runs under bubblewrap with a writable
  profile bind, read-only system directories, no home, tmpfs `/tmp`, and the
  X11 socket shared explicitly.
- API launch accepts `mode: "local" | "container"`; Studio offers the choice.
- Session view reports the actual mode.
- Ignored live container test validates the screenshot path.

### Limitations

- Container mode is a bubblewrap Chromium sandbox, not a full Docker/VM desktop;
  remote and host modes remain unavailable.

### Tests

- 73 tests total: 70 run by default, 3 ignored live tests.

## [0.14.0] — 2026-11-28

### Added

- Local signed marketplace under `<data>/marketplace/<id>`.
- Catalogue lists name/version/description/signature/installed state.
- Install refuses unsigned packages and uses the checksum/trusted-key plugin
  installer; path traversal is rejected.
- Marketplace Studio page and authenticated API.
- Marketplace test for signed install and unsigned rejection.

### Limitations

- No remote marketplace download or revocation list; the catalogue is local.

### Tests

- 72 tests total: 70 run by default, two ignored live browser/computer tests.

## [0.13.0] — 2026-11-28

### Added

- External notification channels persisted in SQLite: webhook and Telegram.
- Asynchronous event dispatch after local event append; delivery failures are
  logged and never block the runtime.
- Vault-backed channel tokens, event filters (`mission.*`, exact, `*`) and test
  endpoint.
- Notification Studio: local center, channel management, test action.
- Mock webhook test.

### Limitations

- Email SMTP is not implemented.

### Tests

- 71 tests total: 69 run by default, two ignored live browser/computer tests.

## [0.12.0] — 2026-11-28

### Added

- Ed25519 plugin signatures over the manifest+entrypoint digest.
- Trusted publisher key store persisted with mode 0600, API/UI management.
- Signed plugins are refused until a matching trusted key exists; invalid
  signatures fail installation; unsigned plugins remain visibly unsigned.
- CLI: `vexelyn plugin keygen`, `sign`, `trust`, `untrust`, `keys`.
- Plugin Studio shows signed/unsigned and trusted keys.
- Tests for valid, untrusted and tampered signatures.

### Tests

- 70 tests total: 68 run by default, two ignored live browser/computer tests.

## [0.11.0] — 2026-11-28

### Added

- Bubblewrap (`bwrap`) sandbox for every plugin process.
- Network namespace isolated by default; `network` permission shares the host
  network explicitly.
- Plugin files read-only by default; `filesystem:write` grants a writable bind
  of the copied plugin directory.
- `/usr`, `/etc`, `/lib`, `/lib64` and `/bin` read-only; `/tmp` tmpfs; no home
  directory; `--unshare-all --die-with-parent --new-session`.
- Plugin Studio sandbox badge; start refuses to run unsandboxed if bwrap is
  unavailable.
- Deterministic network-isolation test using a host localhost listener.

### Tests

- 68 tests total: 66 run by default, two ignored live browser/computer tests.

## [0.10.0] — 2026-11-27

### Added

- `vexelyn restore <backup> --yes`: read-only integrity validation, pre-restore
  safety backup, WAL/SHM cleanup, atomic database replacement.
- Service-aware restore: stops the active systemd user service or PID-based
  server, restarts it, and verifies `/healthz`.
- `Database::verify_backup` checks SQLite integrity and the VEXELYN schema
  without modifying the backup.
- Store test for valid/invalid backup validation.

### Tests

- 67 tests total: 65 run by default, two ignored live browser/computer tests.

## [0.9.0] — 2026-11-27

### Added

- `vexelyn mcp serve`: read-only MCP stdio server exposing the local VEXELYN
  API to MCP clients.
- Tools: `vexelyn_meta`, `vexelyn_agents`, `vexelyn_missions`,
  `vexelyn_workflows`, `vexelyn_approvals`, `vexelyn_memory_search`,
  `vexelyn_usage`.
- Initialize/ping/tools/list/tools/call/shutdown handling and error content.
- CLI tests for tool names and schemas.

### Limitations

- MCP server is read-only; resources/prompts and mutating tools are not exposed.
- It uses the normal local API token from the data directory.

### Tests

- 66 tests total: 64 run by default, two ignored live browser/computer tests.

## [0.8.0] — 2026-11-27

### Added

- `vexelyn-plugins`: local plugin installer and MCP stdio runtime.
- Strict `plugin.json` validation: name, version, relative entrypoint, allowed
  permissions, `mcp-stdio` protocol only.
- Plugin files copied into the VEXELYN data directory, symlinks refused,
  SHA-256 checksum verified before every start.
- Explicit enable/start/stop/disable/uninstall; no auto-run at startup.
- Plugin Studio, authenticated `/api/v1/plugins/*` API and approval-gated
  `plugin.call` agent tool.
- Example `hello` plugin and install/escape tests.

### Limitations

- Declared permissions are descriptive; the plugin process is not
  seccomp/container sandboxed yet.
- No signature verification and no marketplace distribution.

### Tests

- 64 tests total: 62 run by default, two ignored live browser/computer tests.

## [0.7.0] — 2026-11-27

### Added

- OAuth 2.0 Authorization Code + PKCE (S256) for connectors.
- One-time, expiring OAuth state; authorization URL generation.
- Public callback `/api/v1/oauth/callback` protected by state/PKCE, not a
  cookie.
- Token exchange, refresh-token flow, Vault token storage and in-place refresh.
- Connector Studio OAuth fields, "Connecter OAuth" action and callback page.

### Tests

- Mock OAuth token/resource servers verify PKCE, code exchange, Vault storage,
  Bearer use and callback flow.
- 62 tests total: 60 run by default, two ignored live browser/computer tests.

## [0.6.0] — 2026-11-27

### Added

- `vexelyn-connectors`: explicit connector registry persisted in SQLite.
- Vault-backed bearer credentials (`vault://<id>`), custom headers and default
  base URLs for GitHub, GitLab, Slack, Notion, Gmail and Calendar.
- SSRF-safe request execution: host pinning, private-network refusal, no
  redirects, relative-path enforcement, 2 MiB response cap.
- Connector Studio page with test and request consoles.
- Authenticated `/api/v1/connectors/*` API.
- Approval-gated agent tools `connector.list` and `connector.request`.

### Verified

- Real GitHub API test and `/zen` request succeeded through the connector.

### Limitations

- Interactive OAuth 2.0/PKCE authorization/callback is not shipped yet; use a
  Vault-stored token/PAT.

### Tests

- 61 tests total: 59 run by default, two ignored live browser/computer tests.

## [0.5.0] — 2026-11-27

### Added

- Bounded parallel mission execution: independent ready tasks run in batches
  up to `max_parallel` (hard cap 8), while dependencies remain strict.
- Parallel batches preserve per-task approval pauses; multiple approvals can be
  handled one by one.
- Mock OpenAI-compatible server fixture for parallel mission verification.
- Unit coverage for bounded ready-batch selection and dependencies.

### Fixed

- Missions no longer mark an agent `running` before starting it, which blocked
  legitimate concurrent task execution.
- A task execution error is now persisted as a failed task instead of leaving
  the mission in an unstable state.

### Verified

- Three independent 0.9 s tasks, three agents, mock provider: mission completed
  in **970 ms** with three `completed` tasks and a merged report.

### Tests

- 59 tests total: 57 run by default, plus two ignored live browser/computer
  tests.

## [0.4.0] — 2026-11-27

### Added

- `vexelyn-mcp`: stdio and HTTP JSON-RPC client, `initialize`, `tools/list`,
  `tools/call`, explicit connect/disconnect and process cleanup.
- MCP Studio: server registry, explicit connection, discovered tools, tool call
  panel and environment-key display (values never returned).
- Authenticated `/api/v1/mcp/*` endpoints.
- Approval-gated agent tools `mcp.list` and `mcp.call`.
- Vault references (`vault://<id>`) for MCP environment variables.
- Mock stdio MCP server fixture and integration tests.

### Changed

- `meta.capabilities.mcp` is now `true`.
- MCP servers are never connected automatically at startup.

### Tests

- 58 tests total: 56 run by default, plus two ignored live browser/computer
  tests.

## [0.3.0] — 2026-11-27

### Added

- Isolated Xvfb + Openbox + Chromium computer sessions in `vexelyn-world`.
- Screenshot, click, double-click, move, type, key, scroll, wait and close.
- Computer Studio page with live desktop capture and mouse/keyboard controls.
- Authenticated `/api/v1/computer/*` API.
- Approval-gated agent tools: `computer.open`, `computer.screenshot`,
  `computer.click`, `computer.type`, `computer.key`, `computer.close`.
- Automatic cleanup of Xvfb/Openbox/Chromium on close and server shutdown.

### Changed

- `meta.capabilities.computer` is now `true` for local isolated mode.
- Container, remote SSH and host desktop modes remain unavailable and are
  explicitly listed as such.

### Tests

- 56 tests total: 54 run by default, plus two ignored live browser/computer
  tests (`cargo test -p vexelyn-world -- --ignored`).

## [0.2.0] — 2026-11-27

### Added

- Real Chromium sessions over the DevTools Protocol in `vexelyn-world`:
  launch, navigate, observe (URL/title/text/DOM), click, type, JavaScript
  evaluation, screenshot and close.
- Browser Studio page with isolated sessions, live screenshot, navigation,
  click/type/JS actions and observation panel.
- Authenticated browser API and agent tools (`browser.open`, `browser.navigate`,
  `browser.observe`, `browser.click`, `browser.type`, `browser.close`), with
  external-communication risk and approval gating.
- Browser process cleanup on server shutdown.
- URL scheme restrictions (`http`, `https`, `data`, `about`) and credential-free
  URL enforcement.

### Changed

- `meta.capabilities.browser` is now `true`.
- Computer Use remains partial: browser, terminal and files are real; desktop
  sessions/container/remote are not shipped.

### Tests

- 53 tests total: 52 run by default, plus one ignored live Chromium
  navigation/screenshot test (`cargo test -p vexelyn-world -- --ignored`).

## [0.1.0] — 2026-11-27

First public foundation release.

### Added

- New Rust workspace (domain, store, trust, runtime, automation, API, CLI,
  server, desktop shell).
- SQLite schema and migrations for agents, teams, conversations, providers,
  missions, tasks, executions, workflows, approvals, policies, audit, Vault,
  memory, knowledge, schedules, notifications, plugins, usage and resources.
- Deterministic policy engine with risk levels and built-in protections.
- One-use approvals bound to a SHA-256 action fingerprint.
- XChaCha20-Poly1305 Vault with Argon2id key derivation and audit trail.
- SHA-256 hash-chained audit log and verification endpoint.
- OpenAI-compatible provider (OpenAI, Ollama, OpenRouter, DeepSeek, Groq,
  Together, xAI, Mistral, custom), Anthropic Messages, provider registry,
  capability-aware router.
- Agent runtime with tools, limits, conversations and persisted execution.
- Mission planner/executor with validated task graph and approval pause.
- Workflow DAG engine, node catalogue, visual Studio, AI-generated drafts,
  runs and step inspection.
- Scheduler (cron/once/interval), notifications, usage and dashboard.
- Memory and knowledge with FTS5, provenance and trust levels.
- Local Studio with 24 sections, dark/light theme, responsive layout.
- CLI `vexelyn` (start/stop/status/doctor/config/agents/missions/workflows/
  providers/approvals/memory/scheduler/backup/logs/desktop).
- Files explorer with root confinement and a real PTY terminal.
- Installer, desktop entry, systemd user unit.
- Research audits, architecture decisions, security policy, implementation and
  acceptance matrices.

### Known gaps

Computer Use, browser automation, OAuth connectors, MCP, plugins, marketplace,
voice, parallel missions and external notification channels are not shipped.
See `PROJECT_STATUS.md`.

### Tests

51 tests at the time of the release commit (domain 17, store 11, trust 6,
runtime 8, automation 5, API integration 3, server 1). `cargo clippy
--workspace --all-targets --all-features -- -D warnings` passes.
