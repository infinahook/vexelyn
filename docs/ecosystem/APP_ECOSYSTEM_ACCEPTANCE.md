# App Ecosystem — matrice d'acceptation

Branche : `feat/universal-app-ecosystem` (base `0f61b0f`) · état vérifié au dernier commit.

| # | Élément | État | Preuve | Limite |
|---|---|---|---|---|
| 1 | App Registry persistant (fiches, états, versions, événements, recherche, favoris) | VERIFIED | migration `0017`, `apps_e2e::connector_app_is_registered_connected_and_removed` (fiche, versions, événements, recherche, overview) | pas d'UI dédiée aux versions |
| 2 | Export/import de manifeste (unitaire + en masse) | VERIFIED | `manifest_export_and_import_round_trip_without_secrets`, `bulk_export_and_import_restores_connector_and_extension` ; format `vexelyn.app/v1` / `vexelyn.apps/v1`, aucun secret, plugin/MCP refusés explicitement | CLI bulk non exposée |
| 3 | Connecteur REST + GraphQL | VERIFIED | REST testé (test, erreurs, timeouts, SSRF) ; `POST /apps/{id}/graphql` construit la requête JSON, passe par `execute_request` (politique + approbation) et exécute réellement (`graphql_requests_go_through_policy_and_approval`) | WebSocket/SSH non ajoutés ; parseur GraphQL non inclus |
| 4 | Auth API key Bearer + header personnalisé | VERIFIED | `api_key_header_authentication_is_sent_from_the_vault` (clé correcte/incorrecte, `X-API-Key` depuis le Vault) | — |
| 5 | Rate limit par connecteur | VERIFIED | `connector_rate_limit_is_enforced_and_expires` (refus explicite, expiration) | limite en mémoire, par processus |
| 6 | Retry borné | VERIFIED | `transient_503_is_retried_for_get_requests` (503×2 → 200) ; GET/HEAD seulement, POST jamais rejoué | pas de circuit breaker |
| 7 | OAuth + comptes multiples (métadonnées, défaut, disconnect, revoke) | VERIFIED (provider local) / PARTIAL | `oauth_callback_e2e` (3 tests) ; **comptes multiples** : `POST/GET/DELETE /apps/{id}/accounts` créent un connecteur dédié par compte, secret Vault par compte, connexion testée, suppression du connecteur+secret, OAuth start par compte (`connector_apps_support_multiple_accounts_with_own_connectors`) | OAuth multi-comptes non rejoué avec un provider réel ; UI Studio non dédiée aux comptes |
| 8 | Capability Bridge (découverte → exécution → politique → désinstallation) | VERIFIED | `apps_agent_e2e::connected_app_capability_is_discovered_approved_and_removed` : prompt système, `connector.request`, `RequireApproval`, approbation humaine, résultat, retrait après désinstallation | outil unique `connector.request` |
| 9 | Coworking PolicyEngine / approbations / audit | VERIFIED | approbations réelles dans le bridge et `mcp_permissions` (gate politique) ; audit/ledger existants | pas de politique dédiée par app |
| 10 | Validation Engine à niveaux honnêtes | VERIFIED | `validate_app` (8 tests) + `validation_levels_are_honest_and_intelligence_explains_issues` ; **avertissements statiques** (méthodes destructives, permissions sensibles) dans `POST /apps/validate`, testés | pas de scan CVE ni d'analyse de code |
| 11 | Ecosystem Intelligence | VERIFIED | `GET /ecosystem/intelligence` : diagnostics (connexion non testée, credentials, capacités vides), couverture, **recommandations d'extensions signées du catalogue** sans installation automatique (`intelligence_recommends_signed_marketplace_entries`) | recommandations basées sur le catalogue, pas sur la sémantique de mission |
| 12 | MCP outils + allow-list éditable | VERIFIED | `mcp_permissions` (2 tests : refus manager, normalisation, effet immédiat) ; capacités d'app avec `allowed`/raison | édition par navigateur `prompt()` |
| 13 | MCP ressources/prompts (découverte + lecture) | VERIFIED | `mcp_stdio` : `resources/list|read`, `prompts/list|get`, erreurs après déconnexion | pas d'abonnement aux changements |
| 14 | Discover/Marketplace | VERIFIED | `discover_lists_catalog_and_refuses_unsigned_install` (catalogue local réel, installation non signée refusée, traversal rejeté, enregistrement auto) | dépôts distants non testés avec un vrai serveur |
| 15 | App Builder IA (AgentRuntime) | VERIFIED (mock) | `builder_e2e` : prompt strict, extraction/validation, brouillon, installation refusée sans `accept_permissions`, rejet du non-JSON | pas de génération de code/tests |
| 16 | Quarantaine (kill switch) | VERIFIED | `quarantine_is_a_real_kill_switch` : connecteur désactivé, capacités bloquées, restauration + retest | pas d'expiration automatique |
| 17 | Studio Écosystème (Overview, Discover, Connections, Builder, Diagnostics, Sécurité) | VERIFIED | `ecosystem_cdp` : Chromium réel, données réelles, `S.testApp`/`S.verifyApp`, absence d'`undefined`/`NaN` | sous-vues MCP/Security/Developer renvoient aux pages existantes |
| 18 | CLI manifeste + SDK plugin | VERIFIED | `POST /apps/validate`, `vexelyn ecosystem list/validate/import/export`, `vexelyn plugin validate`, **`pack`** (tar.gz + SHA-256) et **`new`** (squelette MCP stdio fonctionnel, handshake vérifié) | pas de signature automatique dans `new` (commande `plugin sign` existante) |
| 19 | Migrations additives | VERIFIED | `0017_app_registry`, `0018_app_validations`, `0019_app_drafts` | — |
| 20 | Non-régression | VERIFIED | suites workspace complètes en fin de round ; `fmt` + `clippy -D warnings` + release | CDP parallèle instable (contention Chromium) → exécution séparée |

| 21 | OAuth multi-comptes + comptes enrichis | VERIFIED (provider local) | `multicompte_oauth_e2e` : deux comptes OAuth réels (callback par compte), 2 connecteurs/tokens distincts, défaut, révocation isolée ; `account_metadata_default_disconnect_and_revoke` | providers externes réels PARTIAL (credentials absents) ; expiration par introspection absente |
| 22 | WebSocket Connector | VERIFIED (v1) | `ws_local` (echo réel, limite, SSRF, fermeture, persistance) + `websocket_e2e` (politique/approbation) | abonnements normalisés, quotas débit absents ; TOCTOU DNS documenté |
| 23 | SSH Connector | PARTIAL | `ssh_e2e` (config stricte, allow-list, approbation, audit d'échec réseau) + test allow-list | pas de sshd local : clé d'hôte réelle/transfert non E2E |
| 24 | Security Analysis + dépendances | VERIFIED (limites explicites) | 9 tests unitaires + `security_e2e` (review, block+quarantaine, persistance, sévérités, traversée) | pas d'AST/CVE en ligne, avis locaux uniquement |
| 25 | Quotas runtime appliqués | VERIFIED | `quotas.rs` (plugin réel sous bwrap+prlimit, runtime 1 s ⇒ arrêt) + tests profils/prlimit | quota réseau fin absent, watchdog au prochain appel |
| 26 | Studio Accounts/WebSocket/SSH/Security/Runtime/Certification | VERIFIED (CDP) | `ecosystem_cdp` étendu : onglets réels, en-têtes attendus, absence d'undefined | vues sans édition avancée |
| 27 | CLI sécurité/intégrations | VERIFIED | `vexelyn ecosystem accounts/analyze/scans/ws-*/ssh-*/runtime/certification/quarantine/restore` | pas de tests CLI automatisés |

## Validation de référence

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace` (tests CDP exécutés séparément en raison de la contention Chromium connue)
- `cargo build --workspace --release`

## Non livré (PARTIAL)

- SDK **code** : packaging d'extension, génération de squelette, quotas runtime plugin étendus.
- Connecteurs GraphQL/WebSocket/SSH dédiés (REST couvre GraphQL via POST JSON mais sans helper dédié).
- OAuth multi-comptes et provider externe réel (cycle vérifié avec provider local).
- Analyse statique/CVE des extensions ; import/export de plugins/MCP (refus explicite).
