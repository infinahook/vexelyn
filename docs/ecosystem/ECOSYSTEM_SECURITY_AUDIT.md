# Ecosystem Security Audit

Branche : `feat/ecosystem-final-verification` · base `ae9564a` · `main` intacte.

## Menaces et contrôles

| Menace | Contrôle livré | Preuve |
|---|---|---|
| SSRF / DNS rebinding WebSocket | résolution unique, validation de **toutes** les IP, connexion TCP/TLS vers l'adresse validée, Host/SNI d'origine, revalidation à chaque reconnexion | `ws_local` (épinglage, Host) |
| Destinations internes (REST/WS/SSH) | listes d'IP privées/loopback/link-local/multicast refusées sauf `allow_private_http` ; hôtes SSH validés (pas d'injection d'options) | `ws_local`, `ssh_e2e` |
| TOFU SSH | `StrictHostKeyChecking=yes`, `known_hosts` obligatoire, aucune acceptation automatique | `ssh_e2e` ; `sshd` absent (script fourni) |
| Secrets dans les extensions | détection de motifs (AWS/GitHub/OpenAI/Slack/Google/clés privées), valeurs jamais affichées | test unitaire sécurité |
| Scripts d'installation | détection `preinstall/install/postinstall/prepare` dans `package.json` | test unitaire sécurité |
| Dépendances vulnérables | lockfiles Cargo/npm/yarn/pnpm, avis locaux importables (plages), score/décision | `security_e2e` |
| Attaques critiques | décision `block` ⇒ quarantaine, capacités non exécutables, exécution plugin bloquée | `security_e2e`, `quarantine_is_a_real_kill_switch` |
| Abus de ressources plugin | profils + `prlimit` RAM/CPU + timeout init + **watchdog autonome** + bwrap namespaces | `quotas.rs` (2 tests réels) |
| Contournement de politique | `ws.connect`, `ws.send`, `ssh.exec`, `connector.request` évalués par PolicyEngine avec approbations | `websocket_e2e`, `ssh_e2e`, `apps_agent_e2e` |
| Fuite de jetons OAuth | jetons uniquement au Vault, jamais rendus (HTML/JSON/CLI), références `vault://` | `oauth_callback_e2e`, `multicompte_oauth_e2e` |
| Comptes OAuth confondus | un connecteur + une référence Vault par compte, révocation isolée | `multicompte_oauth_e2e` |
| Élévation de privilèges plugin | permissions explicites, `restricted` refuse réseau/écriture même si déclarées, `cap-drop ALL` | tests quotas/profils |
| Fuite de secrets via logs | audits et erreurs n'incluent pas les valeurs ; analyse masque les motifs | revue + tests |

## Risques résiduels

1. **SSH réel non validé** : aucun `sshd`/`asyncssh` disponible. Script reproductible
   `scripts/ssh-test-env.sh` (sortie 2 ici : « sshd is not available »).
   La validation de clé d'hôte et le transfert restent non E2E.
2. **Providers OAuth externes** : aucun credential de test autorisé ; seuls des
   providers locaux sont validés (PARTIAL explicite).
3. **CVE** : pas de synchronisation réseau automatique (OSV/RustSec) ; les avis
   sont importés localement, la fraîcheur reste à la charge de l'opérateur.
4. **Scanner** : motifs/AST absent ; faux positifs/négatifs possibles.
5. **Quota réseau fin** des plugins : non implémenté (bwrap isole ou partage le
   réseau selon permission, sans débit/volume).
6. **WebSocket** : pas d'abonnements normalisés, quotas de débit absents ;
   sessions non restaurées après redémarrage (métadonnées seules).
7. **SSH transfert** : non implémenté (commandes uniquement).
8. **`ws.send`/`ssh.exec`** : l'approbation est liée à l'action canonique
   (session/commande) ; un changement de message après approbation est refusé par
   l'empreinte d'approbation existante.

## Conclusion

Les risques critiques identifiés dans la mission précédente (TOCTOU DNS,
watchdog passif, absence de détection de secrets/scripts d'installation) sont
corrigés et couverts par des tests réels. Les limites restantes sont externes ou
explicitement documentées, non maquillées.
