# VEXELYN — Agent Model Management

## Livré

### Configuration agent

Chaque agent possède :

- `provider_id` et `model` ;
- `model_mode` : `inherit`, `fixed`, `automatic`, `quality`, `speed`,
  `economy` ;
- `required_capabilities` : `vision`, `tool_calling`, `long_context`, `local`,
  etc. ;
- `fallback_models` (stockés et validés) ;
- `model_profile_id` (stocké).

Les agents historiques sans ces champs désérialisent en `inherit`.

### Résolveur

`agent_route_requirements` (runtime) :

- `inherit`/`fixed` conservent provider et modèle ;
- `automatic`/`quality`/`speed`/`economy` retirent provider/modèle et laissent
  le routeur choisir ;
- `vision`/`image_input` active `needs_vision` ;
- `tool_calling`/`tools` active `needs_tools` ;
- `long_context` impose 32 768 tokens ;
- `local` active `prefer_local`.

Le runtime appelle ce résolveur à chaque exécution d’agent.

### Studio

Formulaire agent :

- mode de sélection ;
- provider ;
- modèle issu des providers configurés, filtré par provider.

### API

`POST/PUT /api/v1/agents` accepte `model_mode`, `fallback_models`,
`required_capabilities`, `model_profile_id`.

`fallback_models[].provider_id` doit référencer un provider configuré.

### Tests

- `agent_resolver_keeps_fixed_and_drops_model_for_automatic` ;
- `deterministic_provider_regeneration_preserves_two_branches` utilise un agent
  en mode `fixed` et un provider déterministe.

## Non livré (v2 toujours partiel)

- registre de modèles séparé : les modèles restent ceux des `ProviderRecord` ;
- CRUD de profils et résolution par profil : absents ;
- exécution réelle des fallbacks : absente ;
- classement Quality/Speed/Economy basé sur latence/coût mesurés ;
- snapshot immuable : ajouté en v2 (ExecutionState.model_snapshot + GET /executions/{id}), non couvert par un test dédié ;
- interface de gestion des profils ;
- tests multi-agents/mission et E2E navigateur.

## Limites

Les modes Quality/Speed/Economy sont actuellement équivalents au routage
automatique. Les fallbacks ne sont pas encore tentés. Aucune capacité n’est
inventée : seules les capabilities déclarées par le provider sont utilisées.
