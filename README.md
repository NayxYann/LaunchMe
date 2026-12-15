# LaunchMe

Un lanceur **simple** pour tes jeux et tes logiciels, sous **Windows** et **Linux**.
Inspiré de Playnite, réduit à l'essentiel. Écrit en Rust avec [Slint](https://slint.dev).

> 🚧 Projet en cours de construction — version préliminaire.

## Ce que fera LaunchMe

- Une bibliothèque pour les **jeux** (Steam, Epic, GOG… et ajoutés à la main) et une pour les **logiciels**.
- Trois affichages : grandes jaquettes, petites jaquettes, liste.
- Double-clic pour lancer, suivi du temps de jeu, fermeture automatique du launcher.
- Sources personnalisées avec dossier surveillé.
- Jaquettes et icônes trouvées automatiquement, sans compte à créer.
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
cargo run -p launchme
```

## Licence

LaunchMe est distribué sous licence [GPL-3.0-or-later](LICENSE).
Police JetBrains Mono : SIL Open Font License (`assets/fonts/OFL.txt`).
Icônes des sources : voir `assets/icons/sources/CREDITS.md`.
