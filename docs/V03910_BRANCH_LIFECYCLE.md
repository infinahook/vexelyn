# SYNTARA v0.39.10 — Cycle de vie des branches

## Modèle de propriété

- conversation → branches → messages ;
- chaque message possède un `branch_id` ;
- les messages copiés dans une branche enfant sont des lignes propres, pas des
  références partagées ;
- une pièce jointe appartient à un message (`attachments.message_id`) et à une
  conversation ;
- le fichier physique est nommé par UUID et référencé par `storage_name` ;
- un fichier n'est supprimé que si aucune ligne `attachments` ne référence plus
  son `storage_name`.

## Suppression d'une branche

`DELETE /api/v1/conversations/{id}/branches/{branch_id}` :

- vérifie conversation, workspace et appartenance ;
- refuse la dernière branche ;
- refuse une branche avec enfants (pas de suppression en cascade implicite) ;
- si la branche est active, choisit la branche parente ou une sœur non archivée ;
- transaction SQLite :
  - suppression des lignes d'attachement de la branche ;
  - suppression des messages de la branche ;
  - suppression de la branche ;
  - mise à jour de `active_branch_id` si nécessaire ;
- après commit, suppression physique des fichiers dont le compteur de références
  est zéro ;
- fichier absent : ignoré.

## Collecte des orphelins

`POST /api/v1/storage/gc` :

- liste les `storage_name` en base ;
- parcourt uniquement `<data_dir>/attachments` ;
- supprime les fichiers sans référence ;
- compte les fichiers manquants ;
- opération idempotente ;
- aucun chemin fourni par l'utilisateur.

## Studio

Bouton Supprimer dans la barre de branches :

- confirmation et conséquences explicites ;
- refus local si enfants ;
- rafraîchissement de la branche active et de l'historique après suppression.

## Tests

- `editing_a_message_forks_a_preserved_branch` vérifie suppression du fork,
  conservation de la branche initiale, puis refus de supprimer la dernière
  branche.
- `orphan_attachment_gc_is_idempotent` vérifie la suppression d'un fichier
  orphelin et l'idempotence.
- Les cas partagé/manquant/erreur filesystem ne sont pas encore testés.

## Limites

- Pas de cascade de branches enfants.
- Pas d'injection d'échec filesystem/transaction.
- Pas d'E2E navigateur.
- Pas de test de redémarrage processus.
