# Capacités

`ecosystem_capabilities` associe workspace, extension, capacité et
`verified` (toujours 0 dans cette tranche).

API :
- `GET /api/v1/ecosystem/capabilities`
- `GET /api/v1/ecosystem/capabilities/{capability}/providers`

Une capacité déclarée n'est **pas** vérifiée. Aucune résolution runtime
(ModelRouter, AgentRuntime, outils) ne consomme encore ce registre.
