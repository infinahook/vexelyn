# Lifecycle

États : registered, validated, active, disabled, failed.

Transitions API :
- register → registered ;
- validate → validated ou failed ;
- activate → active (dépendances présentes, non désactivées, versions exactes,
  pas de cycle) ;
- disable → disabled ;
- delete → supprimé.

Aucune activation de processus, aucun chargement d'extension et aucune
réconciliation après redémarrage ne sont implémentés.
