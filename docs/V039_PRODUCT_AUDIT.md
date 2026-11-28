# SYNTARA v0.39 — Audit fonctionnel produit

Base: v0.38.2 (`e56203d`). Branche: `feat/v0.39-product-experience`.

## Constat principal

Le backend expose déjà la majorité des capacités, mais le Studio ne les rendait
pas toutes accessibles. Les manques prioritaires du chat étaient :

- sélection du modèle/provider absente ;
- historique de conversation non transmis à l'agent ;
- pièces jointes absentes ;
- actions message limitées ;
- suppression de conversation disponible depuis v0.38.2.

## Chat — état après cette tranche

| Capacité | État |
|---|---|
| sélection provider/modèle | RÉELLE dans le composer |
| modèle utilisé pour la requête | RÉEL (`provider_id`/`model` envoyés) |
| préférence persistée | conversation (`provider_id`,`model`) |
| historique envoyé | RÉEL (40 derniers messages user/assistant) |
| pièces jointes texte/code/JSON/CSV/Markdown | RÉELLES |
| images | REFUSÉES explicitement |
| PDF | REFUSÉS explicitement |
| copie de message | RÉELLE |
| régénération | REPORTÉE |
| édition/suppression de message | REPORTÉE |
| E2E navigateur | ABSENTE |

## Autres pages — audit de complétude

| Page | Présent | Manquant / reporté |
|---|---|---|
| Conversations | liste, ouverture, suppression, historique | recherche, filtre, renommage, archivage, duplication, pièces jointes durables |
| Agents | CRUD, activation, versions, modèles, outils | duplication, édition avancée des permissions, mémoire/compétences dédiées |
| Providers | CRUD, test, modèles, clés Vault, statut | édition en place du provider, quotas, latence historique |
| Missions | création, plan, suivi, reprise, annulation, approbations | rollback automatique, édition du graphe |
| Workflows | éditeur, validation, exécution, reprise | import/export, duplication, déclencheurs avancés |
| Fichiers | explorer, lecture, confinement | téléchargement binaire, renommage, suppression UI complète |
| Terminal | sessions PTY, WS | redémarrage, historique persistant, plein écran |
| Browser/Computer | sessions, captures, actions, arrêt | historique d'actions UI, reconnexion |
| Plugins/Marketplace | installation, signature, sandbox, révocation, catalogue | mise à jour/rollback, index public |
| Connecteurs/MCP | CRUD, test, OAuth, outils | presets fournisseurs, ressources MCP |
| Mémoire/Connaissances | recherche, ajout, ingestion | provenance/confiance, contradictions, export |
| Vault | unlock/lock, secrets, révélation auditée | rotation planifiée |
| Notifications | canaux, test, file, retry, archive | préférences UI fines, export |
| Paramètres | thème, providers, sauvegardes | page unique de configuration chat/réseau/agents |

## Risques UX identifiés

- Les sélecteurs dépendent de providers configurés ; sans provider, le chat
  reste bloqué et doit expliquer pourquoi.
- Les pièces jointes non texte sont refusées : le message d'erreur doit être
  explicite.
- Le modèle par conversation n'est pas affiché dans la liste des conversations.
- Le rendu Markdown reste basique (pas de coloration syntaxique dédiée).
