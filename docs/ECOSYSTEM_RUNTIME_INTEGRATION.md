# Ecosystem Runtime Integration (Tranche B.1)

## Permissions appliquées au runtime

Un agent peut référencer `ecosystem_extension_id`. Si ce champ est présent,
`AgentRuntime::enforce_ecosystem_tool` vérifie avant **chaque** exécution
d'outil :

- extension enregistrée dans le workspace ;
- statut `active` ;
- permission déclarée dans le manifeste ;
- permission persistée `granted` non expirée.

Mapping :

- `fs.read`/`fs.list` → `files.read` ;
- `fs.write`/`fs.delete` → `files.write` ;
- `shell.exec` → `terminal.exec` ;
- `http.*`/`connector.request` → `network.access` ;
- `mcp.*`/`plugin.*` → `tool.use`.

Un refus intervient avant `ToolExecutor`, donc avant tout effet de bord.

La révocation est lue à chaque exécution : aucun cache d'autorisation.

## Limites

- les agents sans `ecosystem_extension_id` conservent uniquement les contrôles
  PolicyEngine historiques ;
- approbation persistante créée via le mécanisme existant ; aucun test
  d'intégration du parcours complet n'est encore présent ;
- pas de portées utilisateur/ressource ;
- pas d'intégration ModelRouter/capacités vérifiées ;
- pas de test runtime avec outil réel et extension (limite explicite).
