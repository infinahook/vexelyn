# SYNTARA v0.39.10.1 — Intégrité du stockage

## Modèle de propriété

- `attachments.id` : identité de la référence ;
- `attachments.storage_name` : nom physique, désormais **non unique** ;
- `attachments.sha256` : empreinte du contenu, pas une clé de propriété ;
- `attachments.message_id` : message propriétaire de la référence ;
- un même fichier physique peut être référencé par plusieurs lignes
  `attachments` avec le même `storage_name` ;
- suppression physique uniquement si `COUNT(*) WHERE storage_name = ?` vaut 0.

Migration `0007_attachment_shared_storage.sql` recrée la table sans contrainte
UNIQUE et conserve toutes les lignes existantes.

## Suppression de branche

- transaction : attachments de la branche, messages, branche, branche active ;
- après commit seulement : suppression des fichiers sans référence restante ;
- fichier manquant : ignoré ;
- erreur physique : l’orphelin sera repris par le GC.

## GC

`POST /api/v1/storage/gc` :

- confine à `<data_dir>/attachments` ;
- valide les noms (`[A-Za-z0-9._-]`, pas de `..`, slash, NUL) ;
- ignore les symlinks et non-fichiers ;
- ne supprime que les noms absents de la base ;
- retourne `removed`, `missing`, `failed`, `invalid` ;
- une erreur de suppression n’interrompt pas le scan ;
- idempotent.

## Tests exécutés

- `shared_attachment_survives_branch_deletion` :
  - deux références au même `shared.bin` dans deux branches ;
  - suppression d’une branche ;
  - référence sœur conservée ;
  - fichier physique conservé ;
  - GC supprime zéro.
- `orphan_attachment_gc_is_idempotent` : fichier orphelin supprimé, second
  passage sans effet.
- `chat_attachment_is_persisted_and_downloadable` : hash altéré → HTTP 409.

## Limites

- pas de test hash vide/tronqué/trop grand ;
- pas d’injection d’échec filesystem ;
- pas de file de quarantaine persistante ;
- pas d’E2E navigateur ;
- pas de test de reconstruction pendant une suppression.
