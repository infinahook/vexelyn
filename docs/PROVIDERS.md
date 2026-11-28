# Providers

## Types supportés

- OpenAI-compatible (`/v1/chat/completions`) : OpenAI, Ollama, OpenRouter,
  DeepSeek, Groq, Together, xAI, Mistral, endpoints locaux.
- Anthropic Messages (`/v1/messages`), non-streaming.
- Provider personnalisé OpenAI-compatible.

## Configuration

Un provider stocke :

- nom, kind, base URL ;
- modèle par défaut et catalogue éventuel ;
- capacités déclarées : streaming, tool calling, vision, structured output,
  json mode, contexte maximal ;
- coûts par million de tokens ;
- référence Vault de la clé API.

## Routeur

Sélection par :

- provider/model demandé ;
- tool calling requis ;
- vision ;
- contexte minimal ;
- coût maximal ;
- préférence locale ;
- circuit breaker : 3 échecs / 60 s.

## Limites

- Les capacités sont déclaratives ; aucun probe automatique.
- Gemini natif absent.
- Anthropic streaming absent.
- Retry borné sur completion non-streaming.
- Coûts fournis par l'utilisateur.

## Validation

Les providers réels nécessitent une clé utilisateur. Les tests actuels couvrent
le routeur et les erreurs ; les appels live ne sont pas revendiqués.
