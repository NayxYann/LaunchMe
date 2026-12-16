//! Cœur de LaunchMe : tout ce qui ne dépend pas de l'interface.
//!
//! - [`model`] : éléments (jeux et logiciels), sources, espaces.
//! - [`db`] : bibliothèque SQLite versionnée.
//! - [`update`] : mises à jour depuis les Releases GitHub.
//! - [`launch`] : lancement sans shell et suivi des processus d'un jeu.
//! - [`exeinfo`] : nom lisible d'un exécutable.
//! - [`watched`] : analyse des dossiers surveillés.
//! - [`paths`] : emplacements des données.
//! - [`integrations`] : launchers (Steam…), contrat commun.
//! - [`images`] : jaquettes, icônes et fonds (recherche, recadrage, cache).
//! - [`vdf`] : lecteur des fichiers texte de Valve.

pub mod db;
pub mod error;
pub mod exeinfo;
pub mod images;
pub mod integrations;
pub mod launch;
pub mod model;
pub mod paths;
pub mod secrets;
pub mod sgdb;
pub mod update;
pub mod vdf;
pub mod watched;

pub use error::{Error, Result};

/// Version de LaunchMe, telle que déclarée dans le `Cargo.toml` du workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
