# VEXELYN — Model Fallback (état réel)

## Implémenté

`AgentRuntime::complete_with_fallback` :

- part du route principal ;
- construit les routes `fallback_models` via le routeur, avec les mêmes
  exigences de capacités ;
- tente le modèle principal ;
- jusqu'à 3 tentatives par modèle sur les erreurs classées récupérables par
  `is_retryable_provider_error` (429, 5xx, timeout, connexion, indisponibilité) ;
- backoff 250/500 ms ;
- vérifie l'annulation entre les tentatives ;
- passe au fallback suivant après échec non récupérable ou épuisement ;
- enregistre les tentatives dans `model_snapshot.attempts` ;
- n'utilise le fallback que dans le chemin non-streaming.

## Non livré

- classification typologique indépendante des messages : la classification
  existante reste basée sur le message `Provider` ;
- retry/fallback streaming ;
- persistance SQLite dédiée des tentatives et endpoint de consultation ;
- respect structuré de `Retry-After` ;
- exclusion formelle des fallbacks incompatibles avant tentative (le routeur les
  écarte, mais aucun rapport d'exclusion n'est persisté) ;
- tests HTTP déterministes de fallback ;
- fallback multi-provider prouvé ;
- annulation pendant backoff testée ;
- réponses partielles.

## Limites

Un fallback n'est jamais déclenché après un 401/403/400 ni après annulation.
Le snapshot principal reste immuable ; ses `attempts` sont ajoutés pendant
l'exécution dans le JSON persisté.
