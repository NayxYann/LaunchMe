# Journal des versions

Toutes les évolutions notables de LaunchMe sont décrites ici.
Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/),
numérotation [SemVer](https://semver.org/lang/fr/). Les notes de chaque Release
GitHub sont tirées de ce fichier.

## [Non publié]

## [1.1.7] — 2026-12-22 · Désinstaller

### Ajouté

- Paramètres › à propos : « désinstaller, garder mes réglages » ou « tout
  supprimer » (bibliothèque, temps de jeu, images, sauvegardes, réglages et
  clés du trousseau), avec confirmation. Le démarrage avec le système est
  retiré dans les deux cas ; tes jeux ne sont jamais touchés.
- « Réduire les animations » explique que les réglages d'animation du système
  (Windows : « effets d'animation ») les réduisent aussi.

## [1.1.6] — 2026-12-22 · Check-up

### Ajouté

- Paramètres : « réinitialiser l'onglet » sur chaque onglet qui a des réglages,
  et « tout réinitialiser », avec confirmation. La bibliothèque, les
  intégrations, la clé SteamGridDB et le démarrage avec le système ne sont pas
  touchés.
- Raccourcis : Maj+F5 (redémarrer LaunchMe) figure dans la liste.

### Corrigé

- Le sélecteur d'affichage (grandes jaquettes, petites jaquettes, liste)
  débordait de son cadre : trois carrés alignés, centrés.
- Les animations de la barre et de la zone « sélection » ne peuvent plus
  rester coupées pour toute la session (elles s'activent au premier clic).
- Raccourcis : les descriptions longues passent à la ligne au lieu d'être
  coupées.

## [1.1.5] — 2026-12-22 · Barre rangée

### Modifié

- « Nouvelle source » descend en bas de la barre, sous « ajouter un jeu » et
  dans le même style : la liste des sources est plus nette.
- « En cours » monte et apparaît en fondu au lancement d'un jeu, et repart de
  la même façon à la fin (son contenu reste visible jusqu'au bout).

### Ajouté

- Le logo LaunchMe (en haut à gauche) et « LAUNCHME » (en bas à gauche)
  ouvrent la page GitHub du projet.

## [1.1.4] — 2026-12-22 · Finitions

### Modifié

- La zone « sélection » s'ouvre et se ferme en douceur (en rideau) quand on
  l'affiche ou la masque ; la bibliothèque suit.
- « En cours » n'apparaît que lorsqu'un jeu tourne (ou pendant le compte à
  rebours de fermeture du launcher), avec une petite animation, barre dépliée
  comme réduite.

### Corrigé

- Au repli ou au dépliage de la barre, les jaquettes changeaient de taille en
  retard et le nom du jeu passait par-dessus : tout finit maintenant en même
  temps.

## [1.1.3] — 2026-12-22 · Tout en mouvement

### Modifié

- Cartes : au repli ou au dépliage de la barre, une carte qui change de ligne
  glisse d'abord sur sa ligne puis monte à sa place (l'inverse au dépliage),
  au lieu de traverser les autres.
- Barre réduite : le jeu en cours est un carré (icône du jeu, pastille verte)
  qui s'agrandit en jaquette au dépliage ; l'écart avec le cadre du dessus est
  resserré.
- Un clic sur le jeu en cours réduit ou déplie la barre, quelle que soit la
  façon dont elle a été ouverte.
- Zone « sélection » : les infos du jeu apparaissent en fondu quand il change.
- Animation de la barre un peu plus lente (300 ms), plus lisible.

### Corrigé

- Consommation CPU pendant une partie : les points qui pulsaient forçaient la
  fenêtre à se redessiner sans arrêt ; ils sont fixes, et la surveillance du
  jeu passe à toutes les 2 s.

## [1.1.2] — 2026-12-22 · Barre repensée

### Modifié

- La barre de gauche a été entièrement revue : une seule animation pilote
  tout, donc tout bouge ensemble et en douceur. Les icônes ne bougent pas, la
  partie droite se rabat, les textes s'effacent, le sélecteur jeux / logiciels
  se transforme, et les cartes glissent vers leur nouvelle place au lieu de
  sauter.
- « En cours » se transforme aussi : en barre réduite, il ne reste que la
  jaquette (même marge que dépliée, pastille verte « en jeu ») ou le compte à
  rebours ; sans jeu, le cadre disparaît.

### Corrigé

- Déplacer une source dans la barre pouvait ne rien faire ou la placer au
  mauvais endroit quand des intégrations sont cachées (par exemple sous Linux).
- Le titre des cadres ne paraît plus barré pendant le fondu.
- L'état réduit mémorisé ne s'anime plus au démarrage.

## [1.1.1] — 2026-12-22 · Repli fluide

### Corrigé

- Barre de gauche : l'animation ne saute plus. La barre se déplie par-dessus le
  contenu et la grille ne se réorganise qu'une fois (au début du repli, à la fin
  du dépliage) ; son contenu n'est plus recalculé pendant l'animation.
- Le titre « launchme » du cadre n'est plus coupé.
- Barre réduite : la jaquette du jeu en cours a le même format et la même marge
  que dans le cadre déplié, avec une pastille verte « en jeu ». Après l'avoir
  ouverte ainsi, un clic sur la jaquette (marquée « ») replie la barre.

## [1.1.0] — 2026-12-22 · Un seul menu

### Modifié

- La barre de gauche se replie et se déplie en douceur : c'est le même menu,
  dont la partie droite se rabat. Les icônes restent exactement à leur place,
  avec les mêmes cadres et couleurs.
- Barre réduite : le jeu en cours apparaît en bas en petit carré (cadre vert ;
  violet avec le compte à rebours de fermeture). Un clic rouvre la barre pour
  le gérer.

### Corrigé

- Un clic où la souris bougeait légèrement sur une vue ou une source pouvait
  laisser une copie de la ligne affichée, comme une sélection qui ne partait
  plus. Le glisser ne commence plus qu'au-delà de quelques pixels, et il est
  toujours annulé au relâchement.
- Glisser une ligne dans la barre réduite n'affiche plus son texte qui déborde.

## [1.0.10] — 2026-12-22 · Barre réduite soignée

### Corrigé

- Barre de gauche réduite : plus de trou entre les groupes (les titres deviennent
  de fins traits), « ajouter » réduit à son icône, et « en cours » en version
  compacte (jaquette et durée, ou compte à rebours) au lieu d'un texte qui
  dépasse ; rien quand aucun jeu ne tourne.
- « Non installés » reste utilisable dans la barre réduite (icône, violette quand
  l'option est active).

## [1.0.9] — 2026-12-22 · Plus de place

### Ajouté

- **Barre de gauche réduite** : le bouton « à droite du logo la réduit à ses
  icônes (» pour l'agrandir) ; le choix est gardé.
- **Redémarrage complet** : Maj+F5, ou Maj+clic sur ↻, relance l'application
  (utile en cas de souci d'affichage).

### Corrigé

- Démarrée dans la zone de notification, la fenêtre s'ouvrait en haut à gauche
  de l'écran au premier affichage : elle s'ouvre maintenant au centre.

## [1.0.8] — 2026-12-17 · Sa place

### Corrigé

- Après une partie (ou depuis la zone de notification), la fenêtre revient
  **sur l'écran et à la place où elle était**, et non plus sous le curseur.

## [1.0.7] — 2026-12-17 · Arguments

### Ajouté

- **Arguments de lancement pour les jeux Steam** : menu ⋯ › modifier, champ
  « arguments ». Steam les transmet au jeu (`steam -applaunch`). Le champ
  n'apparaît que pour les launchers qui savent transmettre des arguments.

## [1.0.6] — 2026-12-17 · Linux

### Corrigé

- **Linux : les intégrations Windows** (Epic Games, Battle.net, Riot Games, GOG
  Galaxy, EA app, Ubisoft Connect, Xbox) n'apparaissent plus. Sous Linux :
  Steam, Heroic, itch.io, MultiMC / Prism et Lutris.
- **Accueil** : les intégrations restent exactement comme cochées. Avant, une
  intégration jamais touchée devenait active une fois l'accueil terminé.
- **Linux : détection des jeux Steam**. Un jeu installé dans un dossier vu par
  un lien (`~/.steam/steam`, le cas habituel) n'était pas reconnu ; du coup, la
  fermeture automatique du launcher ne se déclenchait pas non plus.
- **Linux : fermeture automatique des launchers** : Steam est fermé avec
  `steam -shutdown` ; Heroic, itch.io et Lutris peuvent maintenant être fermés ;
  MultiMC / Prism sont reconnus sous leurs noms Linux.
- Lutris (un programme Python) est reconnu quand il tourne.

## [1.0.5] — 2026-12-17 · Battle.net

### Corrigé

- **Battle.net** ouvrait parfois seulement le launcher (la page du jeu) sans
  lancer le jeu. LaunchMe vérifie maintenant que le jeu démarre vraiment, et
  renvoie la demande à Battle.net si ce n'est pas le cas (3 essais au plus).

## [1.0.4] — 2026-12-17 · Bureau rangé

### Corrigé

- Les mises à jour ne remettent plus l'**icône sur le bureau** si tu l'avais
  supprimée. Elle est seulement mise à jour si elle est encore là ; à une
  installation normale, la case de l'installeur décide, comme avant.

### Modifié

- Publication des versions plus rapide (cache de compilation), et le script de
  l'installeur est vérifié à chaque modification, avant la publication.

## [1.0.3] — 2026-12-17 · Au premier plan

### Corrigé

- À la fin d'une partie, LaunchMe revient **vraiment devant** : il attend que
  le launcher (Steam…) ait réaffiché sa fenêtre, puis passe par-dessus. Il ne
  reste pas bloqué au-dessus des autres fenêtres ensuite.

## [1.0.2] — 2026-12-17 · Tout pareil

### Modifié

- **Glisser-déposer** : une ligne (vue ou source) se déplace comme un titre de
  section. L'encadré est gris tant que la place ne change pas, puis violet avec
  « déposer ici ».
- **Même élément, même visuel**, partout dans l'appli :
  - un seul interrupteur (paramètres, accueil, « non installés ») ;
  - un seul style de bouton secondaire et un seul survol des boutons violets
    (sous les cartes, dans les paramètres, dans les fenêtres) ;
  - un seul champ de saisie (clés, adresse d'image, code couleur), qui
    s'allume au clic partout, y compris dans l'accueil ;
  - une seule pastille de couleur (accent, sources, vues) ;
  - une seule entrée de menu : le menu ☰ et le tri ont le même style que les
    menus clic droit ; « quitter » est en rouge comme « retirer » ;
  - un seul fond assombri derrière les fenêtres.
- « Tout remettre en automatique » demande confirmation dans une fenêtre, comme
  la suppression d'une source (au lieu d'un second clic).
- Le bouton « ok » du sélecteur de couleur est un vrai bouton, comme
  « enregistrer ».

### Corrigé

- Une vue vide (par exemple « récents ») n'affiche plus « Ta bibliothèque est
  vide » : elle dit « Rien dans cette vue » et ne propose plus d'ajouter un jeu.
- Le message de suppression d'une source parlait encore de « ajoutés à la
  main » : il dit « sans source ».

## [1.0.1] — 2026-12-17 · Bien en main

### Ajouté

- **Glisser une section** (« bibliothèque » / « sources ») : un encadré suit la
  souris et passe à la couleur d'accent quand le relâcher échangera les
  sections.

### Modifié

- **Glisser une vue ou une source** : les autres lignes s'écartent pour lui
  faire de la place, et la ligne déplacée reste bien au-dessus (plus de textes
  superposés). Le déplacement reste dans sa section.
- La plaque derrière les logos a le **même style que le bouton « jouer »**
  (même violet, mêmes coins).

### Corrigé

- **Plantage** en désactivant une intégration (par exemple Epic Games) pendant
  que sa vue était ouverte.
- Glisser-déposer : relâcher le bouton hors de la fenêtre (ou la quitter) ne
  laisse plus un titre ou une ligne décalés dans la barre de gauche.

## [1.0.0] — 2026-12-16 · Première version

Première version officielle de LaunchMe : bibliothèque de jeux et de logiciels
pour Windows et Linux, intégrations (Steam, Epic Games, Battle.net, Riot Games,
GOG, EA app, Ubisoft Connect, Xbox, Heroic, itch.io, MultiMC / Prism, Lutris),
suivi du temps de jeu, images automatiques (avec SteamGridDB en option),
favoris, barre de gauche sur mesure, thèmes clair et sombre.

### Modifié

- La plaque derrière les logos prend la **couleur d'accent**, à 60 %, avec le
  même cadre que « activité ».

## [1.0.0-beta.2] — 2026-12-16 · Bien posé

### Modifié

- **Logos** : le halo est remplacé par une plaque gris moyen, la même pour tous
  les jeux, dans le style des blocs de l'appli. Un logo sombre, clair ou mixte
  (comme celui de Counter-Strike 2) y reste lisible.
- Le bouton **« installer »** n'affiche plus que son icône sous les cartes et
  dans la liste : il garde la taille de « jouer » et ne décale plus rien. Le
  texte reste dans la zone « sélection ».

### Corrigé

- La fenêtre s'ouvre **au milieu de l'écran**.
- Les boutons sous une carte survolée sont **alignés** sur ses bords (la carte
  grossit au survol, la rangée de boutons aussi).

## [1.0.0-beta.1] — 2026-12-16 · Clair et net

### Ajouté

- **Thème clair**, avec le réglage Paramètres › Apparence › Thème :
  système, clair ou sombre. « système » suit le réglage de Windows ou du bureau
  Linux.
- **Couleur libre** partout où une couleur se choisit (accent du thème,
  sources, vues) : pastille arc-en-ciel, sélecteur de teinte et de luminosité,
  code hexadécimal.
- Paramètres › Images › **« tout remettre en automatique »** : jaquettes,
  icônes, fonds et logos de toute la bibliothèque repris d'un coup, y compris
  ceux choisis à la main (un second clic confirme).
- **Logos toujours lisibles** : un halo doux suit la forme d'un logo sombre (ou
  clair en thème clair) quand il se confond avec le fond.

### Modifié

- Au démarrage, LaunchMe s'ouvre sur la **vue la plus haute** de la barre de
  gauche (par exemple « favoris » si tu l'as mise en premier).
- Les paramètres se rouvrent toujours sur « général ».
- La ligne sélectionnée prend la couleur d'accent.
- **Pendant une partie**, la zone « sélection » reste sur le jeu lancé, quoi
  qu'il arrive : ni le survol, ni un clic, ni un changement de vue ne la
  changent. Elle redevient normale à la fin de la partie.

### Corrigé

- « Style des jaquettes » ne déborde plus : le choix a sa propre ligne.
- Le bouton « installer » n'est plus à l'étroit : il s'élargit selon son texte.
- Panneau « en cours » : la jaquette s'affiche dans un cadre vertical, et une
  icône seule dans un cadre carré (elle n'est plus étirée en format jaquette).

## [0.9.0-alpha.1] — 2026-12-16 · Barre sur mesure

### Ajouté

- **Glisser-déposer dans la barre de gauche** : les vues (« tous », « récents »,
  « favoris ») se réordonnent comme les sources, et les sections aussi : glisse
  le titre « bibliothèque » ou « sources » pour mettre les sources au-dessus.
- **Clic droit sur une vue ou une source** : un menu propose « personnaliser… »
  (nom, couleur, icône), « paramètres de l'intégration » pour un launcher, et
  « masquer » pour une vue.
- **Couleur des launchers** : le logo d'une intégration peut prendre une couleur
  (et un autre nom), le cercle « × » rend la couleur d'origine.
- Paramètres › Apparence › **Barre de gauche** : réafficher une vue masquée,
  sources au-dessus, et « réinitialiser ».
- Fenêtre d'apparence : bouton **« tout automatique »**, qui reprend d'un coup la
  jaquette, l'icône, le fond et le logo automatiques.

### Modifié

- « sans source » a un logo gris, comme les launchers (couleur au choix).
- Accueil : une carte de launcher n'est en blanc que si elle est cochée.

## [0.8.0-alpha.1] — 2026-12-16 · Images et favoris

### Ajouté

- **SteamGridDB** : nouvelle section Paramètres › Images (et champ dans
  l'accueil) pour enregistrer ta clé gratuite, rangée dans le trousseau du
  système. Jaquettes, fonds, logos et icônes y sont pris automatiquement ;
  réglages comme dans PlayNow : priorité ou simple complément, types d'images,
  style des jaquettes, images humoristiques ou pour adultes, et choix launcher
  par launcher.
- **Logos** : le logo du jeu remplace son titre dans la zone « sélection »
  (Steam, Epic, SteamGridDB) ; nouvel onglet « logo » dans la fenêtre
  d'apparence.
- **Icône du programme** utilisée par défaut quand aucune autre n'est trouvée
  (League of Legends a enfin la sienne).
- **Favoris** : clic droit › « ajouter aux favoris », une vue « favoris » dans
  la barre de gauche et une petite étoile sur les cartes.
- **Porofessor** : nouvelle option « Fermer aussi Overwolf à la fin ».
- **Barre de chargement** pendant la lecture des launchers et la recherche des
  images (barre d'état et accueil).

### Modifié

- Au premier démarrage, **aucune intégration n'est cochée** : l'accueil montre
  ce qui est trouvé (« trouvé · 3 jeux ») et tu choisis.
- La source des éléments ajoutés à la main s'appelle **« sans source »** et se
  personnalise (clic droit) : nom, couleur et icône.
- Le fil d'Ariane en haut indique la vue affichée (favoris, une source…) au
  lieu de toujours « tous ».
- Lecture des launchers en une seule transaction, fermetures en arrière-plan :
  l'interface ne se fige plus pendant ces opérations.

### Corrigé

- La fermeture de Porofessor laissait parfois des processus ouverts : ils sont
  maintenant fermés avec leurs sous-processus (arrêt forcé après 5 s).

## [0.7.0-alpha.1] — 2026-12-16 · Tous les launchers

### Ajouté

- **Page d'accueil** plein écran au premier démarrage : langue, launchers
  trouvés sur le PC (à cocher), réglages utiles. Elle se rouvre depuis
  Paramètres › Général › « relancer l'accueil » sans toucher à tes jeux.
- **GOG** (Windows) : jeux installés par GOG Galaxy ou ses installateurs, lancés
  directement.
- **EA app** (Windows) : jeux installés, application EA écartée.
- **Ubisoft Connect** (Windows) : jeux installés, lancement par Ubisoft Connect.
- **Xbox / Microsoft Store** (Windows) : jeux PC Xbox et Game Pass (les
  applications sont écartées), jaquettes de la boutique Microsoft.
- **Heroic** (Linux et Windows) : jeux Epic, GOG et Amazon installés par Heroic,
  avec leurs jaquettes.
- **Lutris** (Linux) : jeux de sa bibliothèque, avec jaquettes et icônes (les
  jeux Steam de Lutris sont laissés à l'intégration Steam).
- **itch.io** : jeux installés par l'application itch, avec leurs jaquettes.
- **MultiMC / Prism Launcher** : une carte par instance Minecraft, avec son
  icône ; comme dans Playnite, on indique l'emplacement du launcher dans
  Paramètres › Intégrations › MultiMC / Prism (ou dans l'accueil).
- **F5** cherche aussi une nouvelle version de LaunchMe.
- **Fermeture du launcher** : une bande bien visible en bas de la fenêtre
  (« Steam se ferme dans 8 s ») avec « fermer maintenant » et « annuler » ;
  mêmes boutons dans « en cours ».
- Sans jaquette, l'icône du jeu ou du logiciel s'affiche au centre de la carte.

### Modifié

- **Mémoire** : les cartes utilisent des vignettes légères, seules les cartes
  visibles (et un peu autour) gardent leur image, et le fond n'est chargé que
  pour le jeu affiché. Une grosse bibliothèque consomme beaucoup moins.
- **Survol sans trou** : entre deux cartes, la souris est toujours sur l'une
  d'elles ; plus d'apparition-disparition en passant de l'une à l'autre.
- **Pendant une partie**, le bandeau « sélection » reste sur le jeu lancé ; il
  ne change que si tu cliques sur une autre carte.
- Les images introuvables ne sont plus recherchées à chaque démarrage
  (« vider et rechercher » relance la recherche).

## [0.6.0-alpha.1] — 2026-12-16 · Epic, Battle.net et Riot

### Ajouté

- **Epic Games** : ancien et nouveau launcher, jeux installés (extensions et
  outils écartés), lancement par Epic, jaquettes et fonds du catalogue d'Epic,
  icône du jeu ; jeux possédés non installés (nouveau launcher).
- **Battle.net** : jeux Blizzard et Activision ; l'application Battle.net
  n'est plus prise pour un jeu ; lancement fiable **même Battle.net fermé**
  (LaunchMe l'ouvre, attend qu'il soit prêt, puis lance le jeu).
- **Riot Games** : League of Legends, VALORANT, Legends of Runeterra…
  Réglage **Porofessor** : le démarrer avec mes parties, au choix avec League
  of Legends et/ou TFT (jamais avec VALORANT), et le fermer à la fin (version
  autonome). Trouvé tout seul : version autonome, Overwolf ou raccourci.
- **Steam : jeux possédés non installés**, grâce à une clé API Steam gratuite
  (bouton « créer ma clé ») rangée dans le trousseau du système ; jamais de
  mot de passe. Ils sont grisés avec un bouton **« installer »** qui ouvre leur
  page dans la bibliothèque Steam. Même chose pour Epic.
- Interrupteur **« non installés »** dans la barre de gauche (toutes
  intégrations confondues).
- **Masquer** un jeu ou un logiciel (menu ⋯) ; ils se retrouvent dans
  **« masqués »**, d'où on les réaffiche. Un jeu Steam masqué ne revient pas.
- **Jeu ou logiciel** : la catégorie se change dans « modifier », y compris
  pour un logiciel acheté sur Steam (il reste lancé par Steam).
- Bouton dans la barre du haut pour afficher ou masquer le bandeau « sélection ».
- Pendant une partie, les boutons « jouer » (carte, ligne, bandeau) deviennent
  **« en cours »**, et la carte porte une pastille verte, comme sur Steam.

### Modifié

- **Survol instantané** : la carte s'ouvre dès l'arrivée de la souris, une
  seule à la fois ; passer d'une carte à l'autre est fluide.
- La recherche Google Images d'une jaquette utilise « nom cover ».
- Un jeu d'une intégration qui disparaît est annoncé « désinstallé ».

## [0.5.0-alpha.1] — 2026-12-16 · Steam et images

### Ajouté

- **Intégration Steam** (Windows et Linux, y compris Flatpak et Snap) : tous
  les disques de jeux Steam sont trouvés, les jeux installés apparaissent dans
  une source « Steam ». Proton, les environnements d'exécution, les serveurs
  dédiés et les bandes-son sont écartés. Un jeu désinstallé reste grisé, avec
  son temps de jeu. Lancement par Steam, suivi du temps de jeu (y compris sous
  Proton).
- **Paramètres › Intégrations** : une carte par launcher (état, nombre de jeux,
  interrupteur pour l'activer ou le désactiver) et une page de réglages par
  intégration. **Clic droit sur la source** dans la barre de gauche : mêmes
  réglages. Les prochains launchers sont affichés « bientôt ».
- **Paramètres › Fermeture auto** : cocher les launchers à fermer après une
  partie, délai (10 s par défaut, compte à rebours annulable dans « en cours »),
  ne pas fermer un launcher déjà ouvert avant le jeu, le laisser ouvert après
  une session courte (1 min par défaut, réglable). Jamais de fermeture si un
  autre jeu du launcher tourne encore.
- **Images automatiques**, sans compte : jaquettes, icônes et fonds pris dans
  le cache de Steam puis sur la boutique Steam publique ; pour les autres jeux,
  recherche par nom (seulement si le nom correspond exactement). Le fond du jeu
  s'affiche dans la zone « sélection ».
- **Fenêtre « apparence »** (bouton image au survol, ou menu ⋯) : jaquette,
  icône ou fond ; propositions automatiques ; **« chercher sur Google Images »**
  (recherche déjà remplie dans ton navigateur, puis « copier l'image » et
  ctrl v, ou glisser l'image) ; fichier ; adresse d'image ; revenir à
  l'automatique ; aucune image.
- **Recadrage** : cadre au bon format avec grille des tiers, image déplaçable,
  zoom à la molette ou au curseur, modes « remplir » et « ajuster + bords
  flous ». L'original est gardé ; une image choisie à la main n'est jamais
  remplacée.
- Paramètres › Données : images automatiques, recherche par nom, « vider et
  rechercher ».

### Modifié

- « Modifier » sur un jeu Steam ne change que son nom (le reste est géré par Steam).
- Le suivi attend le jeu jusqu'à 3 minutes après le lancement (launcher à
  démarrer, mise à jour) ; un jeu jamais vu ne compte pas de session.

## [0.4.0-alpha.1] — 2026-12-16 · Paramètres

### Ajouté

- **Fenêtre Paramètres** (menu ☰ ou `ctrl ,`), enregistrée au fur et à mesure :
  - *Général* : démarrer avec le système (et ouvrir en fenêtre, réduit ou
    dans la zone de notification), relire les dossiers au démarrage, action
    du bouton ✕, langue (auto / français / english, appliquée tout de suite),
    mises à jour au démarrage, versions préliminaires, « vérifier maintenant ».
  - *Jeux et lancement* : LaunchMe reste ouvert, se réduit ou se cache pendant
    une partie ; retour au premier plan à la fin ; lancer d'un simple clic ;
    seuil des sessions courtes (jamais, 30 s, 1, 2 ou 5 min).
  - *Apparence* : couleur d'accent (6 choix), zone « sélection » et graphique
    d'activité masquables, animations réduites.
  - *Données* : dossier des données, sauvegarde automatique quotidienne de la
    bibliothèque (5 copies gardées) et sauvegarde à la demande.
  - *Raccourcis* et *À propos* (version, liens, licence et crédits).
- **Icône dans la zone de notification** : clic pour afficher ou cacher la
  fenêtre, clic droit pour relancer un jeu récent ou quitter. Sous Linux, il
  faut un bureau qui la gère (KDE, XFCE, Cinnamon… ; GNOME avec l'extension
  AppIndicator) ; sinon l'option est grisée et LaunchMe ne se cache jamais.
- **Tri de la bibliothèque** : nom, temps de jeu, dernière partie ou ajout
  récent (bouton en haut, ou clic sur les titres de colonnes de la liste).
  Le choix est retenu.
- **Une seule fenêtre** : relancer LaunchMe alors qu'il est déjà ouvert (ou
  caché) ramène simplement sa fenêtre.

### Modifié

- Survol des cartes plus réactif (délai réduit).
- La carte reste ouverte tant que son menu ⋯ est affiché.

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
