# Feuille de route

## Fait

- Cahier des charges et maquettes validés.
- Dépôt initialisé (licence GPLv3, documentation, police, icônes).

## Publié — v0.1.0-alpha.1 « fondations », v0.1.0-alpha.2 « logos des sources »

- [x] Workspace Rust : `launchme-core` + `launchme`.
- [x] Fenêtre Slint avec la disposition validée (barre de gauche, barre du haut,
      zone sélection, trois affichages, barre d'état), thème, police, icônes Lucide.
- [x] Base SQLite versionnée (éléments, sources, sessions, ordre des sources).
- [x] Traductions français / anglais.
- [x] Raccourcis clavier et navigation aux flèches.
- [x] Système de mise à jour (Releases GitHub, bandeau, SHA-256, installation en un clic).
- [x] CI Linux + Windows, audit des dépendances ; release : installeur Windows,
      AppImage, SHA256SUMS, attestations de provenance.

## Publié — v0.2.0-alpha.1 « premiers lancements »

- [x] Ajout manuel (bouton, `ctrl n`, glisser-déposer), nom proposé automatiquement.
- [x] Lancement sans shell, suivi des processus, sessions, panneau « en cours ».
- [x] Menu d'un jeu (⋯ / clic droit / Suppr) : modifier, ouvrir le dossier, retirer.
- [x] Affichage et taille de fenêtre retenus ; animation d'actualisation.

## Publié — v0.3.0-alpha.1 « sources personnalisées »

- [x] Sources personnalisées (nom, couleur, icône, espace), modification et suppression.
- [x] Dossiers surveillés (programme principal détecté, introuvables conservés).
- [x] Réordonnancement des sources par glisser-déposer ; « ranger dans ».
- [x] Survol des cartes stabilisé, marge de la grille.

## Ensuite

1. **v0.4** — paramètres complets, zone de notification, démarrage avec le système.
2. **v0.5** — contrat d'intégration + Steam, images automatiques, fenêtre Apparence.
3. **v0.6+** — autres launchers, recherche web intégrée et recadrage, jeux non installés, compagnons.
