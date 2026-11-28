# SYNTARA v0.38 — Sécurité

## Changements de durcissement

### Plugins

- `bwrap --clearenv` : plus d'héritage des variables d'environnement de
  l'hôte (tokens, clés).
- `--cap-drop ALL` : aucune capacité Linux supplémentaire.
- `HOME=/tmp`, réseau non partagé sauf permission `network`, dossier plugin en
  lecture seule sauf `filesystem:write`.
- signatures Ed25519, clés approuvées/révoquées, artefacts révoqués.

### SSH distant

- `StrictHostKeyChecking=yes` : un hôte inconnu échoue explicitement.
- `BatchMode=yes`, timeout de connexion.
- Aucun mot de passe stocké.
- Un hôte doit être ajouté à `known_hosts` avant utilisation.

### Audit Computer

- Chaque action API `computer.action` écrit un événement `computer.action`
  avec session, mode et type d'action.
- Les coordonnées et le texte tapé ne sont pas journalisés.

### Observabilité

- `/api/v1/metrics` authentifié expose uptime, agents, missions actives/
  terminées, approbations en attente.

### Providers

- Retry borné à 3 tentatives avec backoff court sur les completions
  non-streaming.
- Le circuit breaker existant reste actif.

## Limites non résolues

- Bubblewrap ne fournit pas de limite CPU/mémoire ni de seccomp dédié ici.
- Les permissions `secrets` et `computer` restent déclaratives.
- Les actions utilisateur directes via l'API ne passent pas par une approbation
  (elles sont authentifiées, mais pas approuvées une par une).
- Le mode host contrôle le bureau réel ; il est opt-in.
- Les messages d'équipe ne sont pas chiffrés au repos.
- Les clés SSH restent gérées par OpenSSH et `known_hosts`.
- Pas de rotation automatique des secrets Vault.

## Modèle de menace synthétique

| Menace | Mitigation actuelle | Reste |
|---|---|---|
| Plugin lit les secrets d'env | env vidé | accès fichiers hors bind |
| Plugin exfiltre par réseau | réseau non partagé par défaut | permission `network` explicite |
| Plugin malveillant signé | signature + trust + révocation | pas de seccomp/limites |
| Hôte SSH usurpé | known_hosts strict | pas de test réel |
| Injection LLM | contenu non fiable, PolicyEngine, SSRF | qualité des prompts |
| Fuite de secret dans logs | Vault, pas de log de valeur | logs applicatifs à auditer |
| Approbation rejouée | empreinte SHA-256, one-use | délégation multi-utilisateur |
