//! Clés personnelles (clé API Steam…), rangées dans le trousseau du système :
//! Gestionnaire d'identification sous Windows, Secret Service (GNOME Keyring,
//! KWallet…) sous Linux. Jamais en clair dans la base ni dans un fichier.

const SERVICE: &str = "LaunchMe";

fn entry(name: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, name)
        .map_err(|e| log::warn!("trousseau indisponible : {e}"))
        .ok()
}

/// Lit une clé (`None` : absente ou trousseau indisponible).
pub fn get(name: &str) -> Option<String> {
    match entry(name)?.get_password() {
        Ok(v) => Some(v),
        Err(keyring::Error::NoEntry) => None,
        Err(e) => {
            log::warn!("lecture du trousseau impossible : {e}");
            None
        }
    }
}

/// Enregistre une clé.
pub fn set(name: &str, value: &str) -> Result<(), String> {
    entry(name)
        .ok_or_else(|| "trousseau indisponible".to_string())?
        .set_password(value)
        .map_err(|e| e.to_string())
}

/// Supprime une clé.
pub fn delete(name: &str) {
    if let Some(e) = entry(name) {
        let _ = e.delete_credential();
    }
}
