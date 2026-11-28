# API

Base URL: `http://127.0.0.1:8787/api/v1`  
Auth: `Authorization: Bearer <token>` or HttpOnly `vexelyn_session` cookie.  
Token file: `~/.local/share/vexelyn/api-token` (0600).

All errors use:

```json
{ "error": { "code": "policy_denied", "message": "...", "request_id": "..." } }
```

## Health and meta

| Method | Path | Description |
|---|---|---|
| GET | `/healthz` | public health check (no auth) |
| GET | `/meta` | version, workspace, capabilities, Vault state |
| GET | `/dashboard` | counts, missions, approvals, events, resources |
| GET | `/events?since=&limit=` | durable events |
| GET | `/events/stream` | SSE, replayed by sequence |
| GET | `/openapi.json` | OpenAPI subset |

## Agents

| Method | Path | Description |
|---|---|---|
| GET | `/agents?include_archived=` | list |
| POST | `/agents` | create |
| GET/PUT/DELETE | `/agents/{id}` | inspect/update/archive |
| POST | `/agents/{id}/activate` | activate |
| POST | `/agents/{id}/run` | run a turn `{prompt, conversation_id?}` |
| GET | `/agents/{id}/versions` | version snapshots |
| GET | `/tools` | registered native tools |
| GET | `/executions?limit=` | workspace-scoped agent executions with parsed tool activity |
| GET | `/executions/{id}` | full persisted execution |
| POST | `/executions/{id}/cancel` | request cancellation |
| GET | `/conversations` | list |
| POST | `/conversations` | create `{agent_id,title?}` |
| GET | `/conversations/{id}` | conversation + messages |

## Providers and Vault

| Method | Path | Description |
|---|---|---|
| GET/POST | `/providers` | list/create |
| GET/DELETE | `/providers/{id}` | inspect/delete |
| POST | `/providers/{id}/test` | live connection + model discovery |
| GET | `/providers/{id}/models` | live model list |
| GET | `/providers/catalog` | supported kinds and default URLs |
| GET | `/vault/status` | lock state, initialized |
| POST | `/vault/init`, `/vault/unlock`, `/vault/lock` | lifecycle |
| GET/POST | `/vault/items` | metadata / store secret |
| DELETE | `/vault/items/{id}` | delete |
| POST | `/vault/items/{id}/reveal` | audited reveal, `{purpose}` |

## Missions

| Method | Path | Description |
|---|---|---|
| GET/POST | `/missions` | list/create `{title,objective,mode,agent_ids,team_id?,plan}` |
| GET | `/missions/{id}` | mission + tasks + executions |
| POST | `/missions/{id}/plan` | generate/validate the DAG |
| POST | `/missions/{id}/start` | start/resume ready work |
| POST | `/missions/{id}/resume` | `{execution_id}` |
| POST | `/missions/{id}/cancel` | cancel |

## Workflows

| Method | Path | Description |
|---|---|---|
| GET/POST | `/workflows` | list/create |
| GET/PUT/DELETE | `/workflows/{id}` | inspect/update/delete |
| GET | `/workflows/catalog` | node catalogue |
| POST | `/workflows/generate` | `{prompt}`, always a Draft |
| POST | `/workflows/{id}/validate` | validation |
| POST | `/workflows/{id}/run` | `{input}` |
| GET | `/workflows/{id}/runs` | run history |
| GET | `/workflows/runs/{run_id}` | run + steps |
| POST | `/workflows/runs/{run_id}/resume` | after approval |
| POST | `/workflows/runs/{run_id}/cancel` | cancel |

## Browser

| Method | Path | Description |
|---|---|---|
| GET/POST | `/browser/sessions` | list / launch Chromium `{url?}` |
| GET/DELETE | `/browser/sessions/{id}` | inspect / close |
| GET | `/browser/sessions/{id}/observation` | URL, title, text, DOM, tabs |
| POST | `/browser/sessions/{id}/navigate` | `{url}` |
| POST | `/browser/sessions/{id}/click` | `{selector}` |
| POST | `/browser/sessions/{id}/type` | `{selector,text}` |
| POST | `/browser/sessions/{id}/evaluate` | `{expression}` |
| GET | `/browser/sessions/{id}/screenshot` | PNG (cookie authenticated) |

## Computer

| Method | Path | Description |
|---|---|---|
| GET/POST | `/computer/sessions` | list / launch isolated Xvfb desktop `{url?}` |
| GET | `/computer/modes` | supported modes (local only) |
| GET/DELETE | `/computer/sessions/{id}` | inspect / close |
| GET | `/computer/sessions/{id}/screenshot` | PNG desktop capture |
| POST | `/computer/sessions/{id}/action` | `{type:"click"|"double_click"|"move"|"type"|"key"|"scroll"|"wait", ...}` |

## Marketplace

| Method | Path | Description |
|---|---|---|
| GET | `/marketplace` | local + loaded remote catalogue |
| POST | `/marketplace/catalog` | load remote catalogue `{url}`; requires `X-Vexelyn-Signature`; may carry `revocations` |
| POST | `/marketplace/{id}/install` | install a signed local or remote package |

## Notification channels

| Method | Path | Description |
|---|---|---|
| GET/POST | `/notification-channels` | list/create with `retry_max_attempts`/`retry_base_seconds` |
| DELETE | `/notification-channels/{id}` | remove |
| POST | `/notification-channels/{id}/test` | send a test event |
| GET | `/notification-deliveries` | delivery queue and errors |
| POST | `/notification-deliveries/retry-failed` | reset all failed deliveries |
| POST | `/notification-deliveries/archive-failed` | archive all failed deliveries |
| POST | `/notification-deliveries/{id}/archive` | archive one delivery |
| POST | `/notification-deliveries/{id}/retry` | reset one delivery to pending |

## Plugins

| Method | Path | Description |
|---|---|---|
| GET/POST | `/plugins` | list / install `{path}` (local directory with plugin.json) |
| GET/DELETE | `/plugins/{id}` | inspect / uninstall |
| POST | `/plugins/{id}/enable`, `/disable`, `/start`, `/stop` | lifecycle |
| GET | `/plugins/{id}/tools` | discovered MCP tools |
| POST | `/plugins/{id}/call` | `{tool,arguments}` |
| GET/POST | `/plugins/trusted-keys` | list / add `{public_key}` |
| DELETE | `/plugins/trusted-keys/{key}` | remove a trusted key |
| GET/POST | `/plugins/revoked-keys` | list / revoke `{public_key}` |
| DELETE | `/plugins/revoked-keys/{key}` | remove a key revocation |
| GET/POST | `/plugins/revoked-checksums` | list / revoke `{checksum}` |
| DELETE | `/plugins/revoked-checksums/{checksum}` | remove an artifact revocation |

Plugins are copied into the data directory and checksummed; install, enable and
start are separate explicit actions.

## Backups

| Method | Path | Description |
|---|---|---|
| GET | `/backups` | list automatic backups |
| POST | `/backups` | create a backup immediately |

## Computer modes

`POST /computer/sessions` accepts `{url, mode}` where mode is `local`,
`container`, `host` or `remote`. Container runs Chromium under bubblewrap; host
uses the current `DISPLAY` and is disabled unless `security.host_computer_enabled`
is true. Remote uses SSH and requires `computer.remote_host`/`remote_user`.

## Connectors

| Method | Path | Description |
|---|---|---|
| GET/POST | `/connectors` | list/create `{name,kind,base_url,auth_ref,headers}` |
| GET | `/connectors/kinds` | supported connector kinds |
| GET/DELETE | `/connectors/{id}` | inspect/delete |
| POST | `/connectors/{id}/test` | authenticated reachability test |
| POST | `/connectors/{id}/request` | `{method,path,query,headers,body}` relative to base URL |
| POST | `/connectors/{id}/oauth/start` | authorization URL + one-time state |
| GET | `/oauth/callback` | public OAuth callback (state + PKCE validated) |

Auth values are `vault://<item-id>` references. Requests reject path escapes,
private targets unless explicitly allowed, redirects and oversized bodies.

## MCP

| Method | Path | Description |
|---|---|---|
| GET/POST | `/mcp/servers` | list/create `{name,transport,command,args,env,endpoint}` |
| GET/DELETE | `/mcp/servers/{id}` | inspect/delete |
| POST | `/mcp/servers/{id}/connect` | spawn, initialize, discover tools |
| POST | `/mcp/servers/{id}/disconnect` | stop the MCP process |
| GET | `/mcp/servers/{id}/tools` | discovered tools |
| POST | `/mcp/servers/{id}/call` | `{tool,arguments}` |

Environment values may be `vault://<item-id>` references; the API returns only
the environment keys, never the values.

### MCP server mode

```bash
vexelyn mcp serve
```

A read-only MCP stdio server. It exposes `vexelyn_meta`, `vexelyn_agents`,
`vexelyn_missions`, `vexelyn_workflows`, `vexelyn_approvals`,
`vexelyn_memory_search` and `vexelyn_usage` through the local API.

## Trust

| Method | Path | Description |
|---|---|---|
| GET | `/approvals?status=` | list |
| GET | `/approvals/{id}` | inspect |
| POST | `/approvals/{id}/approve` | `{note?}`, resume the exact waiting work |
| POST | `/approvals/{id}/reject` | `{note?}`, cancel waiting work |
| GET | `/audit?limit=` | audit events |
| GET | `/audit/verify` | hash-chain verification |
| GET/POST | `/policies` | list/create policy |
| DELETE | `/policies/{id}` | delete custom policy |

## Memory and knowledge

| Method | Path | Description |
|---|---|---|
| GET/POST | `/memory` | list/create |
| GET | `/memory/search?q=` | FTS5 |
| GET/DELETE | `/memory/{id}` | inspect/delete |
| GET/POST | `/knowledge/documents` | list/ingest `{title,mime,content}` |
| GET/DELETE | `/knowledge/documents/{id}` | inspect/delete |
| GET | `/knowledge/search?q=` | FTS5 |

## Schedules, usage, settings, files

| Method | Path | Description |
|---|---|---|
| GET/POST | `/schedules` | list/create |
| GET/DELETE | `/schedules/{id}` | inspect/delete |
| POST | `/schedules/{id}/pause`, `/resume`, `/run` | lifecycle |
| GET | `/usage` | tokens/cost by model |
| GET | `/resources` | latest snapshot |
| GET | `/notifications` | list |
| POST | `/notifications/{id}/read` | mark read |
| GET/PUT | `/settings` | config + stored preferences |
| GET | `/files?path=` | list directory |
| GET | `/files/read?path=` | text preview |
| PUT | `/files/write` | `{path,content,append}` |
| POST | `/files/mkdir` | `{path}` |
| DELETE | `/files?path=` | delete |
| GET | `/files/roots` | allowed roots |
| GET | `/terminal/ws?cols=&rows=` | WebSocket PTY; binary frames carry raw PTY output, JSON frames carry `input`/`resize` |

## Idempotency

The schema contains `idempotency_keys`; agent tool calls carry an
`idempotency_key`. External non-idempotent actions are marked
`idempotent=false` and are never blindly replayed after a restart.
