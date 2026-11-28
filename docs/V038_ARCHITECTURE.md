# SYNTARA v0.38 — Architecture de durcissement

## Couches existantes

```text
web/ Studio ──HTTP/SSE──> syntara-api (Axum)
                              │
                              ├─ syntara-runtime (agents, routeur, outils, missions)
                              ├─ syntara-automation (workflows, scheduler)
                              ├─ syntara-world (fichiers, PTY, browser, computer)
                              ├─ syntara-mcp (client/serveur MCP)
                              ├─ syntara-connectors (HTTP/OAuth)
                              ├─ syntara-plugins (installateur, sandbox, marketplace)
                              ├─ syntara-notify (canaux, file, retry)
                              ├─ syntara-trust (Vault, policy, approbations, audit)
                              └─ syntara-store (SQLite, migrations)
```

## Flux sensibles

- **Outil d'agent** : `AgentRuntime` → `ToolExecutor` → PolicyEngine →
  approbation éventuelle → outil → audit.
- **Action Computer via API** : token → route → `ComputerManager` → xdotool/
  import → audit `computer.action`.
- **Plugin** : install checksum/signature → bwrap (env vide, capacités
  supprimées, réseau isolé sauf permission) → MCP stdio.
- **SSH distant** : `ssh -o BatchMode=yes -o StrictHostKeyChecking=yes` →
  Xvfb/Openbox/Chromium distants → screenshot/xdotool via SSH.
- **Provider** : routeur (capacité/coût/circuit) → complete (retry borné 3
  tentatives) → usage/cost.
- **Notification** : événement → file SQLite → worker → webhook/Telegram/SMTP
  → retry/backoff → archive.
- **Backup** : worker périodique → `VACUUM INTO` → rétention → API.

## Frontières de confiance

- Les réponses LLM, messages d'agents, réponses de connecteurs, plugins, MCP et
  navigateur sont **non fiables**.
- Le Vault et les tokens ne sont jamais envoyés aux plugins (environnement
  vidé).
- Le Studio et l'API locale utilisent le token local ; l'accès réseau reste
  limité à `127.0.0.1` par défaut.
- Le PolicyEngine est autoritaire pour les outils d'agents ; les actions
  utilisateur directes authentifiées ne passent pas par une approbation.

## Dette architecturale restante

- UI desktop = shell Chromium, pas UI native.
- Marketplace sans index public/rollback.
- Pas de seccomp/VM pour les plugins.
- Reprise automatique des missions interrompues non implémentée.
- Tests E2E navigateur absents.
