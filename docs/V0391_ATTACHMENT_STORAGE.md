# VEXELYN v0.39.1 — Stockage des pièces jointes

## État réel (v0.39.2)

- les contenus sont stockés dans `attachments/` et une table SQLite dédiée ;
- identifiant stable, SHA256, nom assaini, MIME, taille, conversation et message ;
- endpoints de liste, téléchargement et suppression ;
- nettoyage lors de la suppression de conversation.

Les limites restantes sont détaillées dans `docs/V0392_CHAT_COMPLETION.md`.

## Conséquence

Après rechargement, les métadonnées restent visibles (nom/type/taille), mais le
contenu binaire/textuel n'est pas récupérable comme pièce jointe indépendante.

## Recommandation

Ajouter une migration `attachments`, un stockage hors répertoire exécutable, des
contrôles de téléchargement et une suppression liée à la conversation.
