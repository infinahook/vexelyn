# Ecosystem Security Verification

| Critère | Test | Résultat | Preuve |
|---|---|---|---|
| RequireApproval crée une demande durable | `ecosystem_permission_requires_persistent_approval_then_grants` | PASS | approbation `approval_required` persistée |
| Aucun droit avant décision | même test | PASS | liste permissions vide avant approbation |
| Approbation positive accorde le droit exact | même test | PASS | `ecosystem_permission.permission = files.write` |
| Révocation persiste après reconstruction | même test | PASS | statut `revoked` après `build_state` |
| Révocation runtime immédiate | non testé | NON EXÉCUTÉ | — |
| Outil réel autorisé / refusé avant effet de bord | non testé | NON EXÉCUTÉ | — |
| Extension désactivée pendant exécution | non testé | NON EXÉCUTÉ | — |
| Multi-workspace | non testé | NON EXÉCUTÉ | — |
| Erreur de stockage → refus | non testé | NON EXÉCUTÉ | — |

Le test d'approbation a révélé et fait corriger un défaut réel :
`ON CONFLICT` mettait à jour le statut mais pas le JSON `data`, donc une
révocation n'était pas relue après reconstruction.
