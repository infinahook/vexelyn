# SSH Connector Engine

## Choix d'architecture

Le connecteur utilise le client **OpenSSH système** avec des options strictes
plutôt qu'un second serveur SSH embarqué :

```
ssh -i <clé Vault> -o BatchMode=yes -o StrictHostKeyChecking=yes \
    -o UserKnownHostsFile=<known_hosts dédié> -o IdentitiesOnly=yes \
    -o ConnectTimeout=10 -p <port> user@host <commande>
```

- **Aucun TOFU** : `known_hosts` est obligatoire à la création ; une clé d'hôte
  inconnue fait échouer la connexion (`StrictHostKeyChecking=yes`), elle n'est
  jamais acceptée automatiquement.
- **Clé privée uniquement via Vault** (`key_ref`/`private_key` en écriture),
  écrite dans un fichier temporaire `0600` supprimé après l'exécution.
- **Allow-list de commandes obligatoire** : commande exacte ou préfixe terminé
  par `*`. Liste vide = refus de toute exécution. Un `*` seul est refusé.
- Validation des hôtes/usernames (pas d'espaces, caractères de contrôle ni
  métacaractères shell, pas de valeur commençant par `-`).
- Timeout 45 s, sortie tronquée à 64 Kio, historique persisté
  (`0024_ssh_hosts`, `ssh_executions`).
- `ssh.exec` passe par PolicyEngine (risque ExternalCommunication) avec
  approbation humaine.

## Limites (PARTIAL)

- Aucun `sshd` local n'est disponible dans l'environnement : la vérification
  réelle de clé d'hôte, le transfert de fichiers et la commande réussie ne sont
  pas couverts en E2E ; le test exerce la validation, l'allow-list, la politique
  et le chemin d'échec réseau.
- Pas de transfert SFTP/SCP implémenté dans cette version.
- Pas de rotation/gestion de clés multiples par hôte.
