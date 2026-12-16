//! Dossiers surveillés des sources personnalisées.
//!
//! Chaque sous-dossier devient un élément. Le programme principal est celui
//! qui porte le nom du dossier, sinon le plus gros exécutable ; installeurs,
//! désinstalleurs et outils sont écartés.

use std::path::{Path, PathBuf};

/// Un élément trouvé dans un dossier surveillé.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Nom du sous-dossier : identifiant stable de l'élément dans sa source.
    pub key: String,
    pub name: String,
    pub exe: PathBuf,
}

/// Mots qui désignent un programme annexe, jamais le jeu lui-même.
const NOT_THE_GAME: &[&str] = &[
    "unins",
    "uninstall",
    "setup",
    "install",
    "vcredist",
    "vc_redist",
    "directx",
    "dxsetup",
    "dotnet",
    "crash",
    "report",
    "handler",
    "helper",
    "update",
    "patch",
    "config",
    "settings",
    "launcherhelper",
    "redist",
    "ue4prereq",
    "prereq",
    "easyanticheat",
    "battleye",
    "unitycrash",
];

fn is_candidate(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
        return false;
    };
    if NOT_THE_GAME.iter().any(|w| name.contains(w)) {
        return false;
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if cfg!(windows) {
        ext == "exe"
    } else {
        matches!(ext.as_str(), "exe" | "appimage" | "sh" | "x86_64") || is_executable(path)
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_: &Path) -> bool {
    false
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Programme principal d'un sous-dossier (cherché jusqu'à 2 niveaux de profondeur).
pub fn main_program(dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    collect(dir, 2, &mut candidates);
    let wanted = normalize(&dir.file_name()?.to_string_lossy());
    // 1) même nom que le dossier ; 2) le plus gros fichier.
    if let Some(p) = candidates.iter().find(|p| {
        p.file_stem().is_some_and(|s| {
            let n = normalize(&s.to_string_lossy());
            !n.is_empty() && (n == wanted || wanted.starts_with(&n) || n.starts_with(&wanted))
        })
    }) {
        return Some(p.clone());
    }
    candidates
        .into_iter()
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
}

fn collect(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
        } else if is_candidate(&path) {
            out.push(path);
        }
    }
    // Les programmes du premier niveau ont la priorité.
    if out.is_empty() && depth > 0 {
        for d in subdirs {
            collect(&d, depth - 1, out);
        }
    }
}

/// Analyse un dossier surveillé. Les dossiers cachés (`.xxx`) sont ignorés.
pub fn scan(root: &Path) -> std::io::Result<Vec<Found>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root)?.flatten() {
        let path = entry.path();
        let Some(key) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if !path.is_dir() || key.starts_with('.') {
            continue;
        }
        if let Some(exe) = main_program(&path) {
            out.push(Found {
                name: tidy_name(&key),
                key,
                exe,
            });
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    Ok(out)
}

/// `Hollow_Knight` → « Hollow Knight ».
fn tidy_name(dir: &str) -> String {
    dir.replace(['_', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: &Path, size: usize) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; size]).unwrap();
    }

    #[test]
    fn trouve_le_bon_programme() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        // Même nom que le dossier, même s'il n'est pas le plus gros.
        touch(&r.join("Celeste/Celeste.exe"), 10);
        touch(&r.join("Celeste/FNA.dll"), 9000);
        touch(&r.join("Celeste/unins000.exe"), 5000);
        // Sinon le plus gros, en écartant installeurs et outils.
        touch(&r.join("Hollow_Knight/launcher.exe"), 10);
        touch(&r.join("Hollow_Knight/game.exe"), 500);
        touch(&r.join("Hollow_Knight/UnityCrashHandler64.exe"), 9000);
        // Programme rangé un niveau plus bas.
        touch(&r.join("Tunic/bin/Tunic.exe"), 10);
        // Rien de lançable, et dossier caché.
        touch(&r.join("Notes/lisezmoi.txt"), 10);
        touch(&r.join(".cache/a.exe"), 10);

        let found = scan(r).unwrap();
        let names: Vec<_> = found
            .iter()
            .map(|f| {
                (
                    f.name.as_str(),
                    f.exe.file_name().unwrap().to_string_lossy().into_owned(),
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                ("Celeste", "Celeste.exe".to_string()),
                ("Hollow Knight", "game.exe".to_string()),
                ("Tunic", "Tunic.exe".to_string()),
            ]
        );
        assert_eq!(found[1].key, "Hollow_Knight");
    }

    #[test]
    fn dossier_absent() {
        assert!(scan(Path::new("/chemin/qui/n/existe/pas")).is_err());
    }
}
