//! Intégrations des launchers (cahier des charges §6).
//!
//! Chaque launcher implémente [`Integration`] : détection, jeux installés,
//! lancement, état du launcher (pour la fermeture automatique) et réglages
//! **déclarés**, dont l'interface génère la page. Avant d'en écrire une :
//! relire `docs/pieges-launchers.md`.

pub mod steam;

use std::collections::HashMap;
use std::path::PathBuf;

use crate::Result;
use crate::launch::ProcInfo;

/// Jeu trouvé par une intégration.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundGame {
    /// Identifiant chez le launcher (appid Steam…).
    pub external_id: String,
    pub name: String,
    /// Dossier d'installation : sert au suivi des processus du jeu.
    pub install_dir: Option<PathBuf>,
}

/// Comment lancer un jeu (ou fermer un launcher).
#[derive(Clone, Debug, PartialEq)]
pub enum LaunchTarget {
    /// Adresse ouverte par le système (`steam://rungameid/…`).
    Uri(String),
}

/// Réglage propre à une intégration ; l'interface en fait un interrupteur.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingDecl {
    pub key: &'static str,
    /// Textes en français ; l'application les traduit.
    pub title: &'static str,
    pub hint: &'static str,
    pub default: bool,
}

/// Valeurs des réglages d'une intégration (clé → valeur).
pub type Options = HashMap<String, bool>;

/// Lit un réglage déclaré, ou sa valeur par défaut.
pub fn option(decls: &[SettingDecl], opts: &Options, key: &str) -> bool {
    opts.get(key)
        .copied()
        .or_else(|| decls.iter().find(|d| d.key == key).map(|d| d.default))
        .unwrap_or(false)
}

/// Images trouvées pour un jeu : fichiers locaux d'abord, puis adresses web.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageSources {
    pub cover: Vec<ImageRef>,
    pub icon: Vec<ImageRef>,
    pub background: Vec<ImageRef>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageRef {
    File(PathBuf),
    Url(String),
}

pub trait Integration: Send + Sync {
    /// Clé stable (`steam`), aussi utilisée pour la source et les réglages.
    fn key(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// Dossier du launcher s'il est installé.
    fn detect(&self) -> Option<PathBuf>;
    /// Jeux installés. Une erreur laisse la bibliothèque inchangée.
    fn scan(&self, opts: &Options) -> Result<Vec<FoundGame>>;
    fn launch(&self, external_id: &str) -> LaunchTarget;
    /// Le launcher tourne-t-il ?
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool;
    /// Jeu en cours selon le launcher lui-même (`None` : il ne le dit pas).
    fn running_game(&self) -> Option<String> {
        None
    }
    /// Fermeture propre du launcher.
    fn close(&self) -> Option<LaunchTarget> {
        None
    }
    fn settings(&self) -> Vec<SettingDecl> {
        Vec::new()
    }
    /// Images connues du launcher pour ce jeu (cache local, boutique).
    fn images(&self, _external_id: &str) -> ImageSources {
        ImageSources::default()
    }
}

/// Toutes les intégrations, dans l'ordre proposé par défaut.
pub fn all() -> Vec<Box<dyn Integration>> {
    vec![Box::new(steam::Steam::default())]
}

/// Intégrations prévues, affichées « bientôt » dans les paramètres (clé, nom).
pub const PLANNED: &[(&str, &str)] = &[
    ("epic", "Epic Games"),
    ("gog", "GOG"),
    ("battlenet", "Battle.net"),
    ("ea", "EA app"),
    ("ubisoft", "Ubisoft Connect"),
    ("xbox", "Xbox"),
    ("riot", "Riot Games"),
    ("heroic", "Heroic"),
    ("lutris", "Lutris"),
    ("itch", "itch.io"),
];

/// Nom de fichier d'un processus, en minuscules (`steam.exe`).
pub fn proc_name(p: &ProcInfo) -> Option<String> {
    let exe = p.exe.as_ref()?.to_string_lossy().to_lowercase();
    // Séparateurs des deux systèmes (chemins Windows vus sous Linux, Proton…).
    exe.rsplit(['/', '\\']).next().map(str::to_string)
}
