# Manifeste d'extension VEXELYN v1

```json
{
  "manifest_version": "1",
  "id": "com.example.research",
  "name": "Research",
  "description": "Agent de recherche",
  "version": "1.0.0",
  "type": "agent",
  "compatibility": {"vexelyn_min": "0.1.0"},
  "capabilities": ["agent.execution"],
  "permissions": ["network.search"],
  "dependencies": [{"id": "com.example.base", "version": "1.0.0", "required": true}],
  "entrypoint": {"kind": "native", "target": "research_agent"}
}
```

Types : agent, skill, tool, provider, connector, plugin, mcp_server,
mcp_client, workflow, integration, desktop_extension, system_extension.

Validation : id `[a-z0-9._-]{3,128}`, version 3 nombres, manifest_version 1,
permission allowlist, compatibilité minimale, auto-dépendance refusée.
Les permissions sont déclaratives ; elles ne sont jamais accordées par le
manifeste.
