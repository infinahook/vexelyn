# SYNTARA v0.39 — Validation E2E

## Tests exécutés

```text
cargo fmt --all --check                         OK
cargo clippy --workspace --all-targets --all-features -- -D warnings   OK
cargo test --workspace                          89 tests par défaut, OK
                                               + 4 ignorés = 93
```

## Scénarios API couverts

- création/suppression de conversation (0.38.2) ;
- rejet d'une pièce jointe de type image avec HTTP 400 ;
- métriques authentifiées ;
- messages d'équipe/ACL.

## Non couvert

- test navigateur réel du sélecteur de modèle ;
- upload de fichier via le DOM ;
- génération réelle avec provider (clé DeepSeek actuelle refusée 401) ;
- régénération/arrêt de génération ;
- rendu Markdown complexe.

Aucun test E2E navigateur n'est revendiqué. Une infrastructure Playwright
pourra être ajoutée dans une tranche ultérieure.
