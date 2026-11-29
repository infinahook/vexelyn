# Security Analysis Engine

## Niveaux réellement exécutés

| Niveau | Contenu | Exécuté ici |
|---|---|---|
| Manifest checks | présence/shape du manifeste, permissions sensibles | oui |
| Static analysis | motifs dangereux (Python/JS/shell), **pas d'AST ni de flot de données** | oui |
| Dependency checks | parsing Cargo.lock / package-lock.json / yarn.lock / pnpm-lock.yaml + avis **locaux importés** | oui (hors ligne) |
| Runtime checks | exécution réelle sous sandbox | non (déclaré non exécuté) |
| CVE en ligne | OSV/RustSec/GitHub Advisory en direct | non (import local uniquement) |
| Security certification | niveau calculé à partir des contrôles réellement passés | oui |

Une absence de résultat **ne garantit pas** l'absence de vulnérabilité.

## API

- `POST /api/v1/ecosystem/security/advisories` — importer un avis
  (`source`, `ecosystem` ∈ npm/crates.io/pypi/*, `package`, `range`, `severity`,
  `summary`, `fixed`). Les plages supportées : exact, `*`, `>=x,<y`.
- `GET /api/v1/ecosystem/security/advisories`
- `POST /api/v1/ecosystem/apps/{id}/analyze` — corps :
  `{ "files": { "main.py": "…" }, "lockfiles": { "package-lock.json": "…" },
     "auto_quarantine": true }` (<= 200 fichiers, 256 KiB/fichier, 2 MiB total,
  chemins relatifs uniquement).
- `GET /api/v1/ecosystem/apps/{id}/scans` et `/scans/{scan_id}`.

## Score et décision

- Score 0–100 : −80 critique, −30 élevé, −10 moyen, −3 faible, −50 manifeste invalide.
- Décision : `block` si critique ou manifeste invalide ; `review` si élevé ou score < 60 ;
  sinon `allow`.
- `block` + `auto_quarantine` ⇒ extension mise en quarantaine (exécution bloquée,
  capacités retirées), preuves conservées.
- Niveau de certification : `quarantined`, `manifest_validated`,
  `static_analysis_passed`, `dependencies_checked`, `security_reviewed`,
  `certified` (jamais attribué par ce scanner seul).

## Limites

- Pas de résolution de dépendances transitive (versions lues telles quelles).
- Pas de comparaison semver complète (numérique pointé, pré-release ignorée).
- Avis non téléchargés automatiquement ; une base vide ne signifie rien.
- Pas d'analyse de binaires, d'obfuscation avancée ni de comportement runtime.
