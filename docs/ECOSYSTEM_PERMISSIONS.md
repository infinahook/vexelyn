# Permissions

Le manifeste peut demander des permissions connues (`files.read`,
`files.write`, `terminal.exec`, `network.access`, `network.search`,
`browser.access`, `provider.use`, `tool.use`, `memory.read`, `memory.write`,
`external.resource`, `mission.execute`).

Aucune approbation, aucun accord et aucune révocation ne sont implémentés.
Le PolicyEngine existant n'est pas encore appelé par le registre. Une
permission déclarée n'autorise aucune action.


## Tranche B

Les permissions demandées peuvent être soumises au PolicyEngine. Une décision
`Allow` persistée accorde la permission ; `Deny` la refuse ; `RequireApproval`
renvoie HTTP 409 sans accord. La révocation est persistée et auditée.

Limite : AgentRuntime et les tools ne vérifient pas encore cette autorisation
au moment de l'exécution.
