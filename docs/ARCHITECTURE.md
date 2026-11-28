# Architecture VEXELYN

## Vue d'ensemble

```
┌──────────────────────────────────────────────────────────────────┐
│ Studio (SPA locale)          CLI `vexelyn`        API externe    │
│  HTTP / SSE / WS                  │                   │           │
└──────────────┬────────────────────┴───────────────────┴───────────┘
               │
┌──────────────▼───────────────────────────────────────────────────┐
│                        vexelyn-server                            │
│  auth · routes · SSE · WS · static Studio · lifecycle            │
└──────────────┬───────────────────────────────────────────────────┘
               │
┌──────────────▼─────────────┐   ┌─────────────────────────────────┐
│      vexelyn-runtime       │   │      vexelyn-automation         │
│ agents · missions · tools  │   │ workflows · scheduler · triggers│
│ providers · router         │   │                                 │
└──────┬──────────┬──────────┘   └──────────────┬──────────────────┘
       │          │                             │
┌──────▼──────┐ ┌─▼──────────────┐  ┌───────────▼────────────────┐
│vexelyn-trust│ │vexelyn-knowledge│  │      vexelyn-world         │
│policy       │ │memory · search  │  │ terminal · files · browser │
│approvals    │ │ingestion        │  │ connectors · MCP           │
│vault · audit│ └────────┬────────┘  └───────────┬────────────────┘
└──────┬──────┘          │                       │
       └─────────────────┴───────────┬───────────┘
                                     │
                          ┌──────────▼──────────┐
                          │    vexelyn-store    │
                          │ SQLite · migrations │
                          └──────────┬──────────┘
                                     │
                          ┌──────────▼──────────┐
                          │   vexelyn-domain    │
                          │ types · contrats    │
                          └─────────────────────┘
```

## Flux d'une mission

1. L'utilisateur crée une mission (`POST /api/v1/missions`).
2. L'orchestrateur choisit un mode (`fast`, `balanced`, `deep`, `research`,
   `precision`, `economical`, `custom`).
3. Le planificateur produit un graphe de tâches. Le graphe est validé
   (cycles, dépendances, outils, permissions, budgets).
4. Le scheduler d'exécution persiste chaque tâche et lance les tâches prêtes
   selon la concurrence et les priorités.
5. Chaque tâche appelle le runtime d'agent : prompt système, outils autorisés,
   mémoire pertinente, contenu externe marqué non fiable.
6. Chaque appel d'outil passe par `PolicyEngine` puis, si nécessaire, crée une
   approbation. La tâche passe en `waiting_approval`.
7. L'approbation approuvée vérifie l'empreinte et exécute l'action une seule
   fois. L'audit enregistre la décision et le résultat.
8. Les résultats sont fusionnés par l'orchestrateur, vérifiés, puis la mission
   passe à `completed` ou `failed` avec un rapport.

## Modèle de données (domaines)

- `workspaces`, `users`, `settings`
- `agents`, `agent_versions`, `agent_teams`, `team_members`
- `conversations`, `messages`, `runs`
- `missions`, `tasks`, `task_dependencies`, `task_attempts`
- `providers`, `models`, `provider_health`
- `workflows`, `workflow_versions`, `workflow_runs`, `workflow_run_steps`
- `tools`, `tool_calls`, `approvals`, `policies`, `audit_events`
- `vault_items`, `vault_access_log`
- `memories`, `memory_links`, `knowledge_documents`, `knowledge_chunks`
- `connectors`, `connector_accounts`, `mcp_servers`, `mcp_tools`
- `schedules`, `triggers`, `notifications`, `plugins`
- `resource_snapshots`, `usage_records`

Toutes les dates sont UTC (RFC 3339). Les identifiants sont des UUIDv7.
Les données JSON sont validées par des types Rust avant stockage.

## Sécurité

- Aucune action outillée ne s'exécute sans décision de politique.
- Les permissions sont explicites par agent, outil, connecteur et ressource.
- Le mode `host` de l'ordinateur est désactivé par défaut.
- Les chemins de fichiers sont confinés à des racines configurées.
- Les URLs HTTP sont résolues et filtrées contre SSRF (loopback, link-local,
  metadata cloud, réseaux privés) ; les redirections sont revalidées.
- Les secrets sont chiffrés et jamais inclus dans les prompts, logs ou
  événements.
- Le Studio n'est pas responsable de la sécurité.
- Toute approbation est liée à une empreinte et à une durée de vie.

## Extensibilité

- Traits stables : `ModelProvider`, `AgentDriver`, `Tool`, `ConnectorDriver`,
  `BrowserDriver`, `ComputerDriver`, `WorkflowNode`, `MemoryStore`,
  `PolicyEngine`, `ApprovalProvider`, `SchedulerBackend`.
- Les plugins sont des manifestes + processus séparés (P2).
- MCP est un adaptateur externe, jamais un accès direct aux services internes.
