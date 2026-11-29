# Runtime isolation & quotas

## Mécanismes réellement appliqués

| Contrôle | Mécanisme | Appliqué ? |
|---|---|---|
| Namespaces (net/pid/ipc/uts/user, /proc, /dev) | `bubblewrap --unshare-all --die-with-parent --new-session` | oui (si `bwrap` présent ; sinon refus de démarrer) |
| Filesystem | `--ro-bind` install dir sauf permission `filesystem:write` ; `/tmp` tmpfs | oui |
| Réseau | `--unshare-all` sans `--share-net` sauf permission `network` | oui |
| Env | `--clearenv` + HOME/TMPDIR/PATH contrôlés | oui |
| Capabilities | `--cap-drop ALL` | oui |
| RAM | `prlimit --as=<Mo>` autour de bwrap | oui |
| CPU | `prlimit --cpu=<secondes>` | oui |
| Timeout d'initialisation | timeout autour de `McpClient::connect` | oui |
| Durée max de session | **watchdog autonome** : tâche de fond armée au démarrage, arrêt à expiration sans aucun appel ; vérification de secours lors des appels | oui |
| Taille de sortie MCP | limite MCP existante (client) | oui |
| Réseau fin (débit, volume) | non implémenté | **non** |

## Profils

| Profil | RAM | CPU | Init | Runtime | Réseau | Écriture |
|---|---|---|---|---|---|---|
| restricted | 192 Mo | 30 s | 10 s | 300 s | refusé | refusée |
| standard | 512 Mo | 300 s | 15 s | illimité | si permission | si permission |
| trusted | 1024 Mo | 600 s | 20 s | illimité | si permission | si permission |
| development | 1024 Mo | 300 s | 20 s | illimité | si permission | si permission |

Le watchdog est armé par `PluginManager::enable_autonomous_watchdog` (fait dans
`AppState`) ; sans lui, seule la vérification au prochain appel s'applique.

Les quotas explicites du manifeste (`quotas.max_memory_mb`, etc.) remplacent les
valeurs du profil. Les profils n'accordent jamais de privilège implicite : une
permission reste requise pour le réseau et l'écriture, et `restricted` les refuse
même si déclarées.

## API / vue

`GET /api/v1/plugins` expose `profile`, `quotas` (configurés) et `enforced`
(appliqués : valeurs effectives + mécanisme). Le Studio, onglet Runtime, affiche
ces valeurs et le sandbox utilisé.

## Tests

- `crates/vexelyn-plugins/tests/quotas.rs` : plugin réel sous bwrap+prlimit avec
  `max_runtime_seconds=1` ; (a) appel après dépassement ⇒ erreur quota, arrêt ;
  (b) **aucun appel** après dépassement ⇒ le watchdog autonome arrête le plugin
  et persiste `error` + raison.
- Tests unitaires : profils/quotas effectifs, arguments `prlimit`.
