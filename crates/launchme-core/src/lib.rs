//! Cœur de LaunchMe : tout ce qui ne dépend pas de l'interface.
//!
//! - [`model`] : éléments (jeux et logiciels), sources, espaces.
//! - [`db`] : bibliothèque SQLite versionnée.
//! - [`update`] : mises à jour depuis les Releases GitHub.
//! - [`paths`] : emplacements des données.

pub mod db;
pub mod error;
pub mod model;
pub mod paths;
pub mod update;

pub use error::{Error, Result};

/// Version de LaunchMe, telle que déclarée dans le `Cargo.toml` du workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
