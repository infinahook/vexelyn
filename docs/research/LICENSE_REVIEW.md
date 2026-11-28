# Revue de licences — références et composants VEXELYN

**Date :** 2026-11-27  
**Périmètre :** OpenMausBot, NOD, dépendances Rust et assets tiers de VEXELYN.

> Cette revue est une analyse d'ingénierie, pas un avis juridique. Avant une
> distribution commerciale, faire valider le `NOTICE` et les obligations
> Apache-2.0 par un conseil compétent.

## 1. OpenMausBot

- **Licence du dépôt :** Apache License 2.0.
- **Copyright :** Milind Soni et contributeurs OpenMausBot, 2026.
- **NOTICE :** mentionne des adaptations de T3 Code (MIT), Cache Tax (MIT),
  hermes-official-plugins (MIT). Ces composants ne sont pas copiés par
  VEXELYN.
- **Conséquence :** Apache-2.0 autorise l'étude, la modification et la
  redistribution, avec conservation de la licence et des notices en cas de
  copie. VEXELYN n'a copié aucun fichier source, aucun asset et aucun texte.
  L'audit fonctionnel ne crée pas d'obligation de notice pour OpenMausBot.
- **Marques :** le nom, le logo et l'identité OpenMausBot/MausBot restent des
  marques de leurs titulaires. VEXELYN n'en utilise aucun élément.

## 2. NOD

- **Licence du dépôt :** Apache License 2.0.
- **Copyright :** n8n GmbH, 2026.
- **NOTICE :** signale que le processeur phonétique local inclut Spellophone et
  eSpeak NG sous **GPL-3.0-or-later**, et que le fichier
  `src/providers/local-speech/phonemizer-worker.ts` est distribué sous
  GPL-3.0-or-later. Le desktop embarque les licences et sources correspondantes.
- **Autres composants :** schémas Agent Plugins Apache-2.0 ; dépendances
  npm hétérogènes.
- **Conséquence :** VEXELYN n'utilise ni le composant de synthèse vocale, ni
  aucun code NOD. Une reprise du composant GPL contaminerait la distribution
  Apache-2.0 ; elle est exclue. La synthèse vocale VEXELYN sera soit absente de
  la première version, soit implémentée avec un moteur séparé et
  optionnel, clairement licencié.
- **WhatsApp :** NOD déclare `@whiskeysockets/baileys`, bibliothèque non
  officielle. VEXELYN n'intègre WhatsApp que via une API officielle, et
  n'inclut aucune bibliothèque non officielle.

## 3. Dépendances Rust prévues

Toutes les dépendances directes sont choisies sous licence permissive
(Apache-2.0, MIT, BSD, ISC, MPL-2.0 compatible). La liste est verrouillée par
`Cargo.lock` et vérifiée par `cargo deny` (configuration à ajouter avant la
1.0). Les composants notables :

| Composant | Licence | Usage |
|---|---|---|
| Tokio | MIT | runtime asynchrone |
| Axum / Tower / Hyper | MIT | serveur HTTP |
| Serde | MIT OR Apache-2.0 | sérialisation |
| SQLx | MIT OR Apache-2.0 | accès SQLite |
| SQLite | domaine public | base locale |
| Tracing | MIT | observabilité |
| Reqwest / Rustls | MIT OR Apache-2.0 / Apache-2.0 OR ISC OR MIT | HTTP et TLS |
| UUID | Apache-2.0 OR MIT | identifiants |
| Chrono | MIT OR Apache-2.0 | temps |
| Argon2 | MIT OR Apache-2.0 | dérivation de clé |
| ChaCha20-Poly1305 | Apache-2.0 OR MIT | chiffrement du Vault |
| portable-pty | MIT | terminal |
| clap | MIT OR Apache-2.0 | CLI |
| rust-embed | MIT | assets du Studio |

Les licences de chaque crate sont vérifiées dans `Cargo.lock` et par
l'outil `cargo-deny` en CI. Aucune dépendance GPL/AGPL n'est autorisée dans le
cœur.

## 4. Assets et polices

- Le logo VEXELYN est une création originale (SVG géométrique).
- L'interface utilise une pile de polices système ; aucune police tierce n'est
  embarquée dans la première version. Si une police est ajoutée, sa licence
  OFL sera incluse dans `NOTICE` et `assets/fonts/LICENSE`.
- Les icônes sont dessinées en SVG originales ou générées à partir de primitives
  géométriques. Aucune icône de OpenMausBot, NOD, n8n ou d'un fournisseur n'est
  copiée. Les noms de fournisseurs sont utilisés à titre nominatif.

## 5. Règles de contribution

1. Tout contributeur certifie que son code est original ou compatible
   Apache-2.0.
2. Aucun code copié d'un dépôt tiers sans notice et revue.
3. Aucun composant GPL/AGPL dans le cœur ; les intégrations optionnelles sont
   séparées et documentées.
4. Les assets doivent avoir une provenance et une licence traçables.
5. `NOTICE` est mis à jour à chaque ajout de composant tiers.

## 6. Conclusion

La stratégie VEXELYN est une **réimplémentation propre** des idées
fonctionnelles observées, avec sa propre architecture, ses propres types, son
propre schéma de données et son identité. Aucun code des deux références n'est
inclus. La distribution peut donc rester sous Apache-2.0, à condition de
maintenir les obligations de notice pour les dépendances effectivement
embarquées.
