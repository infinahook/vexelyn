# CLI — écosystème, sécurité, connecteurs

```bash
# Applications & manifestes
vexelyn ecosystem list [--kind connector]
vexelyn ecosystem validate manifest.json
vexelyn ecosystem import manifest.json [--base-url URL] [--api-key KEY]
vexelyn ecosystem export <app-id> [--output file.json]

# Comptes
vexelyn ecosystem accounts <app-id>
vexelyn ecosystem account-default <app-id> <account-id>
vexelyn ecosystem account-disconnect <app-id> <account-id>
vexelyn ecosystem account-revoke <app-id> <account-id>

# Sécurité
vexelyn ecosystem analyze <app-id> --dir path/to/source   # fichiers + lockfiles
vexelyn ecosystem scans <app-id>
vexelyn ecosystem certification <app-id>
vexelyn ecosystem quarantine <app-id>
vexelyn ecosystem restore <app-id>

# WebSocket
vexelyn ecosystem ws-list
vexelyn ecosystem ws-connect ws://127.0.0.1:9001
vexelyn ecosystem ws-close <session-id>

# SSH
vexelyn ecosystem ssh-hosts
vexelyn ecosystem ssh-exec <host-id> "uptime"

# Runtime
vexelyn ecosystem runtime          # profils + quotas réellement appliqués

# SDK plugin
vexelyn plugin new <nom> <dir>
vexelyn plugin validate <dir>
vexelyn plugin pack <dir> [--output archive.tar.gz]
```

`analyze` lit récursivement les fichiers `.py/.js/.ts/.mjs/.sh` (≤256 Kio,
≤200 fichiers) et les lockfiles reconnus, puis affiche décision, score et
constats ; code de sortie non nul si la décision est `block`.
