# SYNTARA v0.39.1 — Stockage des pièces jointes

## État réel

- les contenus texte et images sont envoyés dans la requête de chat ;
- les métadonnées (nom, type, taille) sont enregistrées dans le message ;
- il n'existe **pas** de table dédiée, de fichier durable, d'identifiant stable,
  de SHA256, de endpoint de téléchargement ni de nettoyage des orphelins.

## Conséquence

Après rechargement, les métadonnées restent visibles (nom/type/taille), mais le
contenu binaire/textuel n'est pas récupérable comme pièce jointe indépendante.

## Recommandation

Ajouter une migration `attachments`, un stockage hors répertoire exécutable, des
contrôles de téléchargement et une suppression liée à la conversation.
