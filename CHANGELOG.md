# Journal des versions

Toutes les évolutions notables de LaunchMe sont décrites ici.
Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
numérotation [SemVer](https://semver.org/lang/fr/). Les notes de chaque Release
GitHub sont tirées de ce fichier.

## [Non publié]

## [0.1.0-alpha.2] — 2026-12-16 · Logos des sources

### Ajouté

- Logos des launchers (Steam, Epic Games, GOG, Battle.net, EA, Ubisoft, Xbox,
  Riot, Rockstar, itch.io, Heroic, Lutris, Minecraft) dans la barre de gauche,
  sur les jaquettes et dans la liste ; ils prennent la couleur d'accent quand la
  source est sélectionnée.
- Les jeux trouvés par une intégration gardent leur temps de jeu d'une
  actualisation à l'autre (préparation des intégrations).

### Corrigé

- « JOUER » et « jouer » n'étaient pas traduits en anglais. Un test vérifie
  désormais que chaque texte de l'interface a sa traduction.

## [0.1.0-alpha.1] — 2026-12-15 · Fondations

Première version préliminaire : la charpente de LaunchMe, pour valider
l'interface, l'installation et les mises à jour. **On ne peut pas encore ajouter
ni lancer de jeux** : ça arrive dans la 0.2.

### Ajouté

- Fenêtre principale fidèle à la maquette : barre de gauche (jeux / logiciels,
  bibliothèque, sources), barre du haut, zone « sélection » avec activité sur
  14 jours, bibliothèque, barre d'état.
- Trois affichages : grandes jaquettes, petites jaquettes, liste. Au survol, la
  carte s'agrandit et montre ses boutons ; double-clic pour lancer.
- Recherche instantanée, filtres « tous » / « récents » / par source.
- Raccourcis : `ctrl f` rechercher, `Échap` effacer, flèches + `Entrée`,
  `ctrl 1/2/3` affichage, `ctrl tab` jeux ↔ logiciels, `F5` actualiser.
- Interface en français et en anglais (selon la langue du système).
- Bibliothèque SQLite versionnée, avec copie de sauvegarde avant migration.
- Mises à jour : vérification au démarrage, bandeau « nouvelle version »,
  téléchargement vérifié (SHA-256) et installation en un clic.
- Installeur Windows (sans droits administrateur) et AppImage Linux.
- Mode démonstration : `launchme --demo`.
