# VEXELYN v0.39.8 — Studio des branches

## Livré

- barre de branches dans l'assistant :
  - sélecteur de branche active ;
  - nombre de branches ;
  - indication branche initiale / bifurcation ;
  - état archivé ;
- changement de branche :
  - `PUT /conversations/{id}/active-branch` ;
  - rechargement des messages filtrés par branche ;
  - conservation de la branche active au rechargement ;
- archivage/restauration ;
- comparaison par préfixe commun jusqu'au point de bifurcation ;
- édition : la branche créée par le backend devient active et l'historique est
  rechargé.

## API utilisée

- `GET /conversations/{id}/branches`
- `GET /conversations/{id}`
- `GET /conversations/{id}/branches/{branch_id}/messages`
- `PUT /conversations/{id}/active-branch`
- `POST /conversations/{id}/branches/{branch_id}/archive`
- `POST /conversations/{id}/branches/{branch_id}/restore`

## Non livré

- tests E2E navigateur ;
- test de migration pré-0006 construit manuellement ;
- interface de suppression de branche ;
- suppression des messages d'une branche supprimée ;
- variantes de régénération ;
- DOCX/XLSX/PPTX/OCR.

## Tests

- tests Rust/API existants : 96 par défaut, 4 ignorés, 100 total ;
- test de branche API : édition, préservation de 5 messages, fork de 2 messages,
  bascule de branche ;
- **aucun test navigateur exécuté**.
