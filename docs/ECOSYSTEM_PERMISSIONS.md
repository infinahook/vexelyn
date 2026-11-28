# Permissions

Le manifeste peut demander des permissions connues (`files.read`,
`files.write`, `terminal.exec`, `network.access`, `network.search`,
`browser.access`, `provider.use`, `tool.use`, `memory.read`, `memory.write`,
`external.resource`, `mission.execute`).

Aucune approbation, aucun accord et aucune révocation ne sont implémentés.
Le PolicyEngine existant n'est pas encore appelé par le registre. Une
permission déclarée n'autorise aucune action.
