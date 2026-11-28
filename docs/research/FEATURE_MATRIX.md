# Matrice fonctionnelle — références → SYNTARA

Légende de priorité : **P0** indispensable à la première livraison,
**P1** première livraison si le socle est stable, **P2** après la 1.0.
Légende d'état SYNTARA : `NOT_STARTED`, `DESIGNED`, `IMPLEMENTING`,
`IMPLEMENTED`, `INTEGRATED`, `TESTED`, `VERIFIED`, `BLOCKED`.

| # | Fonction | Référence observée | Limite de la référence | Architecture SYNTARA | Techno | Tests | Prio | État |
|---|---|---|---|---|---|---|---|---|
| F01 | Agents persistants | OpenMausBot (bots), NOD (agent) | couplage Electron/CLI ou Node/PG | entité `Agent` versionnée, état explicite, runtime natif | Rust, SQLite | unit + API | P0 | IMPLEMENTING |
| F02 | Contrats drivers | OpenMausBot `ProviderDriver`/`ProviderInstance` | un seul contrat CLI/API | `AgentDriver` et `ModelProvider` séparés | traits Rust | contrat + mocks | P0 | IMPLEMENTING |
| F03 | Registre providers | OpenMausBot registry | complexité, cache implicite | registre typé, snapshots explicites, capacités déclarées | Rust | unit + intégration | P0 | IMPLEMENTING |
| F04 | Streaming | OpenMausBot SSE | perte possible sous backpressure | SSE rejouable + audit séparé | Axum, tokio-stream | intégration | P0 | DESIGNED |
| F05 | Multi-agents | OpenMausBot équipes, NOD sous-agents | permissions héritées implicitement | équipes + grants par agent | Rust | intégration | P1 | DESIGNED |
| F06 | Orchestrateur | NOD tâches, OpenMausBot bots | dépend du modèle | planificateur + modes réels + graphe + batches parallèles | Rust | intégration | P0 | INTEGRATED |
| F07 | Missions / tâches | NOD tasks | couplage serveur | graphe persistant, batches parallèles, mailbox agents, idempotence | SQLite | reprise + concurrence | P0 | INTEGRATED |
| F08 | Computer use | les deux | modes hôte risqués | Xvfb isolé, souris/clavier/capture, hôte off | Rust, Xvfb/xdotool | E2E | P1 | INTEGRATED |
| F09 | Navigateur | les deux (CDP) | pages non fiables | Chromium isolé, CDP, capture, actions | CDP/WebSocket | E2E | P1 | INTEGRATED |
| F10 | Terminal | OpenMausBot, NOD | faux terminal possible | PTY réel, sessions, signaux | portable-pty | intégration | P1 | INTEGRATED |
| F11 | Fichiers | NOD local-files | TOCTOU | racines, canonicalisation, refus liens | Rust | sécurité | P0 | TESTED |
| F12 | Workflows | NOD/n8n héritage | UI lourde | moteur DAG + éditeur SVG | Rust + JS | unit + E2E | P0 | DESIGNED |
| F13 | Connecteurs | OpenMausBot Composio, NOD apps | dépendances externes | registre HTTP, auth Vault, OAuth PKCE, SSRF | Rust | mock + réel | P1 | INTEGRATED |
| F14 | MCP | NOD | outils non fiables | client stdio/HTTP, outils « external trust », appels approuvés | Rust, JSON-RPC | mock + réel | P1 | INTEGRATED |
| F15 | Mémoire | NOD | auto-mémoire risquée | 8 couches, provenance, confiance | SQLite FTS5 | unit + sécurité | P0 | DESIGNED |
| F16 | Knowledge | NOD partiel | formats limités | ingestion multi-format, chunks, citations | Rust | intégration | P1 | DESIGNED |
| F17 | Vault | NOD | pas de HSM | XChaCha20 + Argon2id, références | RustCrypto | unit + audit | P0 | DESIGNED |
| F18 | Politiques | NOD trust | dépend du modèle | moteur déterministe serveur | Rust | table-driven | P0 | DESIGNED |
| F19 | Approbations | NOD | couplage chat | empreinte d'action, TTL, usage unique | Rust | sécurité | P0 | DESIGNED |
| F20 | Audit | exigence spec | — | chaîne SHA-256, vérification | Rust | unit + E2E | P0 | DESIGNED |
| F21 | Scheduler | NOD schedules | fuseaux complexes | cron + once + event, persistant | cron, tokio | intégration | P1 | DESIGNED |
| F22 | Notifications | les deux | canaux externes | centre local + webhook + desktop | Rust | intégration | P1 | DESIGNED |
| F23 | Plugins | les deux | isolation variable | manifeste + checksum + Ed25519 + révocation clé/artefact + bubblewrap | Rust | sécurité | P2 | INTEGRATED |
| F24 | Marketplace | exigence spec | — | catalogue local signé (P2) | Rust | unit | P2 | DESIGNED |
| F25 | Desktop | les deux | Electron/Node | shell natif + Studio web local | Rust | E2E | P0 | DESIGNED |
| F26 | API | les deux | couplage interne | REST versionnée + SSE + WS | Axum | contrat | P0 | DESIGNED |
| F27 | CLI | exigence spec | — | clap, mêmes services | Rust | CLI | P0 | DESIGNED |
| F28 | Packaging | OpenMausBot | Electron | binaire + .deb + tarball | dpkg-deb, scripts | installation | P0 | IMPLEMENTED |
| F29 | Observabilité | les deux | logs partiels | tracing, corrélation, métriques | tracing | unit | P0 | DESIGNED |
| F30 | Resource manager | OpenMausBot | peu visible | admission control, profils | sysinfo | intégration | P1 | DESIGNED |

## Ce qui est volontairement hors périmètre initial

- WhatsApp via API non officielle : interdit.
- Paiements réels : l'approbation et l'audit sont implémentés, aucun processeur
  de paiement n'est intégré.
- Marketplace distante : catalogue local d'abord, signature et distribution
  ensuite.
- Synthèse vocale : composant séparé, licence vérifiée, pas avant la stabilité
  du cœur.
- Support Windows/macOS : l'architecture est portable, la livraison initiale
  cible Linux.
