# SYNTARA — Ecosystem Architecture (Tranche A)

## Composants livrés

- contrats typés `ExtensionManifest`, `ExtensionRecord`, `ExtensionStatus` ;
- validation versionnée du manifeste ;
- registre SQLite `ecosystem_extensions` ;
- capacités déclarées `ecosystem_capabilities` ;
- API de registre, validation, activation/désactivation, désinstallation,
  recherche de fournisseurs de capacité ;
- refus des dépendances absentes/incompatibles et détection de cycles.

## Non livré

Permissions accordées, PolicyEngine par capacité, adaptateurs runtime,
Studio, CLI, packaging/signature, résolution d'exécution réelle.
