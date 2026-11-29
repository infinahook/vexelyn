# WebSocket Connector Engine

## Capacités livrées

- Sessions bornées (max 32 par espace), cycle `connected → closed` (erreurs
  explicites), heartbeat ping périodique, fermeture propre, reconnexion.
- Destinations `ws://` et `wss://` (TLS rustls, racines webpki), headers
  autorisés (pas de `Host`/`Connection`/`Content-Length`), authentification
  optionnelle par référence Vault (`Authorization: Bearer`).
- Validation SSRF **sans TOCTOU** : le nom est résolu une fois, **toutes** les
  adresses sont validées (privées/loopback/link-local/multicast/plages
  réservées refusées sauf `security.allow_private_http`), puis la connexion TCP
  est ouverte **directement vers l'adresse validée**. Le nom d'origine ne sert
  qu'au header `Host` et au SNI TLS ; aucune seconde résolution DNS n'a lieu
  entre validation et connexion. Les adresses validées sont re-résolues à
  chaque connexion et reconnexion.
- Limites : taille des messages (défaut 256 Kio, max 8 Mio), timeout de
  connexion 15 s, réception bornée par timeout/limite, buffer de 64 messages.
- Persistance des métadonnées de session (`0023_ws_sessions`), sans secret ;
  les sessions vivent en mémoire et sont perdues au redémarrage (statut non
  réconcilié).
- API sous `/api/v1/ecosystem/websockets` : création/connexion, liste,
  inspection, envoi, réception, fermeture, reconnexion.
- PolicyEngine : `ws.connect` et `ws.send` sont évalués (risque
  ExternalCommunication) ; approbation humaine si requise, avec
  `approval_id` pour l'exécution approuvée.
- Événements d'app (`ws_connected`, `ws_sent`, `ws_closed`).

## Limites

- Pas d'abonnements serveur normalisés (les messages sont lus par polling).
- Pas de quotas réseau fins (débit/volume cumulé) dans cette version.
- Pas de reconnexion automatique avec backoff : reconnexion explicite.
- Les sessions ne reprennent pas après redémarrage.

## Tests

- `crates/vexelyn-connectors/tests/ws_local.rs` : serveur WS local réel
  (echo), envoi/réception, limite de taille, fermeture, refus SSRF privé,
  persistance ; **épinglage** (localhost → adresse validée, header `Host`
  conservé) et reconnexion avec nouvelle résolution.
- `crates/vexelyn-api/tests/websocket_e2e.rs` : politique (approbation requise),
  création, envoi, réception, message trop gros, fermeture.
