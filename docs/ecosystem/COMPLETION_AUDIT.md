# Universal Integration & Extension Security — audit de complétion

Branche : `feat/ecosystem-security-platform` (base `main` @ 70c4ca7, service installé intact).

| Fonctionnalité | État actuel | Modification requise | Tests |
|---|---|---|---|
| App Registry | livré (`0017`), apps/versions/events/validations/drafts | — | `apps_e2e` |
| Connecteur REST | livré (auth Bearer/header Vault, SSRF, timeouts, taille, rate limit, retry GET/HEAD, test honnête) | — | `apps_e2e` 16 tests |
| GraphQL | livré (`POST /apps/{id}/graphql`, politique+approbation) | — | `apps_e2e` |
| OAuth mono-compte | livré (PKCE/state/callback/Vault/refresh/revoke, provider local) | métadonnées de compte, sélection, reconnexion, expiration, révocation persistée | `oauth_callback_e2e` |
| Comptes multiples | **enrichi** (`0020` + `0021`) : connecteur+secret par compte, identité distante, display, propriétaire, scopes, dates, défaut, disconnect, revoke, statut dérivé | UI Accounts, expiration réelle (pas d'introspection token), OAuth multi-comptes avec provider externe | `account_metadata_default_disconnect_and_revoke` |
| Providers GitHub/Google/Notion | absents (config OAuth générique possible) | presets providers + config + doc ; PARTIAL sans credentials réels | tests locaux |
| WebSocket | **livré (v1)** : sessions bornées, ws/wss, auth Vault, SSRF, taille, heartbeat, fermeture, reconnexion, API, politique | abonnements normalisés et quotas de débit absents ; TOCTOU DNS documenté | `ws_local`, `websocket_e2e` |
| SSH | **livré (v1, PARTIAL réseau)** : known_hosts strict, clé Vault, allow-list, timeout, audit, politique | pas de sshd local (script de test fourni, sortie 2) ⇒ clé d'hôte/transfert non E2E ; pas de SFTP | `ssh_e2e`, test unitaire allow-list |
| Analyse statique | **livré** : motifs JS/Python/shell, rapport persisté, score/décision, niveau honnête | AST/flot de données absents | `security.rs` 9 tests + `security_e2e` |
| Dépendances/CVE | **livré hors-ligne** : parseurs Cargo.lock/package-lock/yarn/pnpm, avis locaux importables, plages, score | pas de flux OSV/RustSec automatique, pas de transitives résolues | `security_e2e` |
| Score de sécurité | **livré** : score explicable, critique ⇒ block + quarantaine | heuristique par motifs | `security_e2e` |
| Runtime isolation | **livré** : profils, prlimit RAM/CPU, timeout d'init, watchdog runtime, bwrap namespaces, vue `enforced` | pas de quota réseau fin, watchdog au prochain appel | `quotas.rs`, tests unitaires |
| Certification | **étendu** : `validate_app` + niveau sécurité (static/dependencies/reviewed/certified/quarantined) calculé sur preuves | runtime_tested jamais produit par scanner seul ; signature plugin via validate_app | `security.rs` tests |
| Quarantaine | livrée (connecteur/extension/plugin, capacités bloquées) | intégrer au nouveau niveau de confiance | test existant |
| Capability Bridge | livré (prompt agent, connector.request, approbations, retrait) | inclure sessions WS/SSH et capacités certifiées uniquement | à étendre |
| MCP | livré (outils, allow-list, ressources/prompts) | — | `mcp_*` |
| Marketplace/Discover | livré (signés uniquement) | analyse avant installation, preuves | à étendre |
| Studio Écosystème | **étendu** : onglets Accounts, WebSocket, SSH, Security Center, Runtime Monitor, Certification (données réelles) | édition avancée limitée | CDP séparé (onglets vérifiés) |
| CLI/SDK | **étendu** : comptes, analyse, scans, WS, SSH, runtime, certification, quarantaine + plugin new/validate/pack | pas de tests CLI automatisés | `ecosystem --help` |
| PolicyEngine | appliqué aux connecteurs, MCP, GraphQL | appliquer aux comptes, WS, SSH, analyse, certification | à créer |
| Migrations | `0017`–`0020` | `0021+` additives : comptes enrichis, sessions WS, hôtes SSH, scans/avis, quotas | migration tests |
| E2E | OAuth, capability bridge, CDP, marketplace | 3 scénarios : OAuth multi-comptes, extension sécurisée (CVE→correction→certification), WS/SSH | à créer |

## Stratégie

1. Enrichir les comptes et l'API (données non secrètes uniquement, Vault par référence).
2. Security Analysis Engine : manifeste → statique → dépendances (avis locaux importés, hors-ligne) → score/décision, persisté et lié au registre.
3. WebSocket Connector Engine : sessions, limites, SSRF, API, politique, tests avec serveur local.
4. SSH Connector Engine : OpenSSH système avec `StrictHostKeyChecking=yes`, known_hosts dédié et clé Vault ; PARTIAL si aucun sshd local.
5. Runtime quotas : profils + `prlimit`/`timeout` sous bwrap, distinction configuré/appliqué, surveillance/arrêt.
6. Certification Engine étendu + intégration quarantaine.
7. Studio sous-vues, CLI, docs, tests, E2E, validation finale.
