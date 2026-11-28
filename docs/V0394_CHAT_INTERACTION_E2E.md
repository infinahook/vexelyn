# VEXELYN v0.39.4 — Interactions du chat et limites E2E

Branche: `feat/v0.39-product-experience`  
Base: `e56203d`  
Commit de départ: `1d2ce87`

## Livré

### Édition d'un message utilisateur

- `PUT /api/v1/messages/{id}` ;
- validation 1..20 000 caractères ;
- contrôle du rôle user, de la conversation et du workspace ;
- persistance du nouveau contenu ;
- suppression des messages postérieurs pour ne pas laisser une réponse
  présenter comme répondant au nouveau texte ;
- métadonnées `edited_at` et `superseded` ;
- nettoyage des pièces jointes des messages supprimés ;
- action Studio « Modifier ».

### Suppression d'un message

- `DELETE /api/v1/messages/{id}` ;
- supprime le message ciblé et les suivants ;
- nettoie les pièces jointes associées et leurs fichiers ;
- confirmation Studio.

### Régénération

- `POST /api/v1/conversations/{id}/regenerate` ;
- retrouve la dernière réponse assistant et le message user précédent ;
- supprime la réponse et les suivantes ;
- reconstruit l'historique antérieur ;
- utilise le provider/modèle de la conversation ;
- enregistre une nouvelle réponse avec `regenerated: true` ;
- action Studio « Régénérer ».

### Annulation — partielle

- `POST /api/v1/executions/{id}/cancel` ;
- met à jour l'état d'exécution à `cancelled` ;
- **ne peut pas interrompre physiquement une requête provider déjà en vol** ;
- aucun bouton Arrêter n'est affiché dans Studio : l'identifiant d'exécution
  n'est retourné qu'à la fin de l'appel synchrone, donc un bouton serait
  décoratif.

### Tests API

- `user_message_can_be_edited_and_deleted` ;
- tests PDF, images, stockage durable et intégrité conservés.

## Non livré

- édition avec branches alternatives conservant les anciennes réponses ;
- régénération multimodale avec pièces jointes antérieures ;
- annulation physique provider/streaming ;
- bouton Arrêter fonctionnel ;
- tests E2E navigateur ;
- test de redémarrage du service ;
- DOCX/XLSX/PPTX/ODT/ODS/OCR.

## Stratégie de cohérence

L'édition et la suppression utilisent une stratégie destructive explicite :
les messages postérieurs sont supprimés. Il n'existe pas encore de branches
conservant les anciennes réponses. Ce comportement est volontaire et affiché
dans la confirmation Studio.

## Validation

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          94 par défaut, OK
                                               + 4 ignorés = 98
cargo build --workspace --release               OK
```

## Non exécuté

- navigateur réel ;
- redémarrage du serveur isolé ;
- provider externe ;
- annulation d'une requête provider lente.
