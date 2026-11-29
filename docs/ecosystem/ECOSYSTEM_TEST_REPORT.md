# Ecosystem Test Report — validation finale

Branche : `feat/ecosystem-final-verification` · base `ae9564a` · date 2026-11-29.
Les jobs longs ont été découpés pour rester ≤ 2 minutes (par crate ou par binaire
de test) ; l'ensemble des cibles a été exécuté.

## Résultats exacts

| Validation | Résultat | Durée |
|---|---|---|
| `cargo fmt --all -- --check` | **OK** | ~1 s |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | **0 diagnostic** (Finished) | ~1 s (incrémental) |
| `cargo test -p vexelyn-domain -p vexelyn-store -p vexelyn-trust -p vexelyn-runtime` | **89 passed**, 0 failed | ~2 s |
| `cargo test -p vexelyn-connectors -p vexelyn-plugins -p vexelyn-mcp` | **28 passed** (dont `ws_local` 3/3, quotas 2/2) | ~5 s |
| `cargo test -p vexelyn-world -p vexelyn-automation` | **9 passed**, 0 failed, **4 ignored** (preexistants) | < 1 s |
| `cargo test -p vexelyn-api --test api -- --test-threads=1` | **64 passed** | 68,0 s |
| `cargo test -p vexelyn-api --lib -p vexelyn-cli -p vexelyn-server` | **46 passed** (sécurité, manifestes, etc.) | ~1 s |
| Terminal : `terminal_command_center`, `terminal_assistant_e2e`, `terminal_phase_s_e2e` | **9 passed** | ~30 s |
| Écosystème : apps(17), apps_agent, security, multicompte OAuth, websocket, ssh, global E2E, builder, mcp_permissions, CDP | **27 passed** | ~28 s |
| Reste API : agent_artifact, arbitration, artifacts, budget, dev, intelligence, model_routing, oauth_callback, replan, reviewer, system | **24 passed** | ~14 s |
| `cargo test -p vexelyn-api --test ecosystem_cdp` (après extension aux écrans) | **1 passed** | **19,3 s** |
| `cargo build --workspace --release` | **Finished** (relance incrémentale après un job de 110 s) | 1 m 32 s |

**Total tests exécutés : 296 passed, 0 failed, 4 ignored** (les 4 ignorés sont
antérieurs et documentés dans `vexelyn-automation`).

## Corrections issues de cette phase

- **WebSocket TOCTOU** : connexion épinglée sur l'adresse validée (Host/SNI
  d'origine), revalidation à chaque reconnexion ; `ws_local` couvre épinglage,
  Host, SSRF, reconnexion, limites.
- **Watchdog autonome** : arrêt sans appel vérifié par test réel (bwrap+prlimit),
  état `error` persisté.
- **Scanner** : secrets (valeurs masquées), scripts `package.json`, import
  d'avis en masse ; 10 tests unitaires + E2E.
- **CDP** : scripts node ferment désormais la socket et ont un timeout par appel
  (l'absence de fermeture provoquait des blocages) ; vérifie les 6 onglets
  Écosystème et les écrans Marketplace, Connecteurs, Plugins, MCP, Assistant.

## Limites restantes (prouvées, non maquillées)

| Limite | Preuve |
|---|---|
| SSH réel non validé | aucun `sshd`/`asyncssh` : `command -v sshd` vide ; `scripts/ssh-test-env.sh` sort en code 2 avec « sshd is not available ». known_hosts strict/allow-list/politique/audit testés sans serveur. |
| Providers OAuth externes non testés | aucun credential de test autorisé ; providers locaux validés (mono et multi-comptes). |
| CVE en ligne | avis importés localement uniquement ; mode hors ligne documenté, pas de flux OSV/RustSec automatique. |
| Scanner | motifs/secrets/lockfiles, pas d'AST ni de flot de données ; faux positifs possibles. |
| Quotas réseau fins | non implémentés ; bwrap isole ou partage le réseau via permission. |
| WebSocket | abonnements normalisés et quotas de débit absents ; sessions non restaurées. |
| SSH transfert | non implémenté (commandes uniquement). |

## Matrice de certification

| Composant | Contrôle | Test exécuté | Résultat |
|---|---|---|---|
| App Registry | CRUD, états, export/import, comptes | `apps_e2e` 17/17 | PASS |
| Connecteur REST/GraphQL | auth Vault, SSRF, retry, rate limit, policy | `apps_e2e`, `apps_agent_e2e` | PASS |
| OAuth | PKCE/state/callback/refresh/revoke/isolation multi-comptes | `oauth_callback_e2e` 3/3, `multicompte_oauth_e2e` | PASS (local) |
| WebSocket | DNS pinning, Host, limites, policy | `ws_local` 3/3, `websocket_e2e` | PASS |
| SSH | strict known_hosts, allow-list, policy, audit | `ssh_e2e` | PASS (sans serveur) |
| Sécurité | motifs, secrets, lockfiles, avis, score, quarantaine | 10 unit + `security_e2e` | PASS |
| Quotas/watchdog | prlimit réel, arrêt autonome | `quotas` 2/2, unit 4/4 | PASS |
| Noyau | agent→approbation→exécution→preuve→retrait | `ecosystem_global_e2e` | PASS |
| Studio | onglets + écrans clés | `ecosystem_cdp` | PASS |
| Non-régression | toutes crates + binaires de test | 296 passed | PASS |

## Verdict

Validation technique **complète et verte** (296 tests, release, CDP). Verdict
mission : **PARTIAL**, uniquement à cause des deux dépendances externes non
disponibles (serveur SSH réel, credentials OAuth externes) et des limites
explicites du scanner/quotas réseau, pas à cause de tests évités.
