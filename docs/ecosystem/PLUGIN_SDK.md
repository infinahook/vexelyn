# Plugin SDK & exemples

Le SDK réutilise le runtime isolé existant (`vexelyn-plugins`, processus séparé /
bubblewrap selon disponibilité, signatures Ed25519, checksums). Aucun second
runtime n'est créé.

## Générer un squelette

```bash
vexelyn plugin new hello-plugin ./hello-plugin
vexelyn plugin validate ./hello-plugin
vexelyn plugin pack ./hello-plugin --output dist/hello-plugin.tar.gz
```

Le squelette est un plugin MCP stdio fonctionnel (outil `hello.echo`), avec
`plugin.json`, `main.py` et README ; l'entrypoint est rendu exécutable.

## Créer une extension

1. Écrire un manifeste (`docs/ecosystem/examples/` : extension, plugin, connecteur
   REST). `manifest_version` = `1`, `id` en minuscules (`a-z0-9._-`), version
   semver, permissions parmi la liste connue.
2. Enregistrer via `POST /api/v1/ecosystem/apps/extension` (manifeste) ou, pour un
   plugin, l'installer via la page Plugins / Marketplace puis
   `POST /api/v1/ecosystem/apps/plugin` avec son `plugin_id`.
3. Vérifier : `POST /api/v1/ecosystem/apps/{id}/verify` ; le niveau est calculé
   uniquement sur les contrôles réellement passés (un plugin non signé ne peut
   pas dépasser `integration_tested`).
4. Découvrir les capacités : `GET /api/v1/ecosystem/apps/{id}/capabilities` ;
   elles sont injectées dans le prompt des agents autorisés à `connector.request`
   (connecteurs) ou exécutées via `plugin.invoke`.

## Connecteur REST

`POST /api/v1/ecosystem/apps/connector` accepte le JSON de
`examples/rest-connector.json` (sans secret) ; une `api_key` éventuelle est
écrite dans le Vault et référencée par `vault://…`, jamais stockée en clair.
L'exécution passe par l'outil existant `connector.request` (SSRF, timeouts,
 taille, politique, approbations).

## Builder depuis OpenAPI

`POST /api/v1/ecosystem/apps/from-openapi` avec `{ "document": {…}, "base_url":
"…" }` : extraction déterministe des `paths`/méthodes (GET/POST/PUT/PATCH/DELETE),
génération du manifeste, installation explicite. Aucune installation automatique.

## CLI

La CLI existante expose désormais le cycle de manifeste :

```bash
vexelyn ecosystem list [--kind connector|extension|plugin|mcp]
vexelyn ecosystem validate manifest.json   # validation seule, aucune installation
vexelyn ecosystem import manifest.json [--base-url URL] [--api-key KEY]
vexelyn ecosystem export <app-id> [--output manifest.json]
```

Validation locale d'un plugin (manifeste, entrypoint, permissions, checksum) :

```bash
vexelyn plugin validate path/to/plugin-dir
```

Packaging marketplace (tar.gz déterministe, SHA-256 calculé) :

```bash
vexelyn plugin pack path/to/plugin-dir --output dist/plugin.tar.gz
```

L'archive est refusée si le manifeste est invalide ou si elle contient des liens
symboliques. Les commandes de génération de squelette restent à faire.

## Profils et quotas

Le manifeste accepte `profile` (`restricted`, `standard`, `trusted`,
`development`) et `quotas` (`max_memory_mb`, `max_cpu_seconds`,
`init_timeout_seconds`, `max_runtime_seconds`). Voir
`docs/ecosystem/RUNTIME_QUOTAS.md` pour les valeurs appliquées et les limites.

## Sécurité

- secrets uniquement dans le Vault, références `vault://` ;
- plugins signés uniquement pour l'installation marketplace ;
- plugin tools exécutés hors du processus principal ;
- chaque appel passe par `ToolExecutor` → PolicyEngine → approbations → audit.
