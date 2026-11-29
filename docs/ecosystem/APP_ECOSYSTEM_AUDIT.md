# App Ecosystem — audit des composants réutilisables

Date : 2026-11-29 · Base : `main` @ `0f61b0f` · Branche : `feat/universal-app-ecosystem`

## Déjà livré et réutilisé tel quel

| Système | Emplacement | Usage dans l'écosystème |
|---|---|---|
| ToolRegistry / ToolExecutor | `crates/vexelyn-runtime/src/tools.rs` | exécution unique, politique, approbations, audit |
| Outils connecteurs | `crates/vexelyn-connectors/src/tools.rs` (`connector.list`, `connector.request`) | exécution réelle des capacités REST, réseau épinglé/SSRF |
| ConnectorManager | `crates/vexelyn-connectors/src/manager.rs` | config typée, test, OAuth (PKCE/state/refresh), Vault, limites |
| PluginManager | `crates/vexelyn-plugins/src/manager.rs` | installations isolées (processus/bubblewrap), signatures, checksums |
| MarketplaceManager | `crates/vexelyn-plugins/src/marketplace.rs` | catalogue local + dépôts, installation contrôlée |
| McpManager | `crates/vexelyn-mcp/src/manager.rs` | serveurs MCP, outils/resources/prompts, transports |
| Extension ecosystem | `crates/vexelyn-api/src/routes/ecosystem.rs`, `vexelyn-domain/src/ecosystem.rs` | manifeste, validation, activation, permissions, vérification de capacités |
| CapabilityResolver | `crates/vexelyn-runtime/src/capability.rs` | découverte/vérification par agent |
| PolicyEngine / approbations / audit | `vexelyn-trust` | tous les appels passent par les outils existants |
| Vault | `vexelyn-trust/src/vault.rs` | références `vault://…`, jamais de secret en SQLite/API |
| Studio | `web/assets/pages*.js` | composants, helpers `api`, tables, modales |

## Constat

Le noyau fournit déjà les moteurs d'exécution, de sécurité, d'isolation, de MCP,
de plugins, de connecteurs et de marketplace. Il manquait une **couche de
registre unifiée** : une fiche d'application par intégration, avec état de cycle
de vie, connexion, capacités déclarées, historique, et une vue Studio unique.

## Décision

Ajouter un **App Registry** mince au-dessus des moteurs existants :

- table `app_registry` + `app_versions` + `app_events` (migration 0017 additive) ;
- API `/ecosystem/apps*` et `/ecosystem/overview` ;
- création d'app REST via `ConnectorManager::create` (aucun second connecteur) ;
- import OpenAPI déterministe (`app_manifest.rs`), installation explicite ;
- enregistrement d'extensions/plugins/MCP existants sans dupliquer leurs moteurs ;
- capacités exposées avec l'outil réel qui les exécute (`connector.request`,
  `plugin.invoke`, outils MCP, capacités d'extension) ;
- désinstallation : supprime le connecteur/extension/plugin sous-jacent et le
  secret Vault créé par l'app, jamais ceux d'autres systèmes.

Aucun second AgentRuntime, Vault, PolicyEngine, ApprovalService, CapabilityResolver
ni second système de connecteurs n'a été créé.
