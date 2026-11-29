# API — compléments sécurité & intégrations

Toutes les routes sont sous `/api/v1`, avec le jeton local et l'espace de travail
courant. Les secrets ne sont jamais renvoyés.

## Comptes
- `GET /ecosystem/apps/{id}/accounts`
- `POST /ecosystem/apps/{id}/accounts` (`label`, `api_key?`, `remote_account_id?`,
  `display_name?`, `scopes?`, `make_default?`)
- `POST /ecosystem/apps/{id}/accounts/{account}/default|disconnect|revoke`
- `POST /ecosystem/apps/{id}/accounts/{account}/oauth/start`
- `DELETE /ecosystem/apps/{id}/accounts/{account}`

## WebSocket
- `GET /ecosystem/websockets`
- `POST /ecosystem/websockets` (`url`, `headers?`, `auth_ref?`,
  `max_message_bytes?`, `heartbeat_secs?`, `approval_id?`)
- `GET /ecosystem/websockets/{id}`
- `POST /ecosystem/websockets/{id}/send` (`message`, `approval_id?`)
- `POST /ecosystem/websockets/{id}/receive` (`timeout_ms?`, `limit?`)
- `POST /ecosystem/websockets/{id}/close|reconnect`

## SSH
- `GET/POST /ecosystem/ssh/hosts`
- `GET/DELETE /ecosystem/ssh/hosts/{id}`
- `POST /ecosystem/ssh/hosts/{id}/exec` (`command`, `approval_id?`)
- `GET /ecosystem/ssh/hosts/{id}/executions`

## Sécurité
- `GET/POST /ecosystem/security/advisories`
- `POST /ecosystem/apps/{id}/analyze` (`files`, `lockfiles`,
  `auto_quarantine?`)
- `GET /ecosystem/apps/{id}/scans`
- `GET /ecosystem/apps/{id}/scans/{scan_id}`

## Runtime
- `GET /plugins` (chaque plugin expose `profile`, `quotas`, `enforced`)
- `POST /plugins/{id}/start|stop`, appels via `plugin.call` existants.

## Politique
`ws.connect`, `ws.send` et `ssh.exec` sont évalués par PolicyEngine
(ExternalCommunication) ; une approbation peut être exigée et doit être fournie
via `approval_id`.
