# Audit technique — NOD

**Dépôt audité :** <https://github.com/n8n-io/nod>  
**Commit audité :** `4178ac0f7e712dd3c1e392e0161aec81af8beb64` (2026-11-27)  
**Licence :** Apache License 2.0, avec un composant GPL-3.0 (voir
`LICENSE_REVIEW.md`)  
**Nature :** agent personnel open source de n8n, serveur TypeScript/Fastify,
desktop Electron, PostgreSQL, computer use et navigateur.

Cet audit décrit le fonctionnement observé. Aucun code n'est copié.

## 1. Ce que le dépôt fait réellement

NOD est un agent personnel qui :

- tourne sur la machine de l'utilisateur avec le modèle choisi ;
- agit dans Gmail, Calendar, Slack, Notion et sur des sites web ;
- demande avant d'envoyer, publier, payer ou modifier ;
- possède un Vault pour les identifiants et un « trust check » côté serveur ;
- propose des tâches, des schedules, de la mémoire et un ordinateur isolé ;
- utilise un serveur PostgreSQL et un desktop Electron.

Le dépôt est une « research preview » selon son README. Il contient 31 fichiers
de tests d'intégration dans `tests/` et des tests unitaires répartis dans le
code. Les documents `docs/src/content/docs/trust/*` décrivent précisément les
garanties et les limites.

## 2. Architecture observée

- `src/ports/` : contrats (agent, computer, decisions, memory, key-store,
  integrations, models, etc.).
- `src/runtime/` : boucle de tour, outils, prompt, traitement du contenu non
  fiable, navigateur.
- `src/providers/` : implémentations (pi, OpenAI, OpenRouter, keychain,
  browser, local speech, etc.).
- `src/server/` : serveur Fastify, base PostgreSQL, trust, approvals, vault,
  memory, schedules, canaux.
- `desktop/` : application Electron, base locale et runtime packagé.
- `evals/` : évaluations de capacités.

NOD utilise PostgreSQL côté serveur, y compris en local. Le desktop embarque un
runtime Node. Les canaux incluent Telegram et WhatsApp ; le dépôt déclare
`@whiskeysockets/baileys`, une bibliothèque WhatsApp non officielle, ce que
SYNTARA n'utilisera pas.

## 3. Trust check et approbations — le mécanisme central

Le serveur ne fait pas confiance au prompt. Avant une action externe, il appelle
un **checker** qui reçoit :

- les mots exacts de l'utilisateur (messages récents, instructions planifiées,
  règles durables, instruction permanente) ;
- l'action exacte, ses arguments et, pour le navigateur, la cible, le contrôle,
  le formulaire, la méthode HTTP et les valeurs saisies ;
- éventuellement l'état courant d'une ressource modifiée.

Le checker répond `run: true/false` et cite la source d'autorisation. Le serveur
vérifie ensuite que :

- la citation provient bien des mots de l'utilisateur ;
- l'action et les arguments n'ont pas changé entre la revue et l'exécution ;
- le compte, le chemin d'accès et la révision n'ont pas changé ;
- une approbation donnée pour une action ne couvre pas une autre action.

Les décisions de type paiement, suppression, publication ou changement de
compte nécessitent une approbation explicite. Un « oui » ne s'applique qu'à
l'action exacte sauvegardée. Une action déjà exécutée ne peut pas être rejouée
automatiquement sans une nouvelle revue.

**Enseignement :** la sécurité est une propriété du serveur. Le modèle peut
proposer, jamais autoriser. SYNTARA implémente un `PolicyEngine` déterministe,
des approbations liées à une empreinte d'action, et une vérification
d'empreinte juste avant l'exécution.

## 4. Contenu non fiable et injection de prompt

NOD enveloppe les résultats externes (pages, emails, fichiers, outils MCP)
dans un bloc textuel explicitement marqué comme données, et neutralise les
balises qui pourraient clore ce bloc. Il ne prétend pas détecter toutes les
injections : il limite les conséquences par le trust check, le Vault et les
approbations. La mémoire automatique n'apprend que des messages de
l'utilisateur, avec citation vérifiée.

**Enseignement :** SYNTARA adopte le même principe de défense en profondeur :
- type `Untrusted<T>` dans le domaine ;
- enveloppe de prompt non falsifiable ;
- provenance et niveau de confiance sur chaque souvenir ;
- politiques serveur indépendantes du modèle ;
- aucun contenu externe ne peut créer une approbation ou élargir une permission.

## 5. Vault

NOD stocke des identifiants, mots de passe, cartes et codes à usage unique. Le
Vault les injecte dans une opération autorisée sans les donner au modèle. Chaque
utilisation est journalisée. Les limites documentées sont explicites : le
serveur et le navigateur peuvent lire les valeurs, il n'y a pas de HSM, et le
modèle peut saisir un secret qu'il connaît déjà.

**Enseignement :** SYNTARA utilise un coffre chiffré au repos
(XChaCha20-Poly1305 + Argon2id), des références opaques, une journalisation
d'accès, un verrouillage automatique et une API `reveal` séparée et auditée.
Le modèle ne reçoit jamais la valeur ; les outils reçoivent une référence
résolue uniquement au moment de l'opération autorisée.

## 6. Computer use et navigateur

NOD documente :

- un ordinateur isolé (workspace, conteneur) ;
- un navigateur avec CDP/agent-browser, sessions, cookies et téléchargements ;
- des contrôles de fichiers locaux avec racines autorisées et protections
  TOCTOU ;
- des limites sous Wayland (certaines actions de fenêtre ne sont pas possibles) ;
- des garde-fous côté serveur pour les applications sensibles (gestionnaires de
  mots de passe, terminaux, réglages système, wallets).

**Enseignement :** SYNTARA refuse le mode hôte par défaut, n'expose que des
racines explicites, vérifie les chemins canoniques, et sépare le navigateur
du terminal. Les pages web ne peuvent jamais modifier une politique.

## 7. Mémoire, connaissances, MCP et planification

- Mémoire à provenance, avec citations et contrôle utilisateur.
- Mémoire automatique limitée aux messages de l'utilisateur.
- Schedules persistants avec fuseaux horaires et reprises.
- MCP côté client, outils traités comme non fiables.
- Évaluations de capacités dans `evals/`.

**Enseignement :** SYNTARA stocke chaque souvenir avec source, confiance,
portée et statut ; la recherche hybride utilise FTS5 et, plus tard, des
embeddings. Les outils MCP sont enregistrés avec un niveau de confiance
« externe » et passent par le PolicyEngine.

## 8. Limites observées

- Très grande dépendance à PostgreSQL et à un runtime Node.
- Le trust check repose sur un modèle : il peut se tromper ; les documents le
  reconnaissent.
- Le Vault n'est pas matériellement isolé.
- Certaines garanties dépendent du système d'exploitation.
- Le dépôt inclut un composant GPL-3.0 (synthèse vocale locale), ce qui
  empêcherait une reprise directe dans un produit Apache-2.0 sans conformité
  supplémentaire.
- WhatsApp passe par une bibliothèque non officielle.

## 9. Ce que SYNTARA ne reprend pas

- Aucun code TypeScript, aucun schéma PostgreSQL, aucun composant Electron.
- Aucun nom, logo, texte ou jeu de données.
- Aucune dépendance à PostgreSQL pour le mode local.
- Aucun composant GPL.
- Aucune intégration WhatsApp non officielle.
