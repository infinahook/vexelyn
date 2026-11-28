# Ecosystem Security Verification

| Critère | Test | Résultat | Preuve |
|---|---|---|---|
| RequireApproval crée une demande durable | `ecosystem_permission_requires_persistent_approval_then_grants` | PASS | approbation `approval_required` persistée |
| Aucun droit avant décision | même test | PASS | liste permissions vide avant approbation |
| Approbation positive accorde le droit exact | même test | PASS | `ecosystem_permission.permission = files.write` |
| Révocation persiste après reconstruction | même test | PASS | statut `revoked` après `build_state` |
| Révocation runtime immédiate | `ecosystem_runtime_executes_authorized_tool_and_blocks_unauthorized` | PASS | même agent, fichier supprimé, seconde exécution refusée |
| Approbation refusée sans droit | `ecosystem_permission_requires_persistent_approval_then_grants` | PASS | rejet, aucune permission granted |
| Demande déjà traitée non réutilisable | même test | PASS | second approve rejeté |
| Outil réel autorisé / refusé avant effet de bord | même test | PASS | `fs.write` réel, fichier autorisé écrit, fichier refusé absent |
| Extension désactivée pendant exécution | `ecosystem_runtime_executes_authorized_tool_and_blocks_unauthorized` | PASS | même agent, extension désactivée, fichier absent |
| Audit de refus runtime | même test | PASS | événement `permission.check_failed` avec agent, execution_id, outil, permission, raison |
| Multi-workspace API isolation | `ecosystem_multi_workspace_isolation_prevents_cross_workspace_access` | PASS | A/B states same SQLite ; B ne voit ni extension ni permissions A, rattachement refusé, révocation A sans effet sur B |
| Erreur de stockage → refus | `ecosystem_runtime_fails_closed_when_permission_storage_is_unavailable` | PASS | ligne permission corrompue, runtime refusé, fichier absent |
| Multi-workspace runtime | `ecosystem_runtime_prevents_cross_workspace_extension_and_permission_use` | PASS | A écrit, B refusé, fichier B absent |

Le test d'approbation a révélé et fait corriger un défaut réel :
`ON CONFLICT` mettait à jour le statut mais pas le JSON `data`, donc une
révocation n'était pas relue après reconstruction.


## Runtime tool test

`ecosystem_runtime_executes_authorized_tool_and_blocks_unauthorized` traverse
`AgentRuntime → enforce_ecosystem_tool → ToolExecutor → fs.write` avec un
provider HTTP local qui émet un `tool_call`.

- agent autorisé : fichier `allowed.txt` réellement écrit ;
- permission révoquée : même agent, fichier supprimé, seconde exécution
  refusée, fichier absent ;
- agent sans permission : exécution refusée, `denied.txt` absent.

Aucun test ne prouve encore l'extension désactivée, les deux workspaces ou
l'erreur SQLite.


## Extension désactivée

Le test runtime réactive une permission puis désactive l'extension via l'API.
La même exécution est refusée et le fichier cible reste absent : le statut
`granted` ne contourne pas la désactivation.


## Audit de refus

Le test runtime vérifie un événement réel `permission.check_failed` dans
`/api/v1/audit`, avec `decision=denied`, agent, execution_id, outil et raison.


## Multi-workspace

`ecosystem_multi_workspace_isolation_prevents_cross_workspace_access` utilise
deux workspaces dans la même base et deux `AppState` construits par
`build_state_with_workspace`. Il vérifie : consultation A depuis B → 404,
rattachement de l'agent B à l'extension A → 400, permissions A invisibles,
révocation A sans effet sur la permission B.

L'exécution runtime croisée et le fail-closed SQLite restent **NON EXÉCUTÉS**.


## Runtime boundary closure

- **Fail-closed SQLite** : test
  `ecosystem_runtime_fails_closed_when_permission_storage_is_unavailable`.
  La ligne `ecosystem_permissions.data` est corrompue en SQLite. Le repository
  de production échoue à la désérialiser ; `AgentRuntime` refuse avant
  `ToolExecutor`, le fichier cible reste absent.
- **Isolation runtime A/B** : test
  `ecosystem_runtime_prevents_cross_workspace_extension_and_permission_use`.
  A et B partagent une base mais ont deux AppState. A écrit son fichier ; B,
  sans permission, est refusé et son fichier reste absent.

## Clôture B.1

Les deux garanties critiques de cette tranche sont démontrées. Les limitations
non bloquantes restent : scénario continu unique approval→execution, expiration
et concurrence des approbations, approbation croisée A/B.
