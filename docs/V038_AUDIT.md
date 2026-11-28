# VEXELYN v0.38 — Audit de la base v0.37.0

Date: 2026-11-28  
Branche: `feat/v0.38-production-hardening`  
Base: `41787ed` (v0.37.0), rapport `90b881e`

## Méthode

Audit statique du workspace Rust, des routes Axum, du Studio, des migrations
SQLite, des scripts de packaging et des tests. Les niveaux sont volontairement
conservateurs :

- **RÉELLE** : code intégré, appelé par l'API/CLI/Studio, validé par un test ou
  une exécution réelle.
- **PARTIELLE** : intégration ou validation incomplète.
- **SIMULÉE** : validée uniquement par un mock, sans intégration réelle.
- **ABSENTE** : non implémentée.

## Cartographie et maturité

| Sous-système | Emplacement | Interfaces | Intégration réelle | Tests | Maturité | Limites / risques |
|---|---|---|---|---|---|---|
| Domaine, IDs, états, DAG | `crates/vexelyn-domain` | types, validateurs | runtime, store, API | unitaires | RÉELLE | pas de schéma versionné public |
| SQLite et migrations | `crates/vexelyn-store` | `Database`, migrations | tous les services | tests store + migrations | RÉELLE | une seule base locale, pas de réplication |
| Providers OpenAI-compatible | `runtime/src/provider.rs` | `ModelProvider::complete/stream` | agent runtime | router, fallback, mocks | PARTIELLE | Gemini absent, retry ajouté sur non-streaming, pas de validation live des capacités |
| Anthropic | `provider.rs` | Messages API | agent runtime | code, pas de clé live | PARTIELLE | non-streaming uniquement |
| Routeur | `provider.rs` | sélection capacité/coût | agents | tests | RÉELLE | coûts fournis par l'utilisateur, circuit breaker simple |
| Agents et exécutions | `runtime/src/agent.rs` | `start/resume/cancel` | API/CLI/Studio | tests + appels réels | RÉELLE | annulation limitée au state, pas d'interruption réseau fine |
| Missions et graphes | `runtime/src/mission.rs` | plan, start, resume | API/Studio | test mock provider, reprise store | RÉELLE | échec d'une tâche = mission failed, rollback absent |
| Parallélisme borné | `mission.rs` | batches `max_parallel` | missions | test helper + E2E mock | RÉELLE | plafond 8, pas de scheduler global de ressources |
| Workflows | `automation/src/workflow.rs` | CRUD, run, resume | API/Studio | API + store | RÉELLE | reprise après crash limitée aux états persistés |
| Scheduler | `automation/src/scheduler.rs` | cron/once/interval | serveur | tests | PARTIELLE | pas de backfill détaillé des occurrences manquées |
| Mémoire / connaissance | `store`, `runtime/tools` | FTS5, outils | API/Studio | tests | PARTIELLE | pas de score de confiance, contradictions, expiration hybride |
| Browser CDP | `world/src/browser.rs` | navigate/click/type/screenshot | API/Studio | live Chromium | RÉELLE | profils non persistants, pas de politique de destination centrale |
| Computer local/container/host | `world/src/computer.rs` | Xvfb, bwrap, host | API/Studio | live Xvfb/container/host | RÉELLE | host opt-in, container = Chromium sandboxé, pas VM |
| Computer remote | `world/src/computer.rs` | SSH + Xvfb distant | API/Studio | fake-SSH live | PARTIELLE | pas de vrai hôte SSH testé, known_hosts strict désormais requis |
| Terminal PTY | `world/src/terminal.rs` | WebSocket | Studio | manuel | PARTIELLE | rendu ANSI minimal, session unique |
| Fichiers | `runtime/tools` | fs.* | API/Studio | tests confinement | RÉELLE | aperçu texte uniquement |
| MCP client | `crates/vexelyn-mcp` | stdio/HTTP | API/Studio/tools | mock stdio | RÉELLE | HTTP basique, ressources/prompts absents |
| MCP serveur | CLI `mcp serve` | JSON-RPC stdio | clients externes | test manuel + outils | RÉELLE | lecture seule, pas de mutations |
| Connecteurs/OAuth | `crates/vexelyn-connectors` | registry/request/OAuth | API/Studio | GitHub réel, OAuth mock | RÉELLE | presets natifs absents, pas de test OAuth réel |
| Plugins | `crates/vexelyn-plugins` | install/start/tools | API/Studio | bwrap, signatures, révocation | RÉELLE | pas de seccomp/VM, permissions déclaratives |
| Marketplace | plugins + API | local/distant | API/Studio | local réel, distant mock | PARTIELLE | pas de service public, index/expiration, rollback |
| Vault | `vexelyn-trust` | put/reveal/update | providers/connecteurs | tests | RÉELLE | pas de rotation automatisée planifiée |
| Policy Engine | `vexelyn-trust` | evaluate/approve | outils/API | tests | RÉELLE | toutes les routes ne passent pas par le PolicyEngine (actions utilisateur) |
| Approbations | trust/domain | one-use fingerprint | agents/API | tests | RÉELLE | pas de délégation multi-utilisateur |
| Audit | trust/audit | hash chain | services | test tamper | RÉELLE | pas d'export signé, pas de rétention |
| Notifications | `vexelyn-notify` | webhook/Telegram/SMTP | API/Studio | mocks | RÉELLE | Telegram/SMTP non testés en réel |
| Backups/restore | API + CLI | auto/manuel/restore | serveur/CLI | tests + restore réel | RÉELLE | pas de chiffrement/remote |
| API auth | `api/auth.rs` | bearer/cookie | toutes routes privées | tests | RÉELLE | taux de rafraîchissement token basique |
| CLI | `vexelyn-cli` | API | opérateur | manuel | RÉELLE | pas de tests CLI automatisés complets |
| Studio | `web/` | UI | serveur | parcours manuels | PARTIELLE | pas de tests E2E navigateur automatisés |
| Packaging | scripts | deb/rpm/AppImage | machine | builds locaux | RÉELLE | RPM non installé, AppImage GUI non lancée |
| Desktop | `apps/vexelyn-desktop` | Chromium `--app` | machine | manuel | PARTIELLE | pas d'UI native |

## Risques prioritaires

1. **Secrets d'environnement des plugins** : corrigé en v0.38 par `--clearenv`.
2. **Vérification des clés SSH** : passée de `accept-new` à `yes` ; un hôte
   inconnu échoue désormais explicitement.
3. **Capacités providers annoncées** : les capacités restent déclaratives ;
   aucun probe live automatique.
4. **Reprise de mission** : les tâches non idempotentes deviennent `Uncertain`,
   la mission est `Paused` ; la reprise automatique n'est pas implémentée.
5. **Studio** : la majorité des actions existent, mais les parcours navigateur
   ne sont pas couverts par des tests E2E automatisés.
6. **Marketplace** : le catalogue distant est signé, mais il n'existe pas de
   service public, d'expiration ni de rollback.

## Doublons / dette

- Deux couches de configuration Computer (`domain::config::ComputerConfig` et
  `world::ComputerConfig`) : mapping explicite, mais duplication à surveiller.
- Le terme « container » désigne bubblewrap + Chromium, pas un conteneur OCI.
- Les notifications et l'audit ont chacun leur table ; pas de corrélation
  unifiée dans le Studio.
- `PROJECT_STATUS.md` contenait des sections historiques incohérentes
  (« Not available in v0.4.0 ») ; corrigé progressivement.

## Conclusion d'audit

La base v0.37.0 est une implémentation réelle, locale et testée, mais elle
n'est pas encore une plateforme de production complète. Les priorités v0.38
retenues sont : durcissement des secrets/sandbox, vérification SSH stricte,
retry provider contrôlé, métriques, audit des actions Computer, documentation
honnête et validation de non-régression.
