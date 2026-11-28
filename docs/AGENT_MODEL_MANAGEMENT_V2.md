# SYNTARA — Agent Model Management v2 (état réel)

Branche: `feat/v0.39-product-experience`  
Commit de départ: `aedfd21`

## Livré dans cette tranche

### Snapshot de résolution

`ExecutionState` contient désormais `model_snapshot` :

- provider id et nom ;
- modèle ;
- mode de sélection ;
- profil demandé (si présent) ;
- capacités requises ;
- capacités du modèle ;
- motif ;
- date de résolution.

Le snapshot est écrit au moment où le routeur choisit le modèle, avant l'appel
provider, puis persisté avec l'exécution.

`GET /api/v1/executions/{id}` retourne l'exécution et son `model_snapshot`, avec
contrôle du workspace.

## Non livré

- profils de modèles persistés/CRUD ;
- résolution par profil ;
- fallback réellement tenté ;
- classification typée des erreurs provider ;
- snapshots de fallback/tentatives ;
- test multi-agents mission/parallel ;
- interface de profils ;
- tests snapshot dédiés.

## Compatibilité

Le champ `model_snapshot` a `serde(default)`, donc les exécutions historiques
restent lisibles. Aucune migration n'est nécessaire.
