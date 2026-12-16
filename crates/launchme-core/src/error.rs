use std::path::PathBuf;

/// Erreurs du cœur de LaunchMe.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("base de données : {0}")]
    Db(#[from] rusqlite::Error),

    #[error("fichier : {0}")]
    Io(#[from] std::io::Error),

    #[error("réseau : {0}")]
    Http(String),

    #[error("réponse illisible : {0}")]
    Json(#[from] serde_json::Error),

    #[error("version illisible : {0}")]
    Version(#[from] semver::Error),

    #[error("somme de contrôle incorrecte pour {file} (attendu {expected}, obtenu {actual})")]
    Checksum {
        file: String,
        expected: String,
        actual: String,
    },

    #[error("aucun fichier de mise à jour pour cette plateforme")]
    NoAsset,

    #[error("somme de contrôle introuvable pour {0}")]
    NoChecksum(String),

    #[error("image : {0}")]
    Image(String),

    #[error("emplacement introuvable : {0}")]
    MissingPath(PathBuf),
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(e.to_string())
    }
}

impl From<image::ImageError> for Error {
    fn from(e: image::ImageError) -> Self {
        Error::Image(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
