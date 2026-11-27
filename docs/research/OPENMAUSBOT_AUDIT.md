# Audit technique — OpenMausBot

**Dépôt audité :** <https://github.com/milind-soni/OpenMausBot>  
**Commit audité :** `70eb44c1a27cd124b5dced709f024507693dbdc4` (2026-11-27)  
**Licence :** Apache License 2.0 (voir `LICENSE_REVIEW.md`)  
**Nature :** application Electron/React/TypeScript, serveur local appelé « harness », agents CLI.

Cet audit décrit le fonctionnement observé dans le code. Il ne reprend aucun code source.
Les décisions d'architecture SYNTARA qui en découlent sont dans
`ARCHITECTURE_DECISIONS.md` et le document `docs/ARCHITECTURE.md`.

## 1. Ce que le dépôt fait réellement

OpenMausBot est une application de bureau de type « messagerie d'agents » :

- chaque bot est un agent doté d'une personnalité, d'un modèle, d'un ordinateur
  cloud/local et d'applications connectées ;
- le serveur local (Node/TypeScript) possède les processus d'agents, les
  transcripts, les secrets et le bus d'événements ;
- l'interface Electron/React dialogue avec ce serveur en HTTP et en SSE ;
- les agents s'exécutent via des CLI externes (`claude`, `codex`, `grok`, CLI
  personnalisés) et non via une API de modèle unique ;
- plus de 500 applications sont annoncées via un fournisseur tiers (Composio).

Le dépôt contient une très grande base de tests (plus de 3 600 fichiers
`*.test.ts`), ce qui confirme que les mécanismes décrits ci-dessous sont des
contrats testés, pas seulement des intentions.

## 2. Contrats et SPI observés

`server/contracts.ts` définit deux niveaux distincts :

1. **`ProviderDriver`** : fabrique de fournisseurs. Il porte `driverKind`,
   métadonnées, `decodeConfig`, `defaultConfig`, catalogue de modèles,
   installation éventuelle et `create()`. Un driver peut être un CLI local ou
   une API facturée (`EngineAccess = subscription | custom | api`).
2. **`ProviderInstance`** : instance vivante. Elle expose le catalogue, la
   snapshot de santé, l'authentification, le rafraîchissement des modèles,
   `generateText`, `generateMemoryText`, `reviewPermission` et `dispose()`.

Le registre (`server/harness/registry.ts`) :

- charge les configurations par identifiant d'instance ;
- crée un driver par type puis une instance par configuration ;
- cache les snapshots avec un délai de réutilisation ;
- sérialise les probes sur les petites machines ;
- gère les échecs « calmes » et les retries ;
- sépare les instances réelles des « shadow instances » indisponibles ;
- publie des événements de télémétrie et de changement d'état.

**Enseignement :** un agent CLI externe et un fournisseur d'API n'ont pas le même
contrat. Le CLI possède un binaire, une version, une installation, un processus,
un PTY et un cycle d'authentification. L'API possède une clé, un endpoint, des
capacités de streaming et de tool calling. SYNTARA sépare donc
`AgentDriver` (CLI) et `ModelProvider` (API).

## 3. Bus d'événements

`server/harness/bus.ts` est un bus fan-in/fan-out :

- les événements des adapters sont horodatés et enrichis de l'instance ;
- les deltas de texte sont fusionnés pendant environ 50 ms ;
- les événements durables sont écrits en NDJSON dans les transcripts ;
- une file bornée (événements et octets) protège la mémoire ; en cas de
  dépassement, des événements sont abandonnés et un avertissement est publié ;
- les événements de progression purement visuels ne sont pas persistés ;
- les événements terminaux libèrent les verrous de tour ;
- les secrets sont masqués avant écriture.

Le fan-out SSE (`server/sse-fanout.ts`) :

- coupe un client dont le buffer dépasse 4 Mio au lieu de bloquer le serveur ;
- abandonne les images d'écran sous backpressure, jamais les événements
  durables ;
- envoie un heartbeat et permet la reprise par `Last-Event-ID`.

**Enseignement :** SYNTARA doit avoir un bus typé, un journal persistant, des
événements SSE rejouables et une politique explicite de backpressure. Un flux
d'écran ne doit jamais faire perdre un événement d'audit.

## 4. Serveur, API et sécurité

Le serveur écoute sur `127.0.0.1`. La politique de sécurité du dépôt indique :

- les lectures loopback anonymes sont autorisées dans les builds packagés,
  mais les mutations exigent un capability token par lancement ou une session
  appairée ;
- les routes d'administration sont refusées aux appels sans session ;
- les clés API sont en écriture seule via l'API ;
- certains secrets restent toutefois en clair dans `config.json` (clés de
  drivers, variables MCP, `mcp-oauth.json`), ce que le projet documente comme
  une limite connue ;
- le broker de permissions est la couche de consentement pour les actions
  risquées ; le mode « Full access » les approuve d'avance ;
- les agents s'exécutent avec les privilèges de l'utilisateur.

**Limites observées :** la sécurité dépend fortement du modèle de menace local ;
le mode Full access élargit beaucoup la surface ; les secrets ne sont pas tous
scellés ; le contrôle de l'ordinateur hôte est désactivé sous Wayland.

## 5. Computer Use

Le dépôt distingue :

- ordinateur cloud ;
- VM locale isolée ;
- ordinateur hôte (opt-in explicite, macOS et Ubuntu Xorg ; Wayland désactivé) ;
- navigation pilotée par un bundle de navigateur isolé ;
- outils d'accessibilité (AT-SPI sous Linux) pour agir sur les fenêtres ;
- capture d'écran et observation en direct.

**Enseignement :** SYNTARA applique quatre modes (`local`, `container`,
`remote`, `host`), refuse `host` par défaut, et sépare le contrôle du navigateur
du contrôle du bureau. Le terminal doit être un vrai PTY.

## 6. Gestion des sessions, desktop et packaging

- Les transcripts et événements sont persistés dans `~/.openmausbot`.
- Le desktop Electron embarque l'interface, un serveur local et des binaires
  auxiliaires.
- Le packaging couvre macOS, Windows, Ubuntu (`.deb`, AppImage), Fedora
  (`.rpm`).
- Les tests incluent des tests Electron, des tests de serveur packagé et des
  tests E2E.

**Enseignement :** la distribution Linux doit être une priorité, mais SYNTARA
ne doit pas imposer Electron ni un runtime Node. Le noyau reste Rust ; le
desktop peut être un shell natif et l'interface Studio une application web
locale servie par le même binaire.

## 7. Fonctionnalités intéressantes et limites

| Sujet | Fonctionnement observé | Limite | Décision SYNTARA |
|---|---|---|---|
| Drivers | Registre de drivers + instances, snapshots, probes | Contrat unique pour CLI et API, complexité | Deux contrats distincts, registre typé |
| Bus | Bus fan-in/fan-out, NDJSON, SSE | File bornée avec perte d'événements | Bus typé, journal audit séparé, perte interdite pour l'audit |
| Agents | Agents persistants avec personnalité et modèle | Dépend de CLI externes | Runtime natif + drivers CLI optionnels |
| Ordinateur | Cloud, VM, hôte, navigateur | Hôte limité, Wayland non supporté | 4 modes, hôte off par défaut, navigateur CDP |
| Connecteurs | 500+ apps via Composio | Dépendance externe, données peu typées | Connecteurs natifs + HTTP générique + MCP |
| Sécurité | Broker, capabilities, Full access | Secrets partiellement en clair | Vault chiffré, politiques serveur, approbations signées |
| Tests | Très grande couverture TS | Coût de maintenance | Tests Rust ciblés + E2E |
| Packaging | Electron multi-plateforme | Electron/Node imposés | Binaire Rust + paquets Linux natifs |

## 8. Ce que SYNTARA ne reprend pas

- Aucun code TypeScript, aucun composant React, aucun asset.
- Aucun nom, logo, texte marketing ou identité visuelle.
- Aucune dépendance à Electron, Node, Composio ou aux CLI propriétaires.
- Aucune reprise de `config.json` ou d'un format de données existant.
