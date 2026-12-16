//! Ubisoft Connect (Windows).
//!
//! Jeux installés : `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>`
//! (valeur `InstallDir`) ; leur nom est dans l'entrée « Uplay Install <id> »
//! d'« Ajouter ou supprimer des programmes ». Lancement : `uplay://launch/<id>/0`.

use std::path::{Path, PathBuf};

use super::{FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running};
use crate::Result;
use crate::launch::ProcInfo;

/// Nom d'un jeu d'après son dossier (si le registre n'en donne pas).
pub fn name_from_dir(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn installed() -> Vec<(FoundGame, Option<PathBuf>)> {
    #[cfg(windows)]
    {
        let entries = super::uninstall::entries();
        let mut out: Vec<(FoundGame, Option<PathBuf>)> = Vec::new();
        for base in [
            r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
            r"SOFTWARE\Ubisoft\Launcher\Installs",
        ] {
            for (id, values) in super::registry::subkeys(base) {
                let Some(dir) = values
                    .get("installdir")
                    .map(|d| PathBuf::from(d.trim()))
                    .filter(|d| d.is_dir())
                else {
                    continue;
                };
                if out.iter().any(|(g, _)| g.external_id == id) {
                    continue;
                }
                let name = entries
                    .iter()
                    .find(|e| e.key.eq_ignore_ascii_case(&format!("Uplay Install {id}")))
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| name_from_dir(&dir));
                out.push((
                    FoundGame {
                        external_id: id,
                        name,
                        install_dir: Some(dir.clone()),
                    },
                    crate::watched::main_program(&dir),
                ));
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub struct Ubisoft;

impl Integration for Ubisoft {
    fn key(&self) -> &'static str {
        "ubisoft"
    }
    fn name(&self) -> &'static str {
        "Ubisoft Connect"
    }
    fn detect(&self) -> Option<PathBuf> {
        std::env::var("ProgramFiles(x86)")
            .map(|p| {
                PathBuf::from(p)
                    .join("Ubisoft")
                    .join("Ubisoft Game Launcher")
            })
            .ok()
            .filter(|p| p.is_dir())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = installed().into_iter().map(|(g, _)| g).collect();
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let id: String = external_id.chars().filter(char::is_ascii_digit).collect();
        LaunchTarget::Uri(format!("uplay://launch/{id}/0"))
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["upc.exe", "ubisoftconnect.exe"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["upc.exe".into()]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some((_, Some(exe))) = installed()
            .into_iter()
            .find(|(g, _)| g.external_id == external_id)
        {
            out.icon.push(ImageRef::File(exe));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lancement_ubisoft() {
        assert_eq!(
            Ubisoft.launch("5266"),
            LaunchTarget::Uri("uplay://launch/5266/0".into())
        );
        assert_eq!(
            Ubisoft.launch("52/../x66"),
            LaunchTarget::Uri("uplay://launch/5266/0".into())
        );
        assert_eq!(name_from_dir(Path::new("C:/Jeux/Far Cry 6")), "Far Cry 6");
    }
}
