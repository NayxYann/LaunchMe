# LaunchMe — cahier des charges

> Document de référence du projet. Il rassemble toutes les décisions prises.
> Toute évolution du comportement de l'application doit d'abord être reportée ici.

Maquette de référence (canvas de design) : écrans Bibliothèque (3 affichages),
Nouvelle source, Apparence (automatique / web / recadrage), Paramètres
(général, jeux et lancement, intégrations, apparence, images et données,
raccourcis, à propos), Intégration Steam, Intégration Riot + Porofessor.

---

## 1. Vision

LaunchMe est un **lanceur général pour Windows et Linux** : il réunit au même
endroit les **jeux** et les **logiciels**, dans l'esprit de Playnite mais en plus
simple. Il succède à PlayNow (même auteur), dont il reprend les connaissances
(détection des launchers, pièges connus) mais **pas le code**.

Pourquoi repartir de zéro : architecture plus propre (cœur séparé des
intégrations), nouvelle interface, encore plus simple.

## 2. Choix techniques

| Sujet | Décision |
|---|---|
| Langage | Rust (édition 2024) |
| Interface | Slint |
| Plateformes | Windows 10/11, Linux (X11 et Wayland) |
| Données | SQLite (crate `rusqlite`, SQLite embarqué) |
| Secrets (clés API) | trousseau du système (crate `keyring`) |
| Langues | français et anglais dès la V1 (traductions Slint embarquées, `@tr`) |
| Police | JetBrains Mono embarquée (OFL) |
| Distribution | installeur Windows (Inno Setup), AppImage Linux |
| Signature Windows | non pour l'instant (avertissement SmartScreen accepté) |
| Licence | GPL-3.0-or-later, dépôt public |
| Mises à jour | Releases GitHub, bandeau « nouvelle version » + installation en un clic |

Structure du code :

- `crates/launchme-core` : tout ce qui ne dépend pas de l'interface (modèle,
  base de données, intégrations, lancement et suivi, images, mises à jour).
  Testable sans fenêtre.
- `crates/launchme` : l'application (fenêtre Slint, traductions, liaison avec le cœur).

## 3. Interface

### 3.1 Style

- Esprit « terminal » inspiré de system24, mais propre à LaunchMe : police à
  chasse fixe, **panneaux encadrés avec leur nom posé sur la bordure**
  (`launchme`, `barre`, `sélection`, `jeux`, `en cours`…).
- Thème sombre, une seule **couleur d'accent** (lavande par défaut, réglable).
- Visuels (jaquettes) au premier plan. Pas d'emoji ; icônes au trait.

### 3.2 Disposition de la bibliothèque

- **Barre de gauche** : logo ; bascule **jeux / logiciels** ; *bibliothèque*
  (tous, récents) ; *sources* (une entrée par source avec son icône et son
  nombre d'éléments) ; en bas, « + ajouter un jeu » et « nouvelle source »
  (même style). Le logo, et « LAUNCHME » dans la barre d'état, ouvrent la
  page GitHub du projet.
  Les sources se **réordonnent par glisser-déposer** dans cette barre (même ordre
  que les cartes de Paramètres › Intégrations, synchronisé dans les deux sens).
  **Barre réduite** (bouton « / » à droite du logo, mémorisé) : c'est la même
  barre, dont la partie droite se rabat ; les icônes ne bougent pas, les textes
  s'effacent, les titres de section deviennent des traits, le sélecteur
  jeux / logiciels passe à la verticale. Une **seule valeur animée** (0 réduite,
  1 dépliée, 300 ms) pilote tout : largeur, hauteurs, positions, fondus, et la
  grille des cartes (calculée aux deux bouts, chaque carte glisse de l'une à
  l'autre ; celles qui changent de ligne font un L : à l'horizontale sur la
  ligne du bas, puis à la verticale — l'inverse au dépliage — en passant
  derrière les cartes croisées). Le
  contenu est posé à sa largeur dépliée et rogné, jamais réorganisé en route.
  Pas d'animation au démarrage (état mémorisé).
- **Panneau « en cours »** sous la barre de gauche : jeu lancé, source, chrono
  de session, bouton « arrêter le suivi ». Affiché seulement quand un jeu
  tourne (ou pendant le compte à rebours de fermeture) : il monte et apparaît
  en fondu (300 ms), et repart de même en gardant son contenu jusqu'au bout,
  déplié comme réduit. Barre réduite : il ne garde qu'un
  carré (icône du jeu, pastille verte « en jeu », 14 px de marge), qui
  s'agrandit en jaquette au dépliage, ou le compte à rebours de fermeture, et
  disparaît s'il n'y a rien. Un clic sur le jeu en cours réduit ou déplie la
  barre, comme le bouton du haut. Aucune animation continue (pas de point qui
  pulse) : la fenêtre ne se redessine pas au repos.
- **Zone « sélection »** : quand le jeu affiché change, les infos glissent et
  apparaissent en fondu (220 ms). Masquée ou affichée (bouton de la barre du
  haut), elle se ferme ou s'ouvre en rideau (300 ms), la bibliothèque suit.
  Les jaquettes n'animent que leur survol : leur taille suit la barre de
  gauche sans retard.
- **Barre du haut** : fil d'Ariane (`jeux › tous`), recherche (ctrl f), tri,
  choix de l'affichage (grandes jaquettes / petites jaquettes / liste),
  **actualiser (F5)**, **menu burger** (paramètres, ajouter un jeu, gérer les
  sources, à propos, quitter).
- **Zone « sélection »** : le jeu survolé en grand (jaquette, source, cadenas
  « source fixe » s'il y a lieu, temps, dernière partie, nombre de sessions,
  bouton ▶ JOUER, modifier, dossier) et l'activité des 14 derniers jours.
  Garde le dernier jeu survolé. Masquable dans les paramètres.
- **Barre d'état** en bas : jeu en cours, nouveaux éléments détectés, état des
  launchers (avec leurs logos), nombre de jeux / logiciels, version.

### 3.3 Trois affichages

| | Grandes jaquettes | Petites jaquettes | Liste |
|---|---|---|---|
| Disposition | grille ~7 colonnes | grille ~10 colonnes | lignes : icône, nom, source, temps de jeu, dernière partie |
| Survol | la carte grossit (~5 %) et monte, boutons **▶ jouer · apparence · ⋯** dessous | idem, boutons **▶ · ⋯** (apparence dans ⋯) | la ligne s'éclaire (barre d'accent), boutons **▶ jouer · apparence · ⋯** en fin de ligne |
| Lancer | double-clic sur la jaquette, ou ▶ | idem | **double-clic n'importe où sur la ligne**, ou ▶ |

Règles communes :
- Un **simple clic ne lance jamais** (option « lancer d'un simple clic », désactivée par défaut).
- Délai d'environ **150 ms** avant d'ouvrir une carte au survol (évite le clignotement).
- Clavier : Tab / flèches pour se déplacer, **Entrée** pour lancer, Échap pour désélectionner.
- Pendant le lancement : la jaquette (ou la ligne) affiche « ▶ lancement… via <source> ».
- Menu **⋯** : ouvrir le dossier, modifier, programmes associés, déplacer vers une source (jeux sans cadenas), retirer.
- Clic droit sur un jeu : même menu, plus « apparence ».
- En liste, clic sur un en-tête de colonne = tri.

### 3.4 Indications

- **Cadenas** sur les jeux dont la source est fixe (launchers, dossiers surveillés) :
  ils ne peuvent pas être déplacés dans une source personnalisée. Étiquette
  « source fixe » dans la zone sélection ; « ⇄ déplaçable » pour les autres.
- Logos des launchers : icônes blanches monochromes (dossier `assets/icons/sources`,
  crédits et licences dans `CREDITS.md`), recolorées par Slint (`colorize`).

## 4. Éléments, espaces et sources

- Un seul type d'**élément** dans le cœur, avec un champ **espace** (jeu ou
  logiciel) et un **style d'affichage** (jaquette ou tuile icône). Lancement,
  suivi et temps d'utilisation sont communs aux deux espaces.
- **Espace Logiciels** : mêmes vues ; ajout manuel uniquement (exécutable ou
  glisser-déposer) ; temps d'utilisation suivi comme pour les jeux.
- **Sources** :
  - *Intégrations* (Steam, Epic…) — espace Jeux, source fixe.
  - *Ajoutés à la main* — une par espace.
  - *Sources personnalisées* — nom, couleur, **icône** (banque intégrée d'icônes
    blanches au trait type Lucide, ou import SVG/PNG passé en blanc), espace
    choisi à la création (non modifiable ensuite), **dossier surveillé optionnel**.
    Modifiables ensuite (clic droit › modifier, même fenêtre pré-remplie).
- **Dossier surveillé** : chaque sous-dossier devient un élément ; exécutable
  principal = celui qui porte le nom du dossier, sinon le plus gros ; installeurs,
  désinstalleurs et outils écartés ; relu au démarrage et avec F5 ; ajout direct
  (compté dans « nouveaux éléments détectés »).
- **Jamais de suppression automatique** : un élément disparu est marqué
  **introuvable** (temps de jeu et images conservés) ; un bouton permet le ménage.
- Déplacer un élément : seulement les éléments ajoutés à la main, vers une source
  personnalisée sans dossier (ou retour vers « ajoutés à la main »).

## 5. Lancement et suivi

- Lancement via le plan donné par l'intégration (URI ou exécutable + arguments
  + dossier de travail), puis repérage du processus du jeu.
- Suivi du temps : total, dernière partie, nombre de sessions, historique des sessions.
- Sessions courtes ignorées (seuil réglable, 1 min par défaut).
- Attente maximale du jeu réglable (3 min par défaut) : au-delà, le suivi s'arrête.
- **Programmes associés** : démarrés avec le jeu (sauf s'ils tournent déjà),
  fermés à la fin si demandé ; jamais confondus avec le jeu.
- **Fermeture du launcher** après la partie (avec délai et compte à rebours
  annulable) ; jamais si un autre jeu de ce launcher tourne encore.
- Comportement de LaunchMe au lancement d'un jeu : rester / réduire /
  zone de notification / fermer ; à la fin : revenir au premier plan ou rien.

## 6. Intégrations

### 6.1 Principe

Chaque intégration est un module qui implémente un contrat commun (*trait*) :
détection, recherche des jeux installés, plan de lancement, et des capacités
**optionnelles** (jeux possédés non installés, installation, processus du
launcher pour la fermeture auto, compagnons, réglages déclarés). L'interface
s'adapte aux capacités ; les réglages sont **déclarés** et la page est générée.

### 6.2 Règles

- Un thread par intégration, avec délai maximum ; une intégration en échec ne
  bloque pas les autres (message dans la barre d'état).
- Clé stable par jeu : `intégration + identifiant externe`.
- **Jamais de mot de passe** demandé : uniquement des sources locales ou
  publiques, et des clés API gratuites (rangées dans le trousseau).
- Réglages globaux = valeurs par défaut, remplaçables par intégration
  (ex. fermeture du launcher : global / oui / non).

### 6.3 Jeux possédés non installés

- Steam : identifiant lu localement (`loginusers.vdf`) + clé API Steam gratuite
  (bouton « créer ma clé »). Epic : catalogue en cache. GOG : base locale Galaxy.
- Affichés en grisé ; ▶ jouer devient **⤓ installer** (ouvre le launcher sur
  l'installation). Interrupteur « non installés » dans la barre de gauche.

### 6.4 Compagnons

Une intégration peut proposer un **préréglage de programme associé**.
Exemple : Riot → **Porofessor** (version autonome, Overwolf ou raccourci ;
jeux cochés : League of Legends et TFT par défaut, VALORANT non compatible ;
fermeture à la fin seulement pour la version autonome). Le préréglage alimente
le même mécanisme que les programmes associés manuels.

### 6.5 Interface

- Paramètres › Intégrations : grille de cartes (icône, état coloré, nombre de
  jeux, interrupteur, badge « + compagnon »), **glisser pour réordonner**,
  « tout relire (F5) ».
- Page d'une intégration : jeux trouvés, lancement, options propres.
- Clic droit sur une source dans la barre de gauche → réglages de l'intégration.
- Premier démarrage : écran listant les launchers détectés, on coche ceux à activer.

### 6.6 Ordre de réalisation

1. V1 : contrat + actualisation, **Steam** (installés), ajout manuel, dossiers surveillés.
2. V1.x : Epic, GOG / Heroic, Lutris, puis Battle.net, EA, Ubisoft, Xbox, Rockstar, itch.io, Minecraft (MultiMC / Prism).
3. Ensuite : jeux possédés non installés, Riot + Porofessor.

## 7. Images (jaquettes, icônes, fonds)

### 7.1 Attribution automatique (sans compte)

Ordre de recherche :
1. Cache local Steam (`appcache/librarycache`), CDN Steam (`library_600x900_2x.jpg`,
   `header.jpg`, `library_hero.jpg`), API boutique Steam (`IStoreBrowseService`) pour l'icône.
2. Epic (`keyImages` du cache local), GOG (`api.gog.com/v2/games/<id>`), catalogue Microsoft Store.
3. Icône de l'exécutable (`pelite`), fichiers `.desktop` sous Linux.
4. **Recherche par nom dans la boutique Steam** (`storesearch`, sans clé) pour les jeux d'autres sources.
5. Image **générée** (couleur + initiales).
6. SteamGridDB si une clé est enregistrée (voir décisions de la v0.8).

Images mises en cache (original + version recadrée + vignette), téléchargées en
arrière-plan avec délai maximum. Cache vidable dans les paramètres.

### 7.2 Fenêtre « Apparence »

- Ouverte depuis le bouton d'image au survol, le menu ⋯, ou un clic droit.
- Onglets **jaquette** (2:3), **icône** (carré), **fond** (16:9).
- Modes : **automatique** (propositions des boutiques publiques et de l'exécutable),
  **web**, **fichier / coller** (glisser, ctrl v, lien), **générer**, **SteamGridDB** (si clé).
- **Web** (choix validé) : bouton « chercher sur Google Images » qui ouvre le
  navigateur de l'utilisateur avec la recherche pré-remplie (« <nom> cover art /
  icon png / wallpaper ») ; l'image revient par « copier l'image » + ctrl v,
  glisser-déposer, ou son adresse. (L'API officielle de recherche Google n'est
  plus ouverte aux nouveaux projets et disparaît le 1er janvier 2027 ; aspirer
  les pages de Google serait fragile et contraire à leurs conditions.)
- **Recadrage** dès que le format ne correspond pas : cadre fixe au bon format
  avec grille des tiers, image déplaçable et zoomable (molette, curseurs),
  modes **remplir** ou **ajuster + bords flous**. L'image recadrée est enregistrée,
  l'original conservé.
- Aperçu en direct (jaquette + ligne de liste), bouton « revenir à l'automatique ».
- Un choix manuel n'est **jamais** remplacé par une actualisation.

## 8. Paramètres

Accès : menu burger › paramètres (ctrl ,). Enregistrement immédiat, pas de bouton « valider ».
Recherche dans les réglages en haut de la page.

**Réinitialiser** (avec confirmation) : « réinitialiser l'onglet » pour chaque
onglet qui a des réglages (général, jeux et lancement, fermeture auto,
apparence — barre de gauche comprise —, images, données) et « tout
réinitialiser ». On oublie les valeurs enregistrées, qui reprennent leur valeur
par défaut. Jamais touchés : la bibliothèque (jeux, sources, temps de jeu), les
intégrations, les clés (trousseau) et le démarrage avec le système.

**Désinstaller** (« à propos », en bas, avec confirmation) : « désinstaller,
garder mes réglages » ou « tout supprimer ». Les deux retirent le démarrage
avec le système. Windows : lance le désinstalleur de l'installeur (`/SILENT`,
la confirmation est déjà donnée) ; pour tout supprimer, LaunchMe pose d'abord
le repère `desinstallation-complete` dans son dossier de données, et le
désinstalleur supprime ce dossier à la fin (sans repère, désinstallation
depuis Windows comprise, les données restent). Linux (AppImage) : un script
attend la fermeture, supprime l'AppImage, et le dossier des données pour tout
supprimer. Tout supprimer efface aussi les clés du trousseau. Indisponible
(et expliqué) hors installeur / AppImage ; jamais en mode démo.

**Animations** : la case « réduire les animations » s'ajoute aux réglages du
système (sous Windows, « effets d'animation » les coupe aussi) ; on respecte ce
choix du système, c'est voulu.

- **Général** — démarrage : lancer avec le système ; au démarrage avec le
  système, ouvrir (normale / réduite / zone de notification ; un lancement à la
  main ouvre toujours la fenêtre) ; actualiser les sources au démarrage.
  Fenêtre : clic sur ✕ (quitter / réduire en notification) ; icône de notification
  (clic : afficher/cacher ; clic droit : jeux récents, quitter) ; retenir taille et
  position ; une seule instance (relancer ramène la fenêtre). Langue (auto /
  français / english, appliquée sans redémarrer) ; chercher les mises à jour,
  versions préliminaires. ✕ quitte par défaut ; « cacher » n'est proposé que si
  une zone de notification existe (Linux : StatusNotifierItem).
- **Jeux et lancement** — comportement au lancement et à la fin ; simple clic ;
  suivi du temps et seuil des sessions courtes ; fermeture du launcher + délai ;
  attente maximale ; programmes associés fermés à la fin par défaut.
- **Intégrations** — voir §6.5.
- **Fermeture auto** — launchers à fermer (cases, décochées par défaut) ; délai
  (aussitôt, 5, **10**, 20, 30 s, 1 min) avec compte à rebours annulable ; ne pas
  fermer un launcher ouvert avant le jeu (oui par défaut) ; le laisser ouvert
  après une session courte (oui, moins de **1 min** par défaut : 30 s, 1, 2, 5 min).
- Tri de la bibliothèque : nom, temps de jeu, dernière partie, ajout récent
  (retenu).
- **Apparence** — accent ; arrondi des coins ; taille des jaquettes ; nom sous les
  jaquettes ; zone sélection, graphique, barre d'état, étiquettes des cadres ;
  réduire les animations.
- **Images et données** — clé SteamGridDB, remplacement automatique, cache ;
  dossier des données ; sauvegarde automatique de la base (une copie par jour
  au démarrage dans `sauvegardes/`, 5 copies) ;
  export / import ; journal.
- **Raccourcis** — ctrl f, Entrée, flèches, Échap, F5, ctrl tab (jeux/logiciels), ctrl ,.
- **À propos** — version, mise à jour, licences et crédits.

## 9. Mises à jour

- Source : **Releases GitHub** du dépôt `NayxYann/LaunchMe`.
- Vérification discrète au démarrage (si activée) ; versions préliminaires
  proposées seulement si la version installée en est une (ou option future « canal bêta »).
- **Bandeau** « vX.Y.Z disponible » avec notes de version, boutons
  **installer et redémarrer** / plus tard.
- Téléchargement de l'asset de la plateforme, **vérification SHA-256** (fichier
  `SHA256SUMS.txt` de la release), puis :
  - Windows : lancement de l'installeur en mode silencieux, qui relance LaunchMe ;
  - Linux (AppImage) : remplacement atomique du fichier AppImage puis relance ;
  - autre cas (exécution hors paquet) : ouverture de la page de la release.
- Jamais d'installation sans accord.

## 10. Données

- Emplacement : `%APPDATA%\LaunchMe` (Windows), `~/.local/share/launchme` (Linux).
- Base SQLite versionnée (`PRAGMA user_version` + migrations).
- Copie de sauvegarde avant chaque migration ; base illisible → copie gardée, jamais écrasée.

## 11. Développement et publication

- Dépôt GitHub public ; branche `main` protégée par la CI.
- Une branche + une pull request par chantier ; fusion quand la CI est verte.
- **CI** (push et PR) : `cargo fmt --check`, `clippy -D warnings`, tests — Linux et Windows.
- **Release** (étiquette `vX.Y.Z`) : installeur Windows + AppImage Linux +
  `SHA256SUMS.txt`, publiés dans une Release GitHub avec les notes de version.
- Numérotation : SemVer ; versions préliminaires `-alpha.N` / `-beta.N` publiées en « pre-release ».

## 12. Hors périmètre (pour l'instant)

Mode plein écran / TV, navigation à la manette, émulateurs dédiés, import des
logiciels depuis le menu Démarrer / `.desktop`, synchronisation entre ordinateurs.

## Décisions de la v0.6

- **Jeux non installés** (Steam, Epic) : affichés grisés avec « installer », qui
  ouvre la page du jeu dans son launcher. Steam : SteamID lu en local
  (`loginusers.vdf`) + clé API gratuite de l'utilisateur, rangée dans le
  trousseau du système (jamais de mot de passe). Interrupteur « non installés »
  dans la barre de gauche (réglage `ui.uninstalled`).
- **Masquer** : un élément masqué disparaît partout sauf dans « masqués » ;
  il n'est pas recréé par l'actualisation.
- **Jeu ↔ logiciel** : modifiable pour tout élément ; un élément d'intégration
  garde sa source, qui apparaît alors aussi dans l'autre espace.
- **Riot / Porofessor** : compagnon déclaré par l'intégration, démarré s'il ne
  tourne pas déjà, seulement avec League of Legends / TFT selon les cases ;
  fermé à la fin seulement en version autonome.
- **Survol** : une seule carte ouverte à la fois, ouverture immédiate,
  fermeture après 60 ms sans survol.

## Décisions de la v0.7

- **Accueil** : plein écran au premier démarrage (réglage `welcome.done`),
  trois étapes (langue ; launchers détectés à cocher, emplacement de MultiMC ;
  réglages utiles). Rouvrable depuis Paramètres › Général.
- **Mémoire** : vignettes sur disque (`images/vignettes`, 240×360 pour les
  jaquettes, 64×64 pour les icônes, 960×540 pour le fond) ; seules les cartes
  visibles ± 24 gardent leur image ; le fond est chargé pour le seul jeu affiché.
- **Fermeture du launcher** : bande dans la barre d'état (« fermer maintenant »,
  « annuler ») en plus du panneau « en cours ».
- **Pendant une partie**, le survol ne change plus le jeu de la zone
  « sélection » ; un clic sur une carte, si.

## Décisions de la v0.8

- **Premier démarrage** : toutes les intégrations décochées ; l'accueil lance
  une détection seule (rien n'est ajouté) et affiche « trouvé · N jeux ».
- **SteamGridDB** : clé gratuite dans le trousseau (`steamgriddb.api`), vérifiée
  en ligne avant d'être enregistrée, lue hors du fil de l'interface. Réglages
  `sgdb.*` : activé, priorité (avant les launchers) ou complément (seulement ce
  qui manque), jaquettes / fonds / logos / icônes, style, humour, adultes, et
  exclusion par launcher (`sgdb.exclude.<clé>`). Correspondance exacte du nom
  (ou appid Steam) pour éviter les mauvaises images.
- **Ordre automatique** : images du launcher → SteamGridDB (si priorité, avant)
  → boutique Steam → icône du programme (exe de l'élément ou programme
  principal du dossier d'installation).
- **Logos** : 800×310 (vignette 400×155), PNG transparents ; affichés à la place
  du titre dans « sélection ».
- **Favoris** : colonne `items.favorite` (schéma v5), vue « favoris » (filtre
  -4), étoile sur les cartes et dans la liste.
- **« sans source »** : la source manuelle se personnalise (nom, couleur,
  icône), sans dossier surveillé ni suppression ; icône par défaut « colis ».
- **Porofessor** : fermeture de l'arbre de processus (arrêt poli, puis forcé
  après 5 s) ; Overwolf fermé seulement si l'option est cochée.
- **Chargement** : lecture des launchers en transaction, progression dans la
  barre d'état, actualisations regroupées (250 ms).

## Décisions de la v0.9

- **Vues de la bibliothèque** (« tous », « récents », « favoris ») : ordre,
  masquage, nom, couleur et icône dans les réglages `nav.*` (`nav.order`,
  `nav.<clé>.hidden|name|color|icon`). Le nom par défaut n'est pas enregistré
  pour rester traduit. « masqués » et « non installés » restent automatiques.
- **Sections** : `nav.sources_first` ; on glisse un titre de section de plus de
  30 px vers l'autre section pour les échanger.
- **Clic droit** sur une vue ou une source : menu (personnaliser, paramètres de
  l'intégration, masquer) au lieu d'ouvrir directement une page.
- **Couleur** : une source sans couleur choisie est grise (accent si ouverte) ;
  avec une couleur, elle la garde. Une intégration garde son logo : seuls son
  nom et sa couleur changent, et une nouvelle lecture du launcher ne les écrase pas.
- Paramètres › Apparence › Barre de gauche : réafficher, sources au-dessus,
  réinitialiser (les sources ne changent pas).
- **« tout automatique »** : oublie jaquette, icône, fond et logo de l'élément
  (choisis ou introuvables) puis relance la recherche automatique.

## Décisions de la 1.0.0-beta.1

- **Numérotation** : après 0.9.0-alpha.1, la dernière préversion s'appelle
  1.0.0-beta.1 (et non 0.10), puis vient la 1.0.0.
- **Thème** : réglage `ui.theme` (0 système, 1 clair, 2 sombre). Toutes les
  couleurs de l'interface passent par `Theme` (`theme.slint`), qui a une
  variante claire ; « système » suit `Palette.color-scheme` et retombe sur le
  sombre quand le bureau ne dit rien. En clair, l'accent est assombri pour
  rester lisible, et le texte sur l'accent passe en blanc.
- **Couleur libre** : `ui.accent` garde un code « #rrggbb » (proposé ou libre) ;
  sources et vues aussi. Sélecteur commun (`colorpicker.slint`), conversions en
  Rust (`ColorUtil`).
- **Arguments** (1.0.7) : `Integration::supports_args` / `launch_with_args`.
  Steam : `steam -applaunch <id> <arguments>` (sinon `steam://run/<id>//<args>/`).
  Champ affiché pour un jeu de launcher seulement si `supports_args`.
- **Intégrations par système** (1.0.6) : Windows seulement pour Epic, Battle.net,
  Riot, GOG Galaxy, EA, Ubisoft, Xbox (et Amazon prévu) ; Linux : Steam, Heroic,
  itch.io, MultiMC / Prism, Lutris. Une source d'intégration absente du système
  est cachée.
- **Accueil** (1.0.6) : à la fin, l'état de chaque intégration est enregistré
  explicitement (`save_all_enabled`), car la valeur par défaut d'une intégration
  jamais touchée devient « activée » une fois l'accueil terminé.
- **Battle.net** (1.0.5) : après `--exec="launch <code>"`, attendre qu'un
  programme du dossier d'installation du jeu démarre (25 s) ; sinon renvoyer la
  commande, 3 envois au plus. Sans dossier connu : un seul envoi.
- **Icône du bureau** (1.0.4) : en mise à jour silencieuse, recréée seulement
  si elle existe encore (`Check: DesktopIconWanted`) ; sinon la case de
  l'installeur décide. Le script Inno Setup est compilé par la CI de chaque PR.
- **Fin de partie** (1.0.3) : retour au premier plan 2 s après la fin (le
  launcher réaffiche souvent sa fenêtre entre-temps), via « toujours au-dessus »
  pendant 300 ms ; rien si une autre partie a démarré entre-temps.
- **Cohérence** (1.0.2) : un même élément a un seul composant, dans
  `widgets.slint` : `Btn` (et `MiniBtn` au même style), `Toggle`, `TextField`,
  `Swatch`, `MenuEntry`, `IconButton` ; survol des boutons violets
  `Theme.accent-hover`, fond derrière les fenêtres `Theme.scrim`. Toute
  confirmation passe par `ConfirmDialog`. Ne pas refaire un contrôle à la main.
- **Glisser-déposer** (1.0.2) : lignes et titres partagent `NavGhost` — gris
  tant que la place ne change pas, accent + « déposer ici » sinon.
- **Logos** (1.0.1) : plaque au style du bouton « jouer » (accent plein,
  coins `small-radius`).
- **Glisser-déposer** (1.0.1) : la ligne déplacée s'efface, une copie opaque
  est dessinée au-dessus de la section (les éléments d'une liste répétée ne
  peuvent pas passer au premier plan dans Slint) ; les autres lignes se
  décalent d'un cran ; déplacement borné à la section ; annulé sur
  `PointerEventKind.cancel` ou si le bouton n'est plus enfoncé.
- **Code** : jamais de `borrow_mut()` dans un bloc `if let … = app.borrow()…`
  (l'emprunt dure tout le bloc et fait planter ; cause du plantage de la 1.0.0).
- **Logos** (1.0.0) : la plaque prend la couleur d'accent à 60 % d'opacité,
  avec le cadre de « activité » (bordure 1 px `border-strong`, coins 5 px).
- **Logos** (beta.2) : plaque gris moyen unique derrière le logo (coins
  `Theme.radius`, bordure 1 px, un peu transparente), la même pour tous les
  jeux ; le halo flou de la beta.1 est abandonné (pas dans le style de l'appli,
  et il gênait les logos fins).
- **Bouton « installer »** (beta.2) : icône seule sous les cartes et dans la
  liste, même taille que « jouer » ; texte seulement dans la zone « sélection ».
- **Fenêtre** centrée sur l'écran à l'ouverture.
- **Pendant une partie**, la zone « sélection » est fixée sur le jeu lancé
  (`running-view`) : survol, clic et changement de vue ne la changent plus (cela
  remplace la décision de la v0.7 où un clic la changeait).
- **Panneau « en cours »** : jaquette dans un cadre 44×58, sinon icône dans un
  cadre carré 48×48.
- **« tout remettre en automatique »** (Paramètres › Images) : oublie toutes
  les images, choisies ou non, puis relance la recherche ; second clic de
  confirmation. Seules les copies de LaunchMe sont supprimées du disque.
- **Démarrage** sur la première vue affichée ; les paramètres se rouvrent sur
  « général » (sauf lien direct comme « à propos »).
