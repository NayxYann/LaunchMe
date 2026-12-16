//! Lecture du registre Windows : sous-clés et leurs valeurs texte.

use std::collections::HashMap;

/// Sous-clés de `path` (HKLM puis HKCU), avec leurs valeurs texte (noms en minuscules).
pub fn subkeys(path: &str) -> Vec<(String, HashMap<String, String>)> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut out: Vec<(String, HashMap<String, String>)> = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let Ok(root) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for name in root.enum_keys().flatten() {
            if out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let Ok(key) = root.open_subkey(&name) else {
                continue;
            };
            let values = key
                .enum_values()
                .flatten()
                .filter_map(|(k, _)| {
                    let v: String = key.get_value(&k).ok()?;
                    Some((k.to_lowercase(), v.trim().to_string()))
                })
                .collect();
            out.push((name, values));
        }
    }
    out
}
