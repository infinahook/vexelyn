# VEXELYN — Ecosystem Foundation Audit

## Existant réutilisé

- providers/modèles : tables `providers`, ModelRouter, profils ;
- agents : table `agents`, AgentRuntime ;
- outils : `ToolExecutor`/PolicyEngine ;
- plugins : manifeste/signature/bwrap ;
- MCP : client/serveur existants ;
- connecteurs : registry/OAuth ;
- Vault, audits, approbations.

## Décision

Ne pas fusionner les tables métier dans une table générique. Le registre
`ecosystem_extensions` référence les composants par identifiant, stocke le
manifeste versionné et les capacités déclarées. Les exécutions restent dans
les moteurs existants. Aucun second routeur/permission engine n'est créé.

## Diagramme

```mermaid
graph TD
  E[ecosystem_extensions] --> C[ecosystem_capabilities]
  E --> P[providers]
  E --> A[agents]
  E --> M[MCP/plugins/connecteurs]
  API[Ecosystem API] --> E
  API --> C
```

## Limites

Les adaptateurs runtime, permissions accordées, Studio et CLI ne sont pas
implémentés dans cette tranche.
