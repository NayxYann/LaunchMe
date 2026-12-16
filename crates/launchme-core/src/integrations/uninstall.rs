//! Programmes déclarés dans « Ajouter ou supprimer des programmes » de Windows
//! (clés `Uninstall` du registre). Battle.net y inscrit ses jeux.

use std::path::PathBuf;

use super::battlenet::Entry;

/// Toutes les entrées (machine 64 et 32 bits, utilisateur), sans doublon.
pub fn entries() -> Vec<Entry> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const PATHS: [&str; 2] = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let mut out: Vec<Entry> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root = RegKey::predef(hive);
        for path in PATHS {
            let Ok(list) = root.open_subkey(path) else {
                continue;
            };
            for key_name in list.enum_keys().flatten() {
                if keys.contains(&key_name) {
                    continue;
                }
                let Ok(key) = list.open_subkey(&key_name) else {
                    continue;
                };
                let get = |n: &str| {
                    key.get_value::<String, _>(n)
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                };
                let Some(name) = get("DisplayName") else {
                    continue;
                };
                keys.push(key_name.clone());
                out.push(Entry {
                    key: key_name.clone(),
                    name,
                    install_dir: get("InstallLocation").map(|p| PathBuf::from(p.trim_matches('"'))),
                    uninstall: get("UninstallString").unwrap_or_default(),
                });
            }
        }
    }
    out
}
