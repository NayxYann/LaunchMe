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

## Publié — v0.4.0-alpha.1 « paramètres »

- [x] Fenêtre Paramètres : général, jeux et lancement, apparence, données,
      raccourcis, à propos (sections Intégrations et Images avec la v0.5).
- [x] Zone de notification (Windows ; Linux via StatusNotifierItem), démarrage
      avec le système, instance unique.
- [x] Sauvegardes quotidiennes de la base, tri de la bibliothèque, langue au choix.

## Publié — v0.5.0-alpha.1 « Steam et images »

- [x] Contrat d'intégration, Steam (installés), Paramètres › Intégrations, page
      par intégration (clic droit sur la source), fermeture auto des launchers.
- [x] Images automatiques (cache Steam, boutique Steam, recherche par nom),
      fenêtre « apparence » (Google Images dans le navigateur + coller), recadrage.

## Publié — v0.6.0-alpha.1 « Epic, Battle.net et Riot »

- [x] Epic Games (ancien + nouveau launcher), Battle.net (lancement à froid),
      Riot Games + Porofessor (LoL / TFT).
- [x] Steam et Epic : jeux possédés non installés, bouton « installer ».
- [x] Masquer / « masqués », interrupteur « non installés », jeu ↔ logiciel,
      bouton du bandeau, « en cours », survol instantané.

## Publié — v0.7.0-alpha.1 « tous les launchers »

- [x] GOG, EA app, Ubisoft Connect, Xbox, Heroic, Lutris, itch.io, MultiMC / Prism.
- [x] Page d'accueil plein écran (rouvrable).
- [x] Mémoire : vignettes, images des seules cartes visibles, fond à la demande.
- [x] F5 + mises à jour, survol sans trou, bandeau figé pendant une partie,
      bande de fermeture du launcher.

## Publié — v0.8.0-alpha.1 « images et favoris »

- [x] SteamGridDB (clé dans le trousseau, réglages comme PlayNow), logos,
      icône du programme par défaut.
- [x] Favoris, source « sans source » personnalisable.
- [x] Aucune intégration cochée au premier démarrage, barres de chargement,
      transactions, fermetures en arrière-plan.
- [x] Porofessor : fermeture complète, option « fermer aussi Overwolf ».

## Publié — v0.9.0-alpha.1 « barre sur mesure »

- [x] Vues et sections de la barre de gauche réordonnables (glisser-déposer),
      menu clic droit, vues masquables, couleur des launchers.
- [x] « tout automatique » dans la fenêtre d'apparence, cartes de l'accueil.

## Publié — v1.0.0-beta.1 « clair et net »

- [x] Thème clair (système / clair / sombre), couleur libre partout.
- [x] Halo des logos sombres, démarrage sur la première vue, paramètres
      rouverts sur « général », bouton « installer » recadré.

## Publié — v1.0.0-beta.2 « bien posé »

- [x] Fenêtre centrée à l'ouverture, plaque gris moyen derrière les logos,
      bouton « installer » réduit à son icône sous les cartes.

## Publié — v1.0.0 « première version »

- [x] Version officielle. Plaque des logos à la couleur d'accent.

## Publié — v1.0.1 « bien en main »

- [x] Plantage à la désactivation d'une intégration corrigé.
- [x] Glisser-déposer de la barre de gauche robuste et plus visuel.
- [x] Plaque des logos au style du bouton « jouer ».

## Publié — v1.0.2 « tout pareil »

- [x] Glisser-déposer identique pour lignes et sections.
- [x] Composants communs : interrupteur, bouton, champ, pastille, entrée de
      menu, fond assombri ; confirmation par fenêtre partout.

## Publié — v1.0.3 « au premier plan »

- [x] Retour au premier plan fiable en fin de partie (devant Steam).

## Publié — v1.0.4 « bureau rangé »

- [x] L'icône du bureau supprimée ne revient plus après une mise à jour.
- [x] Release avec cache de compilation ; script de l'installeur vérifié en CI.

## Publié — v1.0.5 « Battle.net »

- [x] Lancement Battle.net vérifié, commande renvoyée si le jeu ne démarre pas.

## Publié — v1.0.6 « Linux »

- [x] Intégrations Windows masquées sous Linux ; choix de l'accueil gardés.
- [x] Détection des jeux Steam par le chemin réel ; fermetures Linux.

## Publié — v1.0.7 « arguments »

- [x] Arguments de lancement pour les jeux Steam.

## Publié — v1.0.8 « sa place »

- [x] Fenêtre réaffichée à sa dernière position.

## Publié — v1.0.9 « plus de place »

- [x] Barre de gauche réduite aux icônes, redémarrage complet (Maj+F5),
      fenêtre centrée au premier affichage depuis la zone de notification.

## Publié — v1.0.10 « barre réduite soignée »

- [x] Barre réduite : traits fins, « ajouter », « en cours » et « non
      installés » compacts.

## Publié — v1.1.0 « un seul menu »

- [x] Barre qui se replie (animée, icônes fixes), jeu en cours en carré,
      glisser-déposer fiabilisé.

## Publié — v1.1.1 « repli fluide »

- [x] Animation de la barre sans sauts, titre du cadre entier, jaquette du jeu
      en cours au même format.

## Publié — v1.1.2 « barre repensée »

- [x] Barre pilotée par une seule animation (cartes comprises), « en cours »
      qui se transforme, déplacement des sources corrigé.

## Publié — v1.1.3 « tout en mouvement »

- [x] Cartes en L, carré du jeu en cours, clic qui replie, fondu de la
      sélection, CPU au repos.

## Publié — v1.1.4 « finitions »

- [x] Sélection en rideau, « en cours » seulement pendant une partie,
      jaquettes sans retard.

## Publié — v1.1.5 « barre rangée »

- [x] « Nouvelle source » en bas, « en cours » animé, liens GitHub.

## Publié — v1.1.6 « check-up »

- [x] Réinitialisation des paramètres, sélecteur d'affichage, raccourcis,
      animations jamais bloquées ; tour complet de l'interface.

## Publié — v1.1.7 « désinstaller »

- [x] Désinstaller depuis les paramètres (garder les réglages ou tout
      supprimer), Windows et AppImage.

## Ensuite

1. **v1.0.x** — retours des essais sur Linux (AppImage), corrections.
2. **v1.1** — Amazon Games (Windows), programmes associés, fermeture du
   launcher réglable par jeu, page de statistiques.
2. **v0.9+** — autres launchers, recherche web intégrée et recadrage, jeux non installés, compagnons.
