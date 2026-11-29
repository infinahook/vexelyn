# Ecosystem Operations

## Migrations

Séquence additive : `0017_app_registry`, `0018_app_validations`,
`0019_app_drafts`, `0020_app_accounts`, `0021_app_account_metadata`,
`0022_security_analysis`, `0023_ws_sessions`, `0024_ssh_hosts`. Aucune migration
historique modifiée ; SQLite applique les `ALTER TABLE` au démarrage. Sauvegarder
la base avant montée de version (`vexelyn backup`).

## Secrets

- Toutes les clés/tokens OAuth/API/SSH sont stockés dans le Vault existant et
  référencés (`vault://…`). Aucune valeur n'est persistée en clair.
- La suppression d'un compte/hôte supprime la référence Vault correspondante.
- Ne jamais désactiver `StrictHostKeyChecking` ni accepter une clé d'hôte
  inconnue ; fournir `known_hosts` à la création.

## Runtime plugins

- Vérifier `bwrap` et `prlimit` présents (`bwrap --version`, `prlimit --version`).
  Sans `bwrap`, les plugins refusent de démarrer.
- Profils : `restricted`, `standard`, `trusted`, `development` ; les quotas
  explicites priment. `GET /api/v1/plugins` affiche `enforced`.
- Watchdog armé dans `AppState` ; sans redémarrage du serveur, les plugins déjà
  lancés avant mise à jour ne bénéficient pas du nouveau code.

## Sécurité

- Importer les avis : `POST /api/v1/ecosystem/security/advisories/import`
  (source, ecosystem, package, range, severity, summary, fixed).
- Analyser une app : `vexelyn ecosystem analyze <app-id> --dir <source>` ;
  décision `block` ⇒ quarantaine automatique.
- Quarantaine : `vexelyn ecosystem quarantine <app-id>` ; restauration explicite
  et nouvelle vérification de connexion.

## WebSocket

- Les destinations privées exigent `security.allow_private_http=true` (tests
  uniquement). En production, laisser `false`.
- Sessions limitées à 32, messages ≤ 8 Mio, heartbeat ≥ 5 s.
- Les approbations `ws.connect`/`ws.send` suivent la politique courante.

## SSH

- Pas de `sshd` local : `scripts/ssh-test-env.sh` (port 2222) démarre un serveur
  isolé si `sshd` est disponible et affiche les variables de test.
- En cas d'échec de connexion : vérifier `known_hosts`, la clé Vault, la
  allow-list et l'audit `GET /ecosystem/ssh/hosts/{id}/executions`.

## Incident

1. Mettre l'extension en quarantaine (`POST /apps/{id}/quarantine`).
2. Révoquer les comptes/tokens concernés (`/accounts/{id}/revoke`).
3. Consulter les événements d'app et le rapport de scan.
4. Réinstaller depuis une version certifiée après correction.
