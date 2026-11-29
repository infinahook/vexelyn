# App Ecosystem — matrice d'acceptation

| # | Élément | État | Preuve | Limite |
|---|---|---|---|---|
| 1 | App Registry persistant (fiche, états, versions, événements, recherche, favoris, import/export) | VERIFIED | fiche/versions/événements/recherche + **export `vexelyn.app/v1` et import** (connecteur recréé, extension enregistrée, aucun secret exporté, format/kind invalides rejetés) ; `manifest_export_and_import_round_trip_without_secrets` | import plugin/MCP refusé explicitement (composant à installer d'abord) |
| 2 | App REST → ConnectorManager réel | VERIFIED | **Retry borné** (2 relances GET sur 502/503/504, backoff, jamais POST), **Rate limit par connecteur** (`min_interval_ms`, refus explicite avec délai, expiration vérifiée), API key en **header personnalisé** (X-API-Key) depuis le Vault, testé avec clé correcte/incorrecte ; le test d'app échoue désormais honnêtement sur HTTP >= 400 | création + `POST /apps/{id}/test` contre un serveur HTTP local réel (2xx, corps) ; **manifeste GitHub de référence** importé avec `base_url` local, capacités conservées et refus honnête du niveau sécurité sans credential Vault (`github_reference_manifest_imports_and_connects_locally`) | pas d'appel réel à api.github.com (aucun credential fourni) ; GraphQL/WebSocket/SSH non ajoutés |
| 3 | OpenAPI → capabilities → installation explicite | VERIFIED | `app_manifest` (3 tests) + `openapi_document_generates_and_installs_an_app` | sous-ensemble OpenAPI 3 (paths/méthodes/servers) |
| 4 | Capability bridge (découverte → exécution → politique → désinstallation) | VERIFIED | `apps_agent_e2e.rs::connected_app_capability_is_discovered_approved_and_removed` : apps connectées injectées dans le prompt système (limité, données), appel `connector.request`, approbation réelle, résultat renvoyé, capacités retirées après désinstallation ; `/agents/{id}/capabilities` expose `applications` | pas de tool dynamique par application (l'outil est `connector.request`) |
| 5 | Extensions/plugins/MCP enregistrés sans duplication | VERIFIED (code) | handlers `register_extension/plugin/mcp` réutilisant les managers | non couverts par un test dédié dans ce round |
| 6 | Vault uniquement par référence | VERIFIED | `vault_ref` dans le manifeste, clé écrite via `VaultService::put`, réponse sans secret | OAuth connecteurs déjà existant (déjà testé ailleurs) |
| 7 | Studio section Écosystème raccordée | VERIFIED | `ecosystem_cdp.rs::studio_ecosystem_page_is_real_and_actions_work` : navigateur Chromium réel, aucune valeur fictive (`undefined`/`NaN` interdits), app réelle affichée, `S.testApp` → `connected`, `S.verifyApp` → `integration_tested`, capacités via API depuis la page ; sections Overview, Discover, Builder, Diagnostics | sous-vues MCP/Security/Developer non dédiées dans la page (pages existantes) |
| 8 | PolicyEngine/approbations/audit | VERIFIED | E2E ci-dessus : politique `connector.request` en `RequireApproval`, approbation humaine, exécution réelle, résultat dans la sortie ; audit/ledger existants | — |
| 9 | OAuth app (cycle complet) | VERIFIED (provider local) | `oauth_callback_e2e` (3 tests) : PKCE/state, callback réel (code → token), appelle authentifié, refresh explicite qui remplace le token, **révocation** (endpoint provider appelé, secret Vault supprimé, `oauth_connected=false`, appels suivants non authentifiés) ; aucun token dans les réponses | pas de provider externe réel ; un seul compte par connecteur |
| 10 | Migrations additives | VERIFIED | `0017_app_registry`, `0018_app_validations` | — |
| 11 | Extension Validation Engine (niveaux honnêtes) | VERIFIED | `validate_app` (8 tests unitaires : manifeste invalide, secret en clair, credential manquant, intégration non testée, certified signé) + `apps_e2e::validation_levels_are_honest_and_intelligence_explains_issues` (connecteur → `integration_tested`, extension sans runtime → `security_checked`) | pas d'analyse statique de code ni de scan CVE |
| 12 | Ecosystem Intelligence | VERIFIED | `GET /ecosystem/intelligence` : diagnostics explicables (connexion non testée, credentials manquants, capacités vides), recommandations non automatiques, couverture de capacités connectées ; test d'intégration | pas de recommandations de marketplace (catalogue non intégré) |
| 10 | Désinstallation propre | VERIFIED | app + connecteur supprimés, 404 sur connecteur ; Vault ref supprimé si créé | plugins/MCP : le composant sous-jacent garde sa propre gestion |

## Validation

- `cargo fmt --all --check` : OK
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` : OK
- `cargo test --workspace -- --test-threads=4` : exécuté avant commit
- `cargo build --workspace --release` : exécuté avant commit

## Non livré dans ce round (PARTIAL)

- Plugin SDK/CLI/exemples et Plugin Runtime étendus (moteur existant réutilisé).
- App Builder IA via AgentRuntime (seul le générateur OpenAPI déterministe est livré).
- Marketplace dédiée dans la section Écosystème (page Marketplace existante conservée).
- Connecteurs OAuth réels (dépendent de credentials utilisateur — existants, non revalidés ici).

- Scope/refresh/révocation OAuth étendus (déjà implémentés dans ConnectorManager, hors périmètre de ce round).
