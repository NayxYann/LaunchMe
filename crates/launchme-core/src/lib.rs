//! Cœur de LaunchMe : tout ce qui ne dépend pas de l'interface.
//!
//! - [`model`] : éléments (jeux et logiciels), sources, espaces.
//! - [`db`] : bibliothèque SQLite versionnée.
//! - [`update`] : mises à jour depuis les Releases GitHub.
//! - [`launch`] : lancement sans shell et suivi des processus d'un jeu.
//! - [`exeinfo`] : nom lisible d'un exécutable.
//! - [`watched`] : analyse des dossiers surveillés.
//! - [`paths`] : emplacements des données.

pub mod db;
pub mod error;
pub mod exeinfo;
pub mod launch;
pub mod model;
pub mod paths;
pub mod update;
pub mod watched;

pub use error::{Error, Result};

/// Version de LaunchMe, telle que déclarée dans le `Cargo.toml` du workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
