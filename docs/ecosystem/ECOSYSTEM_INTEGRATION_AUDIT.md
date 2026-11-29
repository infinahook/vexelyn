# Ecosystem Integration Audit

Date : 2026-11-29 · Branche de travail : `feat/ecosystem-final-verification`
Base : `feat/ecosystem-security-platform` @ `ae9564a` · `main` @ `70c4ca7`

## Branches et intégration

| Branche | Contenu | Intégration |
|---|---|---|
| `main` @ `70c4ca7` | contient déjà tout le chantier App Ecosystem (`92f329f` : registre, connecteurs REST/GraphQL, OAuth mono-compte, MCP, capability bridge, marketplace, builder, validation, intelligence, Studio, CLI) | référence, non modifiée |
| `feat/universal-app-ecosystem` | 41 commits, base du chantier | fusionnée dans `main` (fast-forward) puis supprimée localement |
| `feat/ecosystem-security-platform` @ `ae9564a` | 8 commits : comptes enrichis, WebSocket, SSH, analyse sécurité, quotas runtime, Studio tabs, CLI | base de cette mission |
| `feat/ecosystem-final-verification` | durcissement DNS WS, watchdog autonome, scanner secrets/scripts, docs/validation | branche de travail |

`git merge-base --is-ancestor 92f329f main` : vrai. La branche de sécurité est en
avance de 8+ commits sur `main` ; aucune fusion/push effectuée.

## Composants vérifiés comme réellement intégrés dans la branche de travail

| Composant | Présent | Points de preuve |
|---|---|---|
| App Registry + import/export | oui | `0017`–`0021`, `/ecosystem/apps`, `apps_e2e` 17 tests |
| Connecteur REST/GraphQL + auth Vault | oui | `connector.request`, GraphQL policy-gated, `apps_e2e` |
| OAuth mono + multi-comptes | oui | callback/refresh/revoke, comptes `0020/0021`, `oauth_callback_e2e`, `multicompte_oauth_e2e` |
| WebSocket | oui (nouveau) | `0023`, moteur épinglé DNS, `ws_local`, `websocket_e2e` |
| SSH | oui (v1, réseau PARTIAL) | `0024`, `ssh_e2e`, allow-list unit |
| MCP (outils, allow-list, ressources/prompts) | oui | `mcp_permissions`, `mcp_stdio` |
| Capability Bridge | oui | `apps_agent_e2e` (prompt, approbation, retrait) |
| Plugin Runtime + profils/quotas/watchdog | oui | `plugins/quotas.rs` (bwrap+prlimit, watchdog autonome) |
| Marketplace/Discover | oui | `discover_lists_catalog_and_refuses_unsigned_install` |
| App Builder IA | oui | `builder_e2e` |
| Validation Engine + certification préuves | oui | `validate_app`, `security.rs::certification_level`, `security_e2e` |
| Security Analysis (statique, secrets, lockfiles, avis locaux) | oui | `security.rs` 10 tests, `security_e2e` |
| Ecosystem Intelligence | oui | `/ecosystem/intelligence`, recommandations signées |
| Quarantaine | oui | `quarantine_is_a_real_kill_switch`, scan bloquant |
| Studio (tabs Accounts/WS/SSH/Security/Runtime/Certification) | oui | CDP `ecosystem_cdp` |
| CLI `ecosystem`/`plugin` étendue | oui | `ecosystem --help`, docs/ecosystem/CLI.md |

## Divergences corrigées pendant cette mission

1. **WebSocket TOCTOU DNS** : validation puis résolution séparée remplacée par une
   connexion épinglée sur l'adresse validée (Host/SNI d'origine), revalidation à
   chaque reconnexion. Tests d'épinglage ajoutés.
2. **Watchdog runtime dépendant des appels** : ajout d'un watchdog autonome armé
   en `AppState`, arrêt sans appel, état persistant, test réel.
3. **Scanner** : ajout de la détection de secrets (valeurs masquées), scripts
   d'installation `package.json`, import d'avis en masse.
4. **Documentation** : limites WebSocket/SSH/quotas désormais explicites.

## Blocages objectifs

- **SSH réel** : aucun `sshd` ni `asyncssh` dans l'environnement ; script
  reproductible fourni (`scripts/ssh-test-env.sh`), limitation documentée.
- **Providers OAuth externes** : aucun credential de test autorisé disponible ;
  les providers GitHub/Google/Notion ne sont pas validés en réel (PARTIAL).
- **CVE en ligne** : aucune source distante synchronisée automatiquement ; avis
  locaux importables, mode hors ligne explicite.

## Conclusion

Les deux chantiers sont intégrés dans une seule branche fonctionnelle ; aucun
moteur parallèle n'a été créé. Les risques critiques identifiés (TOCTOU DNS,
watchdog passif) sont corrigés et testés.
