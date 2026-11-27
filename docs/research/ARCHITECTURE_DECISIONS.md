# Décisions d'architecture (ADR condensées)

## ADR-001 — Rust natif, local-first

**Statut :** accepté.

Le noyau, l'API, la CLI, le stockage et les moteurs d'exécution sont en Rust
stable. SQLite est le mode local par défaut. PostgreSQL reste une cible
d'adaptation pour le mode serveur, mais n'est pas requis par la première
livraison. Le serveur écoute sur `127.0.0.1` par défaut.

**Conséquence :** un seul binaire peut servir le Studio, l'API et la CLI ; aucun
runtime Node/Electron n'est requis pour le cœur.

## ADR-002 — Workspace par domaines, pas par mode

Le workspace contient des crates de domaine, pas 40 micro-crates vides :

| Crate | Responsabilité |
|---|---|
| `syntara-domain` | types métier, contrats, erreurs, événements |
| `syntara-store` | pool SQLite, migrations, dépôts |
| `syntara-trust` | politiques, approbations, vault, audit |
| `syntara-runtime` | providers, agents, missions, orchestrateurs, outils |
| `syntara-automation` | workflows, nœuds, scheduler, triggers |
| `syntara-knowledge` | mémoire, connaissances, recherche |
| `syntara-world` | terminal, fichiers, navigateur, connecteurs, MCP |
| `syntara-api` | routes HTTP/SSE/WS |
| `syntara-cli` | commande `syntara` |
| `syntara-server` | assemblage du serveur |
| `syntara-desktop` | shell desktop natif |

La correspondance avec les 45 crates de la spécification est documentée dans
`docs/IMPLEMENTATION_MAP.md`.

## ADR-003 — Deux contrats d'intelligence

`ModelProvider` (API de modèle) et `AgentDriver` (CLI/processus) sont distincts :

- `ModelProvider` : endpoints, clés, streaming, tool calling, capacités,
  coûts, contexte.
- `AgentDriver` : détection du binaire, version, auth, spawn, PTY, signaux,
  logs, nettoyage.

Un driver CLI ne peut pas être injecté là où un provider d'API est attendu.
Cela évite les ambiguïtés de capacités et les fuites de secrets.

## ADR-004 — Sécurité serveur, pas prompt

Chaque action outillée passe par :

1. normalisation typée de l'action et de ses paramètres ;
2. évaluation `PolicyEngine` (allow / deny / require approval) ;
3. si nécessaire, création d'une approbation liée à l'empreinte SHA-256 de
   l'action ;
4. vérification de l'empreinte, de l'agent, de la cible et de l'expiration au
   moment exact de l'exécution ;
5. journal d'audit chaîné.

Le prompt du modèle n'est jamais une source d'autorisation. Le contenu externe
est marqué non fiable et ne peut pas créer de permission.

## ADR-005 — Vault sans exposition au modèle

Les secrets sont chiffrés au repos avec XChaCha20-Poly1305. La clé est dérivée
d'un mot de passe par Argon2id. Les modèles ne voient que des références
opaques (`vault://uuid`). La résolution se fait dans le processus d'exécution
autorisé. Toute utilisation est auditée. L'API de révélation est séparée,
exige une session locale et laisse une trace.

## ADR-006 — Missions persistantes et idempotence

Chaque mission est un graphe de tâches avec dépendances. Les transitions d'état
sont persistées transactionnellement. Une tâche reprise après redémarrage
vérifie son état réel avant de rejouer une opération externe. Les outils
déclarent `idempotent: true/false`; une tâche non idempotente interrompue passe
en `uncertain` et ne se rejoue pas automatiquement.

## ADR-007 — Interface

Le Studio est une SPA locale servie par Axum, sans étape de build Node. Le shell
desktop est un binaire Rust qui démarre le serveur, ouvre une fenêtre Chromium
en mode application (ou le navigateur par défaut) et supervise le cycle de vie.
Le noyau ne dépend pas de l'interface : toutes les fonctions sont accessibles
par API et CLI.

**Pourquoi pas egui pour tout :** l'éditeur de workflows, les tableaux et les
formulaires sont plus rapides à rendre accessibles et maintenables en HTML/CSS,
tandis que le service reste 100 % Rust. egui pourra fournir une vue « Mission
Control » native dans une version ultérieure sans dupliquer les services.

## ADR-008 — SSE + WebSocket

- SSE : événements durables et streaming de tokens, avec `Last-Event-ID` et
  heartbeat.
- WebSocket : terminal interactif (entrée binaire, redimensionnement) et
  sessions de navigateur.
- Un événement d'audit n'est jamais abandonné pour cause de backpressure.

## ADR-009 — Observabilité

`tracing` avec champs structurés `mission_id`, `task_id`, `agent_id`,
`provider`, `tool`. Les logs sont rotatifs et les secrets masqués par une
couche dédiée. Les métriques sont exposées via `/api/v1/usage` et pourront être
exportées en Prometheus.

## ADR-010 — Distribution

Cible initiale : Linux x86_64. Binaire `syntara`, archive portable, paquet
Debian, entrée `.desktop`, service utilisateur systemd optionnel. Installation
sans root dans `~/.local`. Les paquets RPM/AppImage et les cibles macOS/Windows
suivent après stabilisation.
