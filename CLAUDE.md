# LaunchMe — notes pour reprendre le travail

Lanceur de jeux et de logiciels pour Windows et Linux, en Rust + Slint.
Le propriétaire (NayxYann) écrit en français : réponses, textes de l'interface,
messages de commit et documentation **en français**.

## À lire d'abord

- `docs/cahier-des-charges.md` : **la référence**. Toute décision nouvelle y est
  reportée avant ou avec le code qui l'implémente.
- `docs/feuille-de-route.md` : ce qui est fait, ce qui vient ensuite.

## Organisation

- `crates/launchme-core` : logique sans interface (modèle, SQLite, mises à jour,
  intégrations, lancement). Tout ce qui peut être testé l'est ici.
- `crates/launchme` : application Slint (`ui/*.slint`), traductions dans
  `lang/en/LC_MESSAGES/launchme.po` (le texte source des `@tr()` est en français).
- `assets/` : police JetBrains Mono (OFL), icônes (app + sources, voir CREDITS).
- `packaging/` : installeur Inno Setup (Windows), fichiers AppImage (Linux).
- `.github/workflows/` : `ci.yml` (fmt, clippy, tests Linux + Windows),
  `release.yml` (sur étiquette `v*` : installeur, AppImage, SHA256SUMS, Release).

## Règles de travail

- Une branche + une PR par chantier ; fusion quand la CI est verte (le
  propriétaire a délégué la fusion). Pas de push direct sur `main`.
- Avant de pousser : `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --all`.
- Release : mettre à jour la version dans `Cargo.toml` (workspace) et
  `docs/feuille-de-route.md`, fusionner, puis pousser l'étiquette `vX.Y.Z`.
- Les noms des assets de release sont lus par le système de mise à jour
  (`launchme-core/src/update.rs`) : `LaunchMe-<version>-windows-setup.exe`,
  `LaunchMe-<version>-x86_64.AppImage`, `SHA256SUMS.txt`. Ne pas les changer
  sans changer le code.
- Ne jamais demander de mot de passe d'un service tiers ; clés API dans le
  trousseau du système.
- PlayNow (https://github.com/NayxYann/PlayNow) sert de référence pour les
  pièges des launchers : on relit, on ne copie pas.
