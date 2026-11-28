# VEXELYN Capability Resolver v1

## Livré

`CapabilityResolver` (crates/syntara-runtime/src/capability.rs) résout l'usage
d'un outil par un agent lié à une extension.

États exposés dans `CapabilityDecision` :

- `declared` : capacité ou permission déclarée dans le manifeste ;
- `verified` : persistée uniquement après vérification explicite. L'empreinte
  SHA-256 couvre extension, version, manifeste, capacité, outil, dépendances et
  version runtime ; TTL 24 h. Une empreinte différente ou une expiration
  invalide la vérification.
- `available` : outil présent dans le registre runtime ;
- `authorized` : permission persistée `granted` non expirée ;
- `executable` : extension active + déclarée + vérifiée + disponible + autorisée.

L'absence d'extension sur l'agent conserve le comportement historique (aucun
contrôle Ecosystem).

Intégration AgentRuntime : `enforce_ecosystem_tool` appelle le résolveur avant
`ToolExecutor`. Un refus est audité (`permission.check_failed`) et bloque
l'outil.

Intégration ModelRouter : après sélection, `resolve_model_capabilities` vérifie
tool calling, vision et streaming requis. Le routeur historique reste
responsable de la sélection.

## Limites

- la vérification est explicite et horodatée (source/version) ;
- une capacité peut être marquée vérifiée sans test fonctionnel du provider,
  uniquement par présence de l'outil ;
- endpoint de vérification ajouté ; pas encore d'API de résolution/consultation complète ;
- pas d'affichage Studio ;
- le ModelRouter ne consulte pas encore un registre de capacités vérifiées
  persistant ;
- pas de tests unitaires de `resolve_model_capabilities`.


## ModelRouter pré-sélection

`RouteRequirements` transporte désormais `needs_streaming`, `needs_embeddings`
et `needs_structured_output`. Le routeur élimine ces modèles avant le scoring.
La validation post-sélection reste une défense supplémentaire.


## Invalidation testée

Le test runtime vérifie qu'après modification de la version d'extension en
SQLite, la vérification existante ne correspond plus à l'empreinte et que
l'exécution est refusée avant effet de bord.

## API diagnostic

`GET /api/v1/ecosystem/extensions/{id}/capabilities` retourne les capacités
déclarées et leurs métadonnées de vérification. Aucune interface Studio n'est
encore branchée.

## Tests TTL

Le test runtime force `expires_at` dans le passé après une vérification
positive, supprime le fichier cible et prouve que le même agent est refusé.
