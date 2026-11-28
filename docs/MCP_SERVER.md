# MCP server mode

VEXELYN can expose a read-only set of tools to any MCP client over stdio.

```bash
syntara mcp serve
```

It reads `~/.local/share/syntara/api-token` and calls the local API at
`http://127.0.0.1:8787/api/v1`. The VEXELYN server must be running.

## Client configuration

Claude Desktop / Cursor-style configuration:

```json
{
  "mcpServers": {
    "syntara": {
      "command": "syntara",
      "args": ["mcp", "serve"]
    }
  }
}
```

No credential is written in the client config; the CLI uses the local API token
file.

## Exposed tools

| Tool | Purpose |
|---|---|
| `syntara_meta` | version, capabilities, Vault state |
| `syntara_agents` | list agents |
| `syntara_missions` | list missions |
| `syntara_workflows` | list workflows |
| `syntara_approvals` | list approvals by status |
| `syntara_memory_search` | search local memory |
| `syntara_usage` | token/cost summary |

All tools are read-only. Mutating actions stay in the Studio/API where the
PolicyEngine, approvals and audit are authoritative. The server does not expose
secrets or raw Vault values.

## Protocol

- JSON-RPC 2.0 over newline-delimited stdin/stdout.
- `initialize` advertises MCP `2024-11-05` and tools capability.
- Supports `ping`, `tools/list`, `tools/call`, `shutdown`.
- Notifications are accepted and ignored.
- Tool errors are returned as `isError: true` content.

## Limitations

- No MCP resources or prompts yet.
- No mutating MCP tools; agents and workflows must be started from the Studio,
  CLI or API where approvals can be presented.
