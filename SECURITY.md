# Sécurité

## Signaler une faille

Merci de **ne pas** ouvrir d'issue publique. Utilise le signalement privé de GitHub :
onglet **Security** › **Report a vulnerability** du dépôt
(https://github.com/NayxYann/LaunchMe/security/advisories/new).

Indique la version de LaunchMe, le système, et comment reproduire. Réponse
visée sous 7 jours.

## Versions suivies

Seule la dernière version publiée reçoit des correctifs.

## Ce que fait LaunchMe pour ta sécurité

- **Mises à jour** : téléchargées uniquement depuis les Releases de ce dépôt, en
  HTTPS ; la somme SHA-256 de chaque fichier est vérifiée avant installation ;
  rien n'est installé sans ton accord. Chaque fichier publié porte une
  attestation de provenance GitHub : `gh attestation verify <fichier> --repo NayxYann/LaunchMe`.
- **Aucun mot de passe** de service tiers n'est demandé. Les clés API (Steam,
  SteamGridDB) sont rangées dans le trousseau du système.
- Les jeux sont lancés **sans passer par un shell** (pas d'injection possible
  par un nom ou un argument).
- Dépendances surveillées par Dependabot et `cargo deny` (failles connues,
  licences, provenance) à chaque modification.
