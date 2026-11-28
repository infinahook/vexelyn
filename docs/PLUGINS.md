# Plugins

A plugin is a local directory with a manifest and an MCP stdio server.

## Manifest

```json
{
  "name": "hello",
  "version": "0.1.0",
  "description": "Example plugin",
  "entrypoint": "server.py",
  "args": [],
  "permissions": [],
  "protocol": "mcp-stdio"
}
```

- `entrypoint` must be relative, without `..`.
- `protocol` must be `mcp-stdio`.
- permissions: `network`, `filesystem:read`, `filesystem:write`, `secrets`,
  `computer`.
- Files are copied into `~/.local/share/syntara/plugins/<id>`.
- Symlinks are refused.
- A SHA-256 digest covers `plugin.json` + entrypoint.

## Install and lifecycle

```bash
syntara plugin keygen --out publisher.json
syntara plugin trust <public-key>
syntara plugin sign /path/to/plugin --key publisher.json
```

Then install the directory from the Studio **Plugins** page or:

```bash
curl -X POST http://127.0.0.1:8787/api/v1/plugins \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"path":"/path/to/plugin"}'
```

Enable and start are separate explicit actions. Nothing runs at startup.

## Sandbox

Every plugin runs under bubblewrap:

- network unshared unless `network` is declared;
- plugin directory read-only unless `filesystem:write` is declared;
- no home directory;
- `/usr`, `/etc`, `/lib`, `/lib64`, `/bin` read-only;
- `/tmp` tmpfs;
- `--unshare-all --die-with-parent --new-session`.

If `bwrap` is unavailable, plugins refuse to start.

## Local marketplace

Signed packages placed in `~/.local/share/syntara/marketplace/<id>/` appear in
the Marketplace page. A remote catalogue can be loaded by URL; its response must include an
`X-Syntara-Signature` Ed25519 header over the raw body. It may include a
`revocations` object; those entries are applied after signature verification.
Archives are
SHA-256 checked, bounded and extracted with traversal guards. Installing copies them through the normal plugin checksum
and trust path. Unsigned packages are rejected; the catalogue is local and does
not download remote code.

## Signatures

A `plugin.sig` file contains a base64 Ed25519 signature over the digest. A
signed plugin is refused unless its public key is trusted. An unsigned plugin
is accepted but visibly marked **non signé**.

```bash
syntara plugin keys
syntara plugin untrust <public-key>
syntara plugin revoke <public-key>
syntara plugin unrevoke <public-key>
syntara plugin revoked
syntara plugin revoke-checksum <checksum>
syntara plugin unrevoke-checksum <checksum>
syntara plugin revoked-checksums
```

Signature verification does not replace the sandbox; it proves which publisher
key approved the artifact.
