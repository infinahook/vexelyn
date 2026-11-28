# SYNTARA v0.38 — Validation

## Commandes

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

## Résultats locaux

- `cargo fmt --check` : OK.
- `cargo clippy ... -D warnings` : OK.
- `cargo test --workspace` : **84 tests par défaut**, 4 tests live ignorés
  (browser, computer local, container, remote fake-SSH).
- Total: **88 tests**.
- Build release: à exécuter après le bump 0.38.0.

## Scénarios couverts

| Scénario | Preuve | Limite |
|---|---|---|
| Mission autonome | test helper parallèle + E2E mock provider antérieur | provider mock |
| Workflow | test API workflow | reprise crash non testée E2E |
| Approbation | tests domaine/trust | parcours UI non automatisé |
| Computer local/container | tests live ignorés | Xvfb/bwrap requis |
| Computer remote | fake-SSH live | pas de vrai hôte |
| Extension | signature, bwrap, révocation, marketplace | pas de seccomp |
| Récupération | test store `recover_interrupted_work` | reprise automatique absente |
| API | tests API auth/agents/messages/metrics | pas de tests UI |

## Tests live non exécutés en CI

- `browser::tests::live_browser` (Chromium)
- `computer::tests::live_desktop_session` (Xvfb)
- `computer::tests::live_container_session` (bwrap)
- `computer::tests::live_remote_session_with_fake_ssh` (fake ssh)

Ces tests sont marqués `#[ignore]` pour la portabilité CI ; ils ont été
exécutés manuellement lors des tranches précédentes.

## Non validé

- Un vrai fournisseur LLM (aucune clé fournie).
- Un vrai hôte SSH.
- Un vrai bot Telegram ou serveur SMTP.
- Une installation RPM dans un chroot.
- Le lancement graphique de l'AppImage.
- Les tests E2E navigateur du Studio.
