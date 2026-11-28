# VEXELYN v0.39.5 — Runtime du chat

## Livré

### Identifiant d'exécution avant l'appel

Le frontend génère un UUID et l'envoie dans `RunAgentRequest.execution_id`.
`AgentRuntime::start_with_context` utilise cet identifiant au lieu d'en créer un
après coup.

### Annulation ciblée

- registre `HashMap<ExecutionId, Arc<AtomicBool>>` dans `AgentRuntime` ;
- `POST /api/v1/executions/{id}/cancel` marque uniquement cette exécution ;
- vérification aux frontières de boucle, dans le flux provider et après une
  complétion non-streaming ;
- une exécution annulée est persistée avec le statut `cancelled` et ne produit
  pas de réponse assistant tardive ;
- bouton Studio **Arrêter** visible pendant l'exécution et ciblant l'UUID.

### Streaming

Le flux existant est interrompu localement lorsqu'une annulation est détectée :
la boucle de consommation s'arrête et le flux est abandonné.

## Limites

- L'annulation physique d'une requête HTTP non-streaming n'est pas garantie par
  tous les clients ; l'arrêt local et la non-persistance tardive le sont.
- Aucune branche conversationnelle : édition/suppression suppriment toujours les
  messages suivants.
- Régénération sans reconstruction multimodale.
- Pas de test navigateur ni de redémarrage isolé.
- Pas de DOCX/XLSX/PPTX/OCR.

## API

- `POST /agents/{id}/run` accepte `execution_id` ;
- `POST /executions/{id}/cancel` ;
- `PUT /messages/{id}` ;
- `DELETE /messages/{id}` ;
- `POST /conversations/{id}/regenerate`.
