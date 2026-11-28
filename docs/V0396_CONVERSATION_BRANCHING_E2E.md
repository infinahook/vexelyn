# VEXELYN v0.39.6 — Branches, E2E et fiabilité

Branche: `feat/v0.39-product-experience`  
Base: `e56203d`  
Commit de départ: `bf132a0`

## Résultat réel

Cette tranche **ne réalise pas** le système de branches conversationnelles ni
les tests E2E navigateur. Le travail livré est un test de persistance après
reconstruction complète de l'état applicatif.

## Livré

- test `attachment_and_conversation_survive_state_rebuild` :
  - base SQLite temporaire ;
  - conversation ;
  - exécution ;
  - pièce jointe texte ;
  - arrêt et reconstruction de `AppState` sur le même répertoire ;
  - conversation retrouvée ;
  - pièce jointe retrouvée ;
  - SHA-256 de 64 caractères conservé.

## Non livré

- table `branches` / `branch_id` / `parent_message_id` ;
- migration des conversations existantes vers une branche initiale ;
- édition non destructive ;
- variantes de régénération ;
- navigation/archivage/suppression de branches ;
- régénération multimodale complète ;
- tests E2E Playwright ou équivalent ;
- redémarrage d'un processus serveur isolé ;
- récupération des exécutions après arrêt brutal.

## État actuel conservé

- édition/suppression destructives des messages suivants ;
- régénération qui remplace la dernière réponse ;
- annulation locale ciblée v0.39.5 ;
- stockage durable, PDF, images, SHA-256.

## Validation

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          95 par défaut, OK
                                               + 4 ignorés = 99
cargo build --workspace --release               OK
```

## Blocage principal

Le modèle de branches exige une migration SQLite, une refonte du filtrage des
messages par branche, des API de navigation et une adaptation du frontend.
Ce chantier n'a pas été simulé. Les tests navigateur nécessitent également une
infrastructure Playwright absente du dépôt.
