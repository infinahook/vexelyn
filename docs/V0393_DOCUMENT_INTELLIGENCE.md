# SYNTARA v0.39.3 — Intelligence documentaire

Branche: `feat/v0.39-product-experience`  
Base: `e56203d`  
Commit de départ: `fb42f5d`

## Formats réellement pris en charge

| Format | Extraction | Test réel |
|---|---|---|
| PDF texte | `pdf-extract` 0.7.12, par page | oui, fixture PDF générée |
| TXT / Markdown / code | UTF-8 | oui via tests d'attachement |
| JSON / XML / YAML / CSV | texte UTF-8 | oui (même chemin texte) |
| PDF scanné | détecté comme `needs_ocr` | non |
| DOCX/XLSX/PPTX/RTF/ODT/ODS/HTML | non implémenté | non |
| OCR | non implémenté | non |

## PDF

- validation `%PDF-` ;
- taille maximale 10 Mo ;
- 100 pages maximum ;
- extraction page par page ;
- texte stocké avec marqueurs `--- Page N ---` ;
- PDF vide → `needs_ocr` ;
- PDF protégé/corrompu → erreur explicite ;
- texte persistant dans `attachments.extracted_text`.

## Stockage et intégrité

- fichiers dans `<data_dir>/attachments/` ;
- nom de stockage UUID, jamais le nom utilisateur ;
- SHA-256 calculé à l'écriture ;
- vérification à chaque téléchargement ;
- téléchargement altéré → HTTP 409 ;
- suppression de conversation → suppression fichiers + lignes.

## Historique documentaire

À chaque tour :

- les 8 dernières pièces jointes de la conversation sont examinées ;
- les textes extraits sont ajoutés au prompt dans une section explicitement
  marquée comme données non fiables, plafonnée à 30 000 caractères ;
- les 3 dernières images sont relues, leur SHA-256 vérifié et renvoyées comme
  images au modèle si celui-ci a la capacité vision ;
- les images ne sont pas envoyées silencieusement à un modèle texte.

## Sécurité

- types MIME allowlist ;
- signature PDF/images ;
- refus des noms vides ou trop longs ;
- noms assainis ;
- chemins générés ;
- contenu documentaire non fiable, jamais instruction système ;
- accès API authentifié et vérification workspace.

## Tests exécutés

- `pdf_attachment_is_extracted_with_page_text` ;
- `chat_attachment_is_persisted_and_downloadable` (nom `../../notes.txt`, SHA,
  téléchargement, altération → 409) ;
- tests images/multimodal et rejet de signature invalide ;
- tests de non-régression chat/conversations.

## Non testé / non livré

- redémarrage réel du service avec réouverture de la base ;
- navigateur E2E ;
- OCR ;
- formats bureautiques ;
- édition/régénération/suppression de message ;
- annulation de génération ;
- provider multimodal réel (clé DeepSeek HTTP 401).
