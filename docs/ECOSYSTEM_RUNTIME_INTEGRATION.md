# Ecosystem Runtime Integration (Tranche B — état réel)

## Livré

### Permissions

- table `ecosystem_permissions` (migration 0010) ;
- permission déclarée obligatoire dans le manifeste ;
- décision via `PolicyEngineService::evaluate_detailed` ;
- `Allow` → permission `granted` persistée ;
- `Deny` → permission `denied`, HTTP 403 ;
- `RequireApproval` → HTTP 409, aucune permission accordée ;
- révocation persistée + audit ;
- API :
  - `GET /ecosystem/extensions/{id}/permissions`
  - `POST /ecosystem/extensions/{id}/permissions/request`
  - `POST /ecosystem/permissions/{id}/revoke`.

### Audit

Événements `permission.granted` et `permission.revoked` via `AuditService`.

## Non livré

- CapabilityResolver réel : aucune API de résolution/selection.
- Vérification de capacité : `verified` reste toujours 0.
- Intégration AgentRuntime/tools : aucune vérification Ecosystem avant outil.
- Intégration ModelRouter : aucune capacité vérifiée consommée.
- Approbations humaines persistantes pour permissions : `RequireApproval` est
  seulement renvoyé en conflit.
- Portées utilisateur/globales/ressource.
- Studio/CLI.
- Tests d'exécution AgentRuntime/ModelRouter et multi-workspace.

## Conséquence

Une permission peut être accordée et auditée, mais **aucune exécution d’outil
ou de modèle ne la vérifie encore**. Le système ne doit pas être décrit comme
appliquant effectivement ces permissions au runtime.
