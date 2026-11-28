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


## Enforcement runtime

Les agents liés à une extension active passent par
`enforce_ecosystem_tool` avant chaque outil mappé. Sans permission `granted`,
l'exécution est refusée avant le ToolExecutor.

Les agents sans extension conservent les contrôles PolicyEngine existants.
Les approbations humaines persistantes ne sont pas encore implémentées.


## Approbations persistantes

`RequireApproval` crée désormais une demande via `ApprovalService` avec
`action = ecosystem.permission`, params extension/permission, workspace.
La réponse est `202`-like JSON `approval_required` avec l'approbation.

`POST /api/v1/approvals/{id}/approve` :
- le mécanisme d'approbation existant décide ;
- `grant_permission_from_approval` vérifie workspace, extension active,
  permission déclarée, puis persiste `granted` ;
- audit `permission.approval_granted`.

Un refus ne crée aucun droit. Une approbation d'un autre workspace est refusée.

Limite : le parcours approbation n'est pas encore couvert par un test
d'intégration.


## Validation

`ecosystem_permission_requires_persistent_approval_then_grants` couvre :
approbation persistante, absence de droit avant décision, octroi exact,
révocation, reconstruction SQLite. Les preuves runtime outil et multi-workspace
restent absentes.
