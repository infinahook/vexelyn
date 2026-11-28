# VEXELYN v0.39 — Spécification chat

## Priorité de sélection du modèle

1. **Requête courante** (`provider_id`/`model` envoyés par le composer).
2. **Conversation** (`conversation.provider_id`/`model` persistés).
3. **Agent** (`agent.provider_id`/`model`).
4. **Routeur automatique** (capacité/coût/disponibilité).

Le modèle sélectionné est transmis à `AgentRuntime::start_with_context` et
utilisé par le routeur pour cette exécution. Il n'est pas seulement visuel.

## Historique

- Les 40 derniers messages user/assistant de la conversation sont chargés avant
  l'insertion du nouveau message.
- Ils sont envoyés comme messages `ChatMessage` réels, après le prompt système.
- Les messages système/tool de conversation ne sont pas inclus dans cette
  version.
- Les pièces jointes texte sont ajoutées au prompt courant, pas à l'historique
  persistant du message.

## Pièces jointes

- 5 fichiers maximum ;
- 1 Mo par fichier, 4 Mo au total ;
- types texte/code/JSON/CSV/Markdown ;
- validation réelle côté serveur ;
- contenu marqué comme non fiable ;
- images/PDF refusés explicitement.

## Composer

- Entrée envoie, Maj+Entrée insère une nouvelle ligne ;
- bouton trombone + glisser-déposer ;
- retrait avant envoi ;
- brouillon conservé si l'envoi échoue ;
- indicateur d'envoi ;
- bouton d'arrêt non livré.

## Limites

- Pas de streaming token par token dans le chat (SSE d'événements, pas de
  streaming provider complet).
- Pas de régénération.
- Pas de multimodal image.
