# Ecosystem Test Report

Branche : `feat/ecosystem-final-verification` · HEAD : voir `git log` · date : 2026-11-29.

## Validations exécutées et résultats

| Commande / suite | Résultat | Durée | Preuve / remarque |
|---|---|---|---|
| `cargo fmt --all -- --check` | **OK** | ~1 s | exécuté après les derniers changements |
| `cargo clippy -p vexelyn-connectors -p vexelyn-plugins -p vexelyn-api -p vexelyn-cli --all-targets --all-features -- -D warnings` | **0 erreur** | ~10 s | dernier passage ciblé |
| `cargo clippy --workspace …` | **non terminé** | — | lancement interrompu à la demande de l'utilisateur |
| `cargo test -p vexelyn-api --test apps_e2e` | **17/17** | ~1,9 s | registre, connecteurs, comptes, quotas API/WS/SSH, sécurité |
| `cargo test -p vexelyn-api --lib security` | **10/10** | < 1 s | motifs, secrets, scripts, lockfiles, score, certification |
| `cargo test -p vexelyn-api --test security_e2e` | **1/1** | ~0,3 s | CVE simulée, correction, block+quarantaine, import bulk |
| `cargo test -p vexelyn-api --test multicompte_oauth_e2e` | **1/1** | ~1,3 s | 2 comptes OAuth, isolation, revoke ciblée |
| `cargo test -p vexelyn-connectors --test ws_local` | **3/3** | ~2,1 s | épinglage DNS, Host, SSRF, reconnexion, limites |
| `cargo test -p vexelyn-api --test websocket_e2e` | **1/1** | ~2,2 s | politique/approbation, envoi/réception/fermeture |
| `cargo test -p vexelyn-api --test ssh_e2e` | **1/1** | ~1,3 s | known_hosts obligatoire, allow-list, approbation, audit d'échec |
| `cargo test -p vexelyn-plugins --test quotas` | **2/2** | ~1,9 s | prlimit réel + **watchdog autonome sans appel** |
| `cargo test -p vexelyn-plugins --lib quota_tests` | **4/4** | < 1 s | profils, quotas explicites, args prlimit, rejets |
| `cargo test -p vexelyn-api --test ecosystem_global_e2e` | **1/1** | ~2,1 s | scénario global : analyse→quarantaine, OAuth 2 comptes→revoke isolée, agent→approbation→exécution→retrait, audit |
| `cargo test -p vexelyn-api --test ecosystem_cdp` | **1/1** | **13,87 s** | Chromium réel, 6 onglets, actions réelles ; correction d'un blocage node (socket non fermée) |
| `cargo test --workspace -- --test-threads=1` | **non terminé** | — | interrompu à la demande de l'utilisateur |
| `cargo build --workspace --release` | **non exécuté** | — | idem |

## Corrections issues des tests

- **WebSocket** : connexion épinglée sur l'adresse validée (Host/SNI d'origine), plus de
  TOCTOU ; tests d'épinglage/reconnexion.
- **Watchdog plugin** : autonome, armé en `AppState` ; test sans appel.
- **CDP** : `socket.close()` + `process.exit` + timeout par appel (les runs
  précédents pouvaient se bloquer indéfiniment).
- **Scanner** : secrets masqués, scripts d'installation, import bulk.
- **Lint** : types d'erreur de handshake autorisés dans le fixture seulement.

## Matrice de certification (extrait)

| Composant | Contrôle | Test exécuté | Résultat | Limitation |
|---|---|---|---|---|
| App Registry | CRUD/états/export | `apps_e2e` | PASS | — |
| Connecteur REST/GraphQL | auth, SSRF, retry, rate limit, GraphQL policy | `apps_e2e` | PASS | — |
| OAuth mono/multi | PKCE/state/callback/refresh/revoke/isolation | `oauth_callback_e2e`, `multicompte_oauth_e2e` | PASS (local) | providers externes non testés |
| WebSocket | DNS pinning, Host, limites, policy | `ws_local`, `websocket_e2e` | PASS | abonnements/débit non couverts |
| SSH | known_hosts strict, allow-list, policy, audit | `ssh_e2e` | PASS (config/échec) | pas de sshd local ⇒ connexion réelle non validée |
| Security analysis | motifs, secrets, lockfiles, CVE locale, score | 10 unit + `security_e2e` | PASS | pas d'AST ni flux CVE en ligne |
| Quotas/watchdog | prlimit réel, arrêt autonome | `quotas` 2 tests | PASS | quota réseau fin absent |
| Quarantaine | blocage capacités | `security_e2e`, `apps_e2e` | PASS | — |
| Studio | 6 onglets, données réelles | `ecosystem_cdp` | PASS | — |
| Noyau | agent→approbation→exécution→preuve | `ecosystem_global_e2e`, `apps_agent_e2e` | PASS | — |

## Non exécuté (honnête)

- Suite workspace complète et build release : interrompus explicitement par
  l'utilisateur pour éviter une exécution longue.
- Validation SSH contre un vrai `sshd` : impossible ici (`sshd` absent ; script
  `scripts/ssh-test-env.sh` fourni, sortie 2 = indisponibilité prouvée).
- Providers OAuth GitHub/Google/Notion réels : aucun credential de test autorisé.
- Clippy workspace complet : seul le clippy ciblé a été validé après les derniers
  correctifs.
