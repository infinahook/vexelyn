# VEXELYN v0.39.2 — État de complétion du chat

Branche: `feat/v0.39-product-experience`  
Base: `e56203d`  
Commit de départ: `75e7c88`

## Livré et testé

### Pièces jointes durables

- stockage sous `<data_dir>/attachments/<uuid>.<ext>` ;
- table `attachments` (migration `0005_attachments.sql`) ;
- identifiant stable, nom original assaini, type MIME, taille, SHA-256,
  conversation, message, statut d'extraction, date ;
- contenu texte extrait conservé ;
- API authentifiée :
  - `GET /api/v1/conversations/{id}/attachments`
  - `GET /api/v1/attachments/{id}`
  - `DELETE /api/v1/attachments/{id}` ;
- suppression de conversation : suppression des fichiers et des lignes ;
- affichage des pièces jointes durables avec lien de téléchargement ;
- test API : nom `../../notes.txt` assaini en `notes.txt`, contenu récupéré
  octet pour octet après écriture.

### Images

- PNG/JPEG/WebP, validation MIME + magic bytes, 3 images × 4 Mo ;
- payload OpenAI/Anthropic multimodal ;
- routage `needs_vision` et refus d'un modèle texte.

### Conservé

- modèle provider/conversation, historique 40 messages, texte/code/JSON/CSV/
  Markdown, copie de message, renommage/recherche/suppression de conversation.

## Partiellement implémenté

- images : comprises dans la requête courante, mais non réinjectées depuis les
  pièces jointes persistées dans les tours suivants ;
- extraction : texte uniquement ; PDF/office/OCR absents ;
- sécurité : noms assainis et chemins générés, mais pas de quarantaine ni de
  scan antivirus.

## Non livré

- PDF, DOCX, XLSX, PPTX, RTF, ODT, ODS, HTML structuré ;
- OCR ;
- édition, régénération, suppression de message ;
- annulation réelle de génération ;
- tests E2E navigateur ;
- streaming provider complet ;
- coloration syntaxique avancée.

## Migrations

`0005_attachments.sql` ajoute uniquement une table et des index. Aucune donnée
existante n'est supprimée. Les conversations existantes restent lisibles
(champs `provider_id`/`model` avec valeurs par défaut).

## Validation

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          92 par défaut, OK
                                               + 4 ignorés = 96
cargo build --workspace --release               OK
```

## Tests non exécutés

- redémarrage réel du service ;
- navigateur réel ;
- provider multimodal réel ;
- PDF ;
- annulation ;
- édition/régénération.
