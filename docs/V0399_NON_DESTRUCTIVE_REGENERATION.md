# SYNTARA v0.39.9 — Régénération non destructive

## Modèle

Aucune nouvelle table : les variantes réutilisent le modèle de branches v0.39.7.

```mermaid
graph TD
  C[Conversation] --> B0[Branche initiale]
  B0 --> U[Message utilisateur]
  U --> R1[Réponse 1]
  U --> B1[Branche variante]
  B1 --> U1[User copié]
  B1 --> R2[Réponse 2]
```

Chaque régénération :

1. lit la branche active ;
2. trouve la dernière réponse assistant et le message user précédent ;
3. crée une branche enfant avec `fork_message_id = user message` ;
4. copie le contexte jusqu'au message user inclus ;
5. définit la nouvelle branche active ;
6. génère et insère la nouvelle réponse dans cette branche.

L'ancienne branche et sa réponse ne sont jamais supprimées.

## API

`POST /api/v1/conversations/{id}/regenerate` retourne désormais `branch_id`.

La sélection d'une variante = sélection de branche :

`PUT /api/v1/conversations/{id}/active-branch`.

## Studio

- bouton Régénérer ;
- barre de branches ;
- compteur de variantes partageant le même point de bifurcation ;
- sélection d'une variante ;
- continuation depuis la branche active.

## Limites

- aucun test provider déterministe n'a produit deux réponses complètes ;
  sans provider, la branche est créée mais la génération échoue ;
- images/PDF non réinjectés lors de la régénération ;
- pas de test migration pré-0006 ;
- pas d'E2E navigateur ;
- suppression de branche incomplète.
