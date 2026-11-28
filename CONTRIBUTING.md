# Contributing

## Ground rules

1. The project is Apache-2.0. By contributing, you certify original work or
   compatible licensed work, and you accept the licence.
2. Never paste code from OpenMausBot, NOD, n8n or another project without a
   licence review and a NOTICE update. Functional study is allowed; copying is
   not.
3. Security is server-side. A UI change must never become the only barrier.
4. No simulated integration. If a provider/connector cannot be exercised, mark
   the capability false and document it.
5. Every feature lands with tests and, if user-facing, API + Studio wiring.

## Development

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo run -p vexelyn-server -- --no-open
```

Use a disposable data directory:

```bash
export VEXELYN_DATA_DIR=$PWD/.data
export VEXELYN_PORT=8787
cargo run -p vexelyn-server -- --no-open
```

The Studio is embedded at compile time from `web/`. Rebuild the server after
changing assets. No Node build step is required.

## Commit style

Conventional commits are welcome: `feat:`, `fix:`, `docs:`, `test:`,
`security:`, `refactor:`. Keep commits coherent and never rewrite another
contributor's work.

## Security reports

Do not open a public issue. Follow [`SECURITY.md`](SECURITY.md).
