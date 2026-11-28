# SYNTARA — Model Profiles (v2.1)

## Persistance

Migration `0008_model_profiles.sql` :

```sql
model_profiles(id, workspace_id, name, data, created_at, updated_at,
               UNIQUE(workspace_id, name))
```

Le JSON `data` contient le `ModelProfile` complet. Aucun credential.

Profils intégrés créés à la première liste d'un workspace :

`fast`, `balanced`, `reasoning`, `coding`, `vision`, `economy`, `local`.

Ils ne sont pas recréés si des profils existent déjà.

## CRUD / API

- `GET /api/v1/model-profiles`
- `POST /api/v1/model-profiles`
- `GET /api/v1/model-profiles/{id}`
- `PUT /api/v1/model-profiles/{id}`
- `DELETE /api/v1/model-profiles/{id}`
- `POST /api/v1/model-profiles/{id}/duplicate`

Suppression refusée si un agent référence le profil.
Isolation workspace sur lecture/modification/suppression.

## Résolution runtime

`AgentRuntime::effective_agent` :

1. charge l'agent ;
2. si `model_profile_id`, charge le profil et vérifie son workspace ;
3. si l'agent est en mode `inherit`, prend le mode du profil ;
4. complète provider/modèle/fallbacks/capacités uniquement s'ils sont absents
   sur l'agent ;
5. `min_context >= 32768` ajoute `long_context` ;
6. `prefer_local` ajoute `local` ;
7. passe l'agent effectif à `agent_route_requirements`.

Priorité : agent explicite > profil > routeur.

## Snapshot

`ExecutionState.model_snapshot` contient provider, modèle, mode, profil demandé,
nom du profil, date de version, empreinte SHA-256 du JSON du profil, capacités
requises, capacités du modèle, paramètres effectifs et date. Il est persisté avec
l'exécution et lu par `GET /executions/{id}`.

## Studio

- page **Profils de modèles** : liste, création, modification, duplication,
  suppression ;
- formulaire agent : sélecteur de profil ;
- les modèles/capacités viennent de l'API providers/profils.

## Tests

- `profile_parameters_reach_the_http_provider_payload` : serveur HTTP local réel,
  capture de deux requêtes (profil seul puis surcharges agent), vérification de
  `temperature`, `top_p`, `max_tokens`, `frequency_penalty`, `presence_penalty`,
  `reasoning_effort`, et comparaison snapshot/payload.
- Tests frontend `web/test/agent-form.test.cjs` (6 scénarios) sur le module
  réellement utilisé par le formulaire Studio.
- `model_profile_crud_and_duplicate` ;
- `deterministic_provider_regeneration_preserves_two_branches` crée un profil
  fixe, l'affecte à un agent sans provider/modèle, exécute le runtime et vérifie
  le snapshot (`model=deterministic`, `profile_id`).
- Tests API/runtime existants conservés.

## Limites

- fallback non exécuté ;
- profils « quality/speed/economy » : pas d'algorithme de classement ;
- fusion champ par champ via `parameter_overrides` ; si l'agent a
  `parameters_explicit` sans liste d'overrides, tous les champs sont considérés
  explicites (compatibilité UI actuelle) ;
- pas de test inter-workspace multi-base ;
- pas d'E2E navigateur ;
- suppression non transactionnelle avec réaffectation automatique (refusée).


## Studio — héritage explicite

Chaque paramètre possède une case Personnaliser. Seuls les champs cochés sont
envoyés dans `parameter_overrides` et `parameters`. Les autres restent hérités
du profil. `parameters_explicit=false` est envoyé lorsqu'aucun champ n'est
personnalisé, ce qui permet de revenir à l'héritage.
