# SYNTARA v0.39 — Pièces jointes

## Livré

- sélection multi-fichiers dans le composer ;
- drag-and-drop ;
- nom, type MIME, taille ;
- retrait avant envoi ;
- lecture texte côté navigateur ;
- validation backend : nom, type, taille, contenu binaire ;
- injection contrôlée dans le prompt avec mention « untrusted data » ;
- métadonnées affichées dans le message.

## Limites

- **Images non transmises** : le backend refuse `image/png`, `image/jpeg`,
  `image/webp`.
- **PDF non transmis** : extraction PDF absente.
- Pas de stockage fichier durable, pas de table d'attachments, pas de lien
  message→fichier.
- Les pièces jointes ne sont pas réinjectées dans l'historique des tours
  suivants.
- Pas de prévisualisation image/PDF.

## Sécurité

- limite 5 fichiers ;
- 1 Mo/fichier, 4 Mo total ;
- refus des types non textuels ;
- refus des contenus avec NUL ;
- nom assaini côté backend ;
- contenu non exécuté et marqué non fiable.
