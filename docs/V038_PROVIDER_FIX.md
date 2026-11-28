# Correctif providers 0.38.1 — noms d'outils

## Symptôme

Un chat avec un provider DeepSeek configuré échouait avec :

```text
provider error (HTTP 400 Bad Request)
Invalid 'tools[0].function.name': string does not match pattern
Expected '^[a-zA-Z0-9_-]+$'
```

## Cause

Les outils SYNTARA sont nommés avec des points (`fs.list`, `agent.message`,
`browser.click`, etc.). Les API OpenAI-compatible et Anthropic n'acceptent que
`[a-zA-Z0-9_-]` pour les noms de fonctions. Le payload envoyait directement ces
noms.

## Correction

Encodage uniquement à la frontière provider :

- `fs.list` → `fs__list` ;
- `agent.message` → `agent__message` ;
- décodage inverse dans les réponses `tool_calls` / `tool_use`.

Le registre interne, les approvals, l'API et les fingerprints ne changent pas.

Test de régression ajouté dans `syntara-runtime`.

## Validation réelle

Après installation de 0.38.1, le chat DeepSeek ne renvoie plus l'erreur 400 de
nom d'outil. Il atteint l'API DeepSeek et renvoie maintenant :

```text
HTTP 401 Unauthorized — Authentication Fails (governor)
```

Cela signifie que la requête est correctement formée mais que la clé DeepSeek
stockée dans le Vault est refusée. Il faut :

1. déverrouiller le Vault ;
2. remplacer la clé DeepSeek par une clé valide ;
3. relancer `GET /api/v1/providers/{id}/models` ou le test du provider.

Le Vault était verrouillé au moment de la dernière vérification, donc la clé
n'a pas pu être re-testée sans le mot de passe Vault.
