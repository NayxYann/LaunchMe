//! Nom lisible d'un exécutable, pour pré-remplir la fenêtre d'ajout.
//!
//! Exécutable Windows : nom du produit inscrit dans le fichier (« Hades II »),
//! sinon nom du fichier nettoyé (`hollow_knight.exe` → « Hollow Knight »).

use std::path::Path;

/// Nom proposé pour un fichier glissé ou choisi.
pub fn display_name(path: &Path) -> String {
    product_name(path).unwrap_or_else(|| clean_stem(path))
}

/// `ProductName` (ou `FileDescription`) des informations de version d'un .exe.
fn product_name(path: &Path) -> Option<String> {
    let is_exe = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe {
        return None;
    }
    // Garde-fou : on ne lit pas des fichiers énormes en entier.
    if std::fs::metadata(path).ok()?.len() > 512 * 1024 * 1024 {
        return None;
    }
    let map = pelite::FileMap::open(path).ok()?;
    let file = pelite::PeFile::from_bytes(&map).ok()?;
    let version = file.resources().ok()?.version_info().ok()?;
    let lang = *version.translation().first()?;
    ["ProductName", "FileDescription"]
        .iter()
        .filter_map(|key| version.value(lang, key))
        .map(|v| v.trim().trim_matches('\0').trim().to_string())
        .find(|v| is_meaningful(v))
}

fn is_meaningful(name: &str) -> bool {
    let lower = name.to_lowercase();
    !name.is_empty()
        && name.chars().any(char::is_alphabetic)
        && ![
            "launcher",
            "game",
            "application",
            "setup",
            "unity player",
            "bootstrapper",
        ]
        .contains(&lower.as_str())
}

/// `hollow_knight-x64.exe` → « Hollow Knight ».
fn clean_stem(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut words: Vec<String> = stem
        .split(['_', '-', '.', ' '])
        .filter(|w| !w.is_empty())
        .filter(|w| {
            !matches!(
                w.to_lowercase().as_str(),
                "x64" | "x86" | "win64" | "win32" | "64bit" | "32bit" | "appimage"
            )
        })
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if w.chars().all(|c| c.is_lowercase() || c.is_ascii_digit()) => {
                    f.to_uppercase().chain(c).collect()
                }
                _ => w.to_string(),
            }
        })
        .collect();
    if words.is_empty() {
        words.push(stem);
    }
    words.join(" ")
}

/// Icône d'un exécutable Windows, au format .ico (toutes ses tailles).
pub fn icon_ico(path: &Path) -> Option<Vec<u8>> {
    let is_exe = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe || std::fs::metadata(path).ok()?.len() > 512 * 1024 * 1024 {
        return None;
    }
    let map = pelite::FileMap::open(path).ok()?;
    let file = pelite::PeFile::from_bytes(&map).ok()?;
    let resources = file.resources().ok()?;
    let (_, group) = resources.icons().find_map(Result::ok)?;
    let mut out = Vec::new();
    group.write(&mut out).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_nettoye() {
        assert_eq!(
            display_name(Path::new("/jeux/hollow_knight.exe")),
            "Hollow Knight"
        );
        assert_eq!(display_name(Path::new("Celeste-x64.AppImage")), "Celeste");
        assert_eq!(display_name(Path::new("RetroArch.exe")), "RetroArch");
        assert_eq!(display_name(Path::new("/usr/bin/blender")), "Blender");
    }

    #[test]
    fn exe_illisible_sans_erreur() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("faux_jeu.exe");
        std::fs::write(&p, b"pas un exe").unwrap();
        assert_eq!(display_name(&p), "Faux Jeu");
    }
}
