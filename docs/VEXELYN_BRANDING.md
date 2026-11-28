# VEXELYN Branding

## Identity

- Product: **VEXELYN**
- Studio: **VEXELYN Studio**
- Core: **VEXELYN Core**
- Ecosystem: **VEXELYN Ecosystem**
- Main agent: **VEXELYN Agent**

Visible branding was replaced across Web Studio, Desktop, packaging metadata,
README, status and documentation.

## Technical compatibility preserved

The following are intentionally unchanged to avoid breaking data, APIs, env
configuration or packaging automation:

- crate names `syntara-*` and application binaries `syntara*`;
- SQLite schema/table identifiers;
- historical API path `/api/v1`;
- environment variables `SYNTARA_*` (data dir, port, log, approval mode,
  auth token, config, server binary);
- package/service filenames `syntara` and icon file `syntara.svg`;
- `syntara_domain` identifiers.

The service remains compatible with the installed data directory and existing
Vault.

## Assets

- `assets/branding/app-icon.svg`
- `assets/branding/wordmark.svg`
- `assets/branding/wordmark-dark.svg`
- `assets/branding/wordmark-light.svg`
- `web/assets/logo.svg`
- `web/assets/favicon.svg`
- legacy logo preserved: `web/assets/logo-syntara-legacy.svg`

## Mascot status

The supplied cat mascot image was **not present in the repository or the DSH
session**. No substitute character was invented. The integration points are
prepared in `assets/branding/`; the master image must be added as
`mascot-original.png` before deriving avatars/splash assets.

## Palette

Anthracite `#12151a`, graphite `#20242b`, steel `#8b95a3`, coral `#ff6b5e`,
gold `#e8b85c`, off-white `#f2f4f7`. Dark and light themes use these tokens.
