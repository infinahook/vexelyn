# SYNTARA v0.39.1 — Validation E2E

## Exécuté

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          91 tests par défaut, OK
                                               + 4 ignorés = 95
cargo build --workspace --release                OK
```

Tests ciblés ajoutés :

- `openai_image_messages_use_multimodal_parts` ;
- `chat_rejects_image_with_invalid_signature` ;
- `chat_rejects_unsupported_attachment_types` ;
- suppression/renommage de conversation.

## Non exécuté

- navigateur réel : aucun test Playwright/E2E ;
- upload DOM d'image ;
- provider multimodal réel ;
- PDF ;
- édition/régénération/suppression de message ;
- annulation de génération.

Aucun test API n'est présenté comme test E2E Studio.
