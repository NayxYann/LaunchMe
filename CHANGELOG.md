# Journal des versions

Toutes les évolutions notables de LaunchMe sont décrites ici.
Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
numérotation [SemVer](https://semver.org/lang/fr/). Les notes de chaque Release
GitHub sont tirées de ce fichier.

## [Non publié]

## [0.3.0-alpha.1] — 2026-12-16 · Sources personnalisées

### Ajouté

- **Sources personnalisées** (« nouvelle source ») : nom, couleur, icône choisie
  dans une banque de 20 icônes, espace jeux ou logiciels. Clic droit sur une
  source pour la modifier ou la supprimer.
- **Dossier surveillé** (facultatif) : chaque sous-dossier devient un élément ;
  le programme principal est trouvé tout seul (même nom que le dossier, sinon le
  plus gros exécutable ; installeurs, désinstalleurs et outils écartés). Relu au
  démarrage et avec `F5`. Un dossier disparu ne supprime rien : ses éléments
  sont grisés « introuvables » et reviennent avec lui.
- **Réordonner les sources** par glisser-déposer dans la barre de gauche.
- **Ranger un élément** ajouté à la main dans une source personnalisée (choix
  « ranger dans » de la fenêtre d'ajout / modification). Ajouter depuis une
  source affichée l'y range directement.

### Corrigé

- Survol des cartes : plus de clignotement. La carte reste ouverte quand on
  descend sur ses boutons (▶ jouer, apparence, ⋯), le double-clic fonctionne
  partout, et un court délai évite d'ouvrir les cartes qu'on ne fait que
  traverser. Idem pour les lignes de la liste.
- La carte agrandie ne déborde plus du cadre de la bibliothèque.

## [0.2.0-alpha.1] — 2026-12-16 · Premiers lancements

LaunchMe devient utilisable : on ajoute ses jeux et logiciels, on les lance,
et le temps de jeu est compté.

### Ajouté

- **Ajouter un jeu ou un logiciel** : bouton « ajouter », `ctrl n`, ou
  **glisser un programme sur la fenêtre**. Le nom est proposé tout seul (nom du
  produit inscrit dans le .exe, sinon nom du fichier nettoyé). Arguments et
  dossier de travail facultatifs.
- **Lancer** : double-clic, bouton ▶, `Entrée` ou menu. Le programme est lancé
  sans passer par un shell.
- **Suivi du temps de jeu** : LaunchMe suit le programme, ses sous-processus et
  ceux démarrés depuis le dossier du jeu (petits lanceurs). Les sessions de moins
  d'une minute ne comptent pas. Le graphique d'activité se remplit.
- **Panneau « en cours »** : jeu lancé, voyant qui pulse, chrono en direct,
  bouton « arrêter le suivi ».
- Pendant une partie, LaunchMe se réduit, puis revient au premier plan à la fin.
- **Menu d'un jeu** (`⋯` ou clic droit) : jouer, modifier, ouvrir le dossier,
  retirer de LaunchMe (avec confirmation ; `Suppr` aussi).
- Programme disparu : message clair et fenêtre de modification ouverte pour
  corriger le chemin.
- **Animation d'actualisation** (`F5`) : l'icône tourne et un trait lumineux
  balaie la barre du haut.
- L'affichage choisi (grandes / petites jaquettes / liste) et la taille de la
  fenêtre sont retenus.

### Modifié

- Base de données en version 2 (réglages), migrée automatiquement avec une
  copie de sauvegarde.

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
