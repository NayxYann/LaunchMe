# Pièges connus des launchers

Leçons tirées de PlayNow (https://github.com/NayxYann/PlayNow, v2.0.0-beta.3).
**À relire avant d'écrire ou de modifier une intégration.** Chaque piège corrigé
doit avoir un test qui l'empêche de revenir.

## Epic Games

- **Nouveau launcher (2026)** : il range ses données dans
  `%LOCALAPPDATA%\com.epicgames.eglv2` au lieu de `C:\ProgramData\Epic`. Les jeux
  installés avec lui étaient **invisibles** tant qu'on ne lisait que l'ancien dossier.
  Il faut gérer **les deux** :
  - ancien : `%PROGRAMDATA%\Epic\EpicGamesLauncher\Data\Manifests\*.item`, plus
    `UnrealEngineLauncher\LauncherInstalled.dat` pour les jeux dont le manifeste
    manque ou est illisible ;
  - nouveau : `installations.jsonl` (une ligne par changement : **la dernière ligne
    d'une installation fait foi**), catalogue `cache/prod/catalog-cache.json`,
    bibliothèque du compte `cache/prod/account/<compte>/library-cache.json`.
- Jeux possédés : ne garder que `recordType == "APPLICATION"` et `owned != false` ;
  écarter les extensions (`mainGameItem` non nul, catégories `addons/*`).
- Jaquette verticale : `keyImages` de type `DieselGameBoxTall`, sinon `OfferImageTall`.
- L'icône de l'intégration doit aussi être trouvée avec le nouveau launcher.

## Battle.net

- **L'application Battle.net s'inscrit comme un jeu** dans « Ajouter ou supprimer
  des programmes » (`--uid=battle.net`) : **ce n'est pas un jeu**, il faut l'écarter.
- Détection : entrées de désinstallation `Blizzard Uninstaller.exe … --uid=<id>` ;
  le code de lancement dépend du jeu (table `uid → code` : `prometheus → Pro`,
  `wow → WoW`, `fenris → Fen`, `odin → ODIN`, `viper → VIPR`, etc.).
- Lancement : `Battle.net.exe --exec="launch <code>"`. Sous Windows, l'argument doit
  être passé **exactement** sous cette forme (`raw_arg`) : la mise entre guillemets
  automatique de Rust donnerait `"--exec=launch X"`, que Battle.net ignore.
- **Battle.net fermé = le launcher s'ouvre mais pas le jeu** (il affiche juste la
  page du jeu). Correction : si Battle.net ne tourne pas, l'ouvrir d'abord, attendre
  son processus (60 s max), laisser **~8 s** de connexion au compte, **puis** envoyer
  la commande de lancement.

## Steam

- Écarter les outils : anciens Proton, Steamworks SDK, serveurs dédiés, bandes-son.
- Fermeture propre : `steam://exit`.
- Suivi : pas de processus de départ (lancement par `steam://rungameid/<id>`).
  On reconnaît les programmes démarrés après le lancement depuis le dossier du
  jeu **et**, sous Proton, ceux dont la ligne de commande contient ce dossier
  (l'exécutable est alors celui de Wine). `RunningAppID` (registre Windows ou
  `~/.steam/registry.vdf`) complète. Attente maximale : 3 min.
- `installdir` d'un manifeste : refuser `..` (dossier hors de la bibliothèque).
- Images locales : `appcache/librarycache/<appid>_…` (anciens clients) **ou**
  `appcache/librarycache/<appid>/[<code>/]…` (clients récents) : gérer les deux.

## Riot Games

- Jeux : `ProgramData\Riot Games\Metadata\<produit>.<branche>\…product_settings.yaml`
  (`product_install_full_path`) ; écarter `riot_client`.
- Lancement : `RiotClientServices.exe --launch-product=<produit> --launch-patchline=<branche>`
  (chemin lu dans `RiotClientInstalls.json`).
- Porofessor : version autonome (`%LOCALAPPDATA%\Programs\…`), Overwolf
  (`OverwolfLauncher.exe -launchapp <id> -from-desktop`) ou raccourci `.lnk`.
  Seulement League of Legends et TFT : **jamais VALORANT**. Seule la version
  autonome se ferme à la fin (Overwolf peut servir à autre chose).
- TFT se lance depuis le client League of Legends : il n'a pas toujours son
  entrée à lui.

## Règles générales

- **Ne jamais fermer un launcher** à la fin d'une partie si un autre de ses jeux
  tourne encore, même lancé en dehors de LaunchMe.
- **Délais maximum** sur tout ce qui peut bloquer : Lutris (30 s), PowerShell pour
  Xbox (60 s), liste itch.io (60 s). Une intégration bloquée ne doit jamais bloquer
  la recherche des autres ni l'interface.
- Recherche interrompue par une erreur : message clair, bibliothèque **inchangée**.
- Suivi d'une partie qui plante : la session se termine proprement (pas de jeu
  « en cours » pour toujours).
- Une recherche d'image qui plante ne bloque pas les autres.
- Réglages ou base illisibles : garder une copie, ne jamais écraser.
- Les programmes associés ne doivent jamais être pris pour le jeu, même s'ils sont
  dans son dossier.
