# SYNTARA v0.39.7 — Noyau des branches conversationnelles

Branche: `feat/v0.39-product-experience`  
Base: `e56203d`  
Commit de départ: `60e311a`

## Schéma SQLite

Migration `0006_branches.sql` :

```sql
branches(id, conversation_id, parent_branch_id, fork_message_id,
         archived, created_at, updated_at)
ALTER TABLE messages ADD COLUMN branch_id TEXT;
ALTER TABLE conversations ADD COLUMN active_branch_id TEXT;
```

- branche initiale `initial-<conversation_id>` pour chaque conversation ;
- messages historiques associés à cette branche ;
- branche active persistée dans `conversations.active_branch_id`.

## Diagramme

```mermaid
graph TD
  C[Conversation] --> B0[Branche initiale]
  B0 --> M1[message 1]
  B0 --> M2[message 2]
  B0 --> M3[message 3]
  B0 --> B1[Branche fork]
  B1 --> M1b[message 1 copié]
  B1 --> M2b[message 2 édité]
  C --> A[Branche active]
```

## Couche métier

`Database` expose :

- `create_branch` ;
- `get_branch` ;
- `list_branches` ;
- `set_active_branch` ;
- `set_branch_archived` ;
- `delete_branch` ;
- `list_messages_for_branch`.

## API

- `GET /api/v1/conversations/{id}/branches`
- `POST /api/v1/conversations/{id}/branches`
- `GET /api/v1/conversations/{id}/branches/{branch_id}/messages`
- `PUT /api/v1/conversations/{id}/active-branch`
- `POST /api/v1/conversations/{id}/branches/{branch_id}/archive`
- `POST /api/v1/conversations/{id}/branches/{branch_id}/restore`
- `DELETE /api/v1/conversations/{id}/branches/{branch_id}`

Toutes les routes vérifient la conversation, le workspace et l'appartenance de la
branche.

## Édition non destructive

`PUT /api/v1/messages/{id}` :

1. vérifie le message user et sa branche ;
2. crée une nouvelle branche ;
3. copie les messages antérieurs ;
4. insère une nouvelle version du message ;
5. définit la nouvelle branche active ;
6. conserve intégralement l'ancienne branche.

Test : l'ancienne branche conserve 5 messages, la nouvelle en contient 2.

## Non livré

- variantes de réponse (régénération destructive conservée) ;
- interface Studio de navigation ;
- suppression des messages d'une branche supprimée ;
- test de migration sur base pré-0006 construite manuellement ;
- E2E navigateur ;
- redémarrage processus.

## Validation

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          96 par défaut, OK
                                               + 4 ignorés = 100
cargo build --workspace --release               OK
```
