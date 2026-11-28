# VEXELYN v0.38 — Revue technique indépendante

Date: 2026-11-28  
Branche: `feat/v0.38-production-hardening`  
HEAD examiné: `fc9a935`  
Référence: `41787ed` (v0.37.0)

## 1. État du dépôt

- Branche active : `feat/v0.38-production-hardening`.
- HEAD : `fc9a93536cac8267a429e4a7c6f3479b7252389d`.
- Working tree au début de la revue : propre.
- 18 fichiers modifiés depuis `41787ed`, 7 fichiers de documentation ajoutés.
- Aucun fichier non suivi hors documentation.
- Aucune modification non incluse dans le commit de départ.

## 2. Constats et corrections

### CRITIQUE

Aucun défaut critique non corrigé identifié dans le périmètre testable.

### ÉLEVÉ — Provider retry répétait les erreurs non récupérables

- **Fichier :** `crates/vexelyn-runtime/src/agent.rs`.
- **Constat initial :** la boucle répétait toute erreur `Provider` trois fois, y
  compris 401/403, 404 et requêtes invalides.
- **Preuve :** `fc9a935` bouclait sur `Err(error)` sans classification.
- **Correction réalisée :** `is_retryable_provider_error` limite le retry aux
  erreurs transitoires (429, 5xx, timeout, connexion, indisponibilité).
- **Test ajouté :** `provider_retry_is_restricted_to_transient_errors`.
- **Statut :** corrigé.

### ÉLEVÉ — Injection d'options SSH via user/host

- **Fichier :** `crates/vexelyn-world/src/computer.rs`.
- **Constat initial :** `user` pouvait commencer par `-` et `host` pouvait
  contenir `@`/`:`, permettant une ambiguïté d'argument SSH.
- **Preuve :** validation limitée à `host.starts_with('-')`, whitespace et `@`
  côté user uniquement.
- **Correction réalisée :** `validate_remote_target` rejette `-`, `@`, `:`, `/`,
  backslash et whitespace des deux côtés.
- **Test ajouté :** `remote_target_rejects_option_injection`.
- **Statut :** corrigé.

### MOYEN — Les actions Computer en échec n'étaient pas auditées

- **Fichier :** `crates/vexelyn-api/src/routes/computer.rs`.
- **Constat initial :** audit uniquement après `session.action(...).await?`.
- **Correction réalisée :** audit `result: error` avant retour d'erreur.
- **Confidentialité :** seuls type d'action, session et mode sont enregistrés.
- **Statut :** corrigé.

### MOYEN — Env de l'hôte dans les plugins

- **Fichier :** `crates/vexelyn-plugins/src/manager.rs`.
- **Constat :** `--clearenv` et `--cap-drop ALL` sont présents ; `HOME` et
  `TMPDIR` sont fixés à `/tmp`.
- **Test ajouté :** le plugin `hello` vérifie qu'une variable
  `VEXELYN_TEST_SECRET` de l'hôte vaut `absent` dans le sandbox.
- **Statut :** vérifié.

### MOYEN — `/etc` est monté en lecture seule en entier

- **Fichier :** `crates/vexelyn-plugins/src/manager.rs`.
- **Constat :** les plugins peuvent lire tout fichier world-readable de `/etc`
  (configurations, certificats, éventuels secrets mal placés). Aucun accès
  `/home`, `/run` ou socket X11.
- **Recommandation :** remplacer par des binds minimaux (`/etc/ssl/certs`,
  `/etc/resolv.conf` si réseau, `/etc/passwd`, `/etc/group`, `/etc/hosts`).
- **Statut :** non corrigé — choix de compatibilité à valider.

### MOYEN — Pas de seccomp ni de limites CPU/mémoire

- **Fichier :** `crates/vexelyn-plugins/src/manager.rs`.
- **Constat :** bubblewrap fournit namespaces, caps et réseau, mais pas de
  seccomp dédié ni de rlimit.
- **Recommandation :** profil seccomp et `prlimit`/cgroup.
- **Statut :** non corrigé, documenté.

### MOYEN — SSH réel non validé

- **Fichier :** `crates/vexelyn-world/src/computer.rs`.
- **Constat :** `StrictHostKeyChecking=yes` et `BatchMode=yes` sont bien
  appliqués, mais le test est un faux `ssh`. Un vrai hôte, known_hosts, clé
  modifiée et timeout ne sont pas testés.
- **Statut :** limite de validation, documentée.

### FAIBLE — Métriques

- **Fichier :** `crates/vexelyn-api/src/routes/core.rs`.
- Authentification testée ; aucun secret exposé ; compteurs issus de requêtes
  SQL et du service d'approbations.
- Pas de test de concurrence ; pas de content-type Prometheus explicite.
- **Statut :** acceptable, à compléter.

### FAIBLE — Paquets

- Les paquets `dist/` construits avant les corrections de revue ne correspondent
  pas nécessairement au HEAD corrigé.
- **Action :** reconstruire après commit ; ne pas publier.

## 3. Validations exécutées

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          86 par défaut, OK
                                               + 4 ignored = 90 total
cargo build --workspace --release               OK
```

Tests live exécutés manuellement :

- remote fake-SSH : OK, `StrictHostKeyChecking=yes` vérifié ;
- plugin hello + isolation env : OK ;
- isolation réseau plugin : OK.

Tests non exécutés ici :

- browser live, local Xvfb, container (déjà validés en tranches 0.37) ;
- vrai SSH/provider/Telegram/SMTP ;
- E2E Studio navigateur.

## 4. Régressions

Aucune régression détectée sur les tests par défaut. Les changements sont
localisés :

- plugins : ajout d'options bwrap ;
- SSH : options et validation ;
- Computer API : audit ;
- provider : retry ;
- API : `/metrics` ;
- version/documentation.

Les migrations ne changent pas dans ce commit ; la base 0.37 reste compatible.

## 5. Verdict

**APPROUVÉ SOUS RÉSERVE.**

La branche est cohérente, les tests passent et les défauts ÉLEVÉ identifiés ont
été corrigés avec tests. Elle ne doit pas être publiée en l'état sans :

1. reconstruction et vérification des paquets après les corrections de revue ;
2. décision sur le montage `/etc` des plugins ;
3. validation d'un vrai hôte SSH et d'un vrai provider ;
4. validation des intégrations Telegram/SMTP réelles ;
5. revue humaine de la politique host/remote Computer.

## Décision humaine

Après cette revue, l'utilisateur a explicitement autorisé la publication et
l'installation. La release v0.38.0 et l'installation système ont été réalisées
sur cette base. Le verdict de revue reste « approuvé sous réserve » : les
validations réelles (SSH, provider, Telegram, SMTP) restent à effectuer par
l'exploitant.
