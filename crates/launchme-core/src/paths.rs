//! Emplacements des données de LaunchMe.
//!
//! - Windows : `%APPDATA%\LaunchMe`
//! - Linux : `~/.local/share/launchme`

use std::path::PathBuf;

/// Nom du dossier de données, selon la convention de chaque système.
pub fn app_dir_name() -> &'static str {
    if cfg!(windows) {
        "LaunchMe"
    } else {
        "launchme"
    }
}

/// Dossier des données (base, cache des images, journaux).
pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(app_dir_name())
}

/// Chemin de la base SQLite.
pub fn database_path() -> PathBuf {
    data_dir().join("launchme.db")
}

/// Dossier des téléchargements temporaires (mises à jour).
pub fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

/// Dossier des sauvegardes automatiques de la base.
pub fn backups_dir() -> PathBuf {
    data_dir().join("sauvegardes")
}

/// Images des éléments (jaquettes, icônes, fonds) et leurs originaux.
pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}
