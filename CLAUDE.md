# LaunchMe — notes pour reprendre le travail

Lanceur de jeux et de logiciels pour Windows et Linux, en Rust + Slint.
Le propriétaire (NayxYann) écrit en français : réponses, textes de l'interface,
messages de commit et documentation **en français**.

## À lire d'abord

- `docs/cahier-des-charges.md` : **la référence**. Toute décision nouvelle y est
  reportée avant ou avec le code qui l'implémente.
- `docs/feuille-de-route.md` : ce qui est fait, ce qui vient ensuite.
- `docs/pieges-launchers.md` : **à relire avant toute intégration** (nouveau
  launcher Epic, Battle.net qui s'ouvre sans lancer le jeu, etc.).

## Organisation

- `crates/launchme-core` : logique sans interface (modèle, SQLite, mises à jour,
  intégrations, lancement). Tout ce qui peut être testé l'est ici.
- `crates/launchme` : application Slint (`ui/*.slint`), traductions dans
  `lang/en/LC_MESSAGES/launchme.po` (le texte source des `@tr()` est en français).
- `assets/` : police JetBrains Mono (OFL), icônes (app + sources, voir CREDITS).
- `packaging/` : installeur Inno Setup (Windows), fichiers AppImage (Linux).
- `.github/workflows/` : `ci.yml` (fmt, clippy, tests Linux + Windows, script de
  l'installeur), `release.yml` (à la fusion dans `main` d'une nouvelle version :
  installeur, AppImage, SHA256SUMS, Release ; compilation avec cache).

## Règles de travail

- Une branche + une PR par chantier ; fusion quand la CI est verte (le
  propriétaire a délégué la fusion). Pas de push direct sur `main`.
- Avant de pousser : `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --all`.
- Chaque PR visible pour l'utilisateur complète la section « Non publié » de
  `CHANGELOG.md` (Ajouté / Modifié / Corrigé), en français simple.
- Release : dans une PR « Version X.Y.Z », renommer « Non publié » en
  `## [X.Y.Z] — AAAA-MM-JJ · Nom` (et recréer une section « Non publié » vide),
  mettre la version dans `Cargo.toml` (workspace) et `docs/feuille-de-route.md`.
  **La fusion dans `main` publie** : `release.yml` voit une version sans Release,
  construit, crée l'étiquette `vX.Y.Z` et la Release. (Pousser des étiquettes
  depuis la session n'est pas possible : c'est voulu.) Les versions
  `-alpha.N` / `-beta.N` sont publiées en « pre-release ».
- Textes de l'interface : `@tr("texte en français")` dans les `.slint`, puis
  ajouter la traduction dans `launchme.po` (pas de contexte : option
  `DefaultTranslationContext::None`). Côté Rust : fonction `tr()` de `main.rs`.
- Icônes : Lucide (`assets/icons/ui`, traits blancs), déclarées dans `ui/icons.slint`.
- Vérifier l'interface : `cargo run -p launchme -- --demo` (bibliothèque fictive,
  `LAUNCHME_NO_UPDATE_CHECK=1` pour ne pas interroger GitHub).
- Les noms des assets de release sont lus par le système de mise à jour
  (`launchme-core/src/update.rs`) : `LaunchMe-<version>-windows-setup.exe`,
  `LaunchMe-<version>-x86_64.AppImage`, `SHA256SUMS.txt`. Ne pas les changer
  sans changer le code.
- Ne jamais demander de mot de passe d'un service tiers ; clés API dans le
  trousseau du système.
- PlayNow (https://github.com/NayxYann/PlayNow) sert de référence pour les
  pièges des launchers : on relit, on ne copie pas.
