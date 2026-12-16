# LaunchMe

Un lanceur **simple** pour tes jeux et tes logiciels, sous **Windows** et **Linux**.
Inspiré de Playnite, réduit à l'essentiel. Écrit en Rust avec [Slint](https://slint.dev).

> 🚧 Version préliminaire : ajout manuel, sources personnalisées avec dossiers surveillés,
> Steam, Epic, Battle.net, Riot (+ Porofessor), GOG, EA, Ubisoft, Xbox, Heroic,
> Lutris, itch.io, MultiMC / Prism, images automatiques, lancement,
> suivi du temps, paramètres
> et zone de notification fonctionnent ;
> Amazon Games et les statistiques arrivent ensuite.

## Ce que fera LaunchMe

- Une bibliothèque pour les **jeux** (Steam, Epic, GOG… et ajoutés à la main) et une pour les **logiciels**.
- Trois affichages : grandes jaquettes, petites jaquettes, liste.
- Double-clic pour lancer, suivi du temps de jeu, fermeture automatique du launcher.
- Sources personnalisées avec dossier surveillé.
- Jaquettes, icônes, fonds et logos trouvés automatiquement, sans compte à créer
  (SteamGridDB en plus si tu enregistres ta clé gratuite).
- Favoris, éléments masqués, sources personnalisables (nom, couleur, icône).
- Mises à jour en un clic depuis les Releases GitHub.

Le détail est dans le [cahier des charges](docs/cahier-des-charges.md).

## Installer

Télécharge la dernière version dans les [Releases](https://github.com/NayxYann/LaunchMe/releases) :

- **Windows** : `LaunchMe-<version>-windows-setup.exe`. L'exécutable n'est pas signé :
  au premier lancement, Windows SmartScreen peut afficher un avertissement
  (« Informations complémentaires » › « Exécuter quand même »).
- **Linux** : `LaunchMe-<version>-x86_64.AppImage`, à rendre exécutable (`chmod +x`).

## Compiler

```sh
# Linux : dépendances de Slint
sudo apt install libfontconfig1-dev libxkbcommon-dev libwayland-dev
cargo run -p launchme            # avec ta bibliothèque
cargo run -p launchme -- --demo  # avec des jeux de démonstration
```

## Raccourcis

| Touche | Action |
|---|---|
| `ctrl f` | rechercher |
| `Entrée` | lancer le jeu sélectionné (dans la recherche : le seul résultat) |
| flèches | se déplacer dans la bibliothèque |
| `Échap` | effacer la recherche, fermer un menu |
| `ctrl 1` / `2` / `3` | grandes jaquettes / petites jaquettes / liste |
| `ctrl tab` | jeux ↔ logiciels |
| `F5` | actualiser |
| `ctrl n` | ajouter un jeu ou un logiciel |
| `Suppr` | retirer l'élément sélectionné (avec confirmation) |
| `ctrl ,` | paramètres |

## Licence

LaunchMe est distribué sous licence [GPL-3.0-or-later](LICENSE).
Police JetBrains Mono : SIL Open Font License (`assets/fonts/OFL.txt`).
Icônes de l'interface et des sources personnalisées : [Lucide](https://lucide.dev) (ISC, `assets/icons/ui/LICENSE-lucide.txt`).
Icônes des sources : voir `assets/icons/sources/CREDITS.md`.
