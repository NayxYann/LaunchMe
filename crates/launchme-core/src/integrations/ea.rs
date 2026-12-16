//! EA app (Windows), ex-Origin.
//!
//! Chaque jeu installé par l'EA app a un fichier `__Installer\installerdata.xml`
//! dans son dossier : il donne l'exécutable à lancer et l'identifiant du jeu.
//! Les dossiers sont trouvés par « Ajouter ou supprimer des programmes ». Le jeu
//! est lancé directement : il passe lui-même par l'EA app pour la connexion.

use std::path::{Path, PathBuf};

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running, join_win,
    xml_text,
};
use crate::Result;
use crate::launch::ProcInfo;

/// Exécutable d'après installerdata.xml : `[HKEY…\\Install Dir]jeu.exe` → dossier\\jeu.exe.
pub fn launcher_exe(xml: &str, dir: &Path) -> Option<PathBuf> {
    let mut rest = xml;
    while let Some(pos) = rest.find("<filePath>") {
        let body = &rest[pos + "<filePath>".len()..];
        let end = body.find("</filePath>")?;
        let raw = body[..end].trim();
        rest = &body[end..];
        let relative = match raw.rfind(']') {
            Some(i) => &raw[i + 1..],
            None => raw,
        };
        if relative.to_lowercase().ends_with(".exe") && !relative.contains("..") {
            return Some(join_win(dir, relative));
        }
    }
    None
}

/// Jeu EA installé dans ce dossier (nom proposé par le registre).
pub fn game_in(dir: &Path, name: &str) -> Option<(FoundGame, PathBuf)> {
    let xml = std::fs::read_to_string(dir.join("__Installer").join("installerdata.xml")).ok()?;
    let exe = launcher_exe(&xml, dir)?;
    let id = xml_text(&xml, "contentID").unwrap_or_else(|| name.to_lowercase().replace(' ', "-"));
    let title = xml_text(&xml, "gameTitle").unwrap_or_else(|| name.to_string());
    Some((
        FoundGame {
            external_id: id,
            name: title,
            install_dir: Some(dir.to_path_buf()),
        },
        exe,
    ))
}

fn installed() -> Vec<(FoundGame, PathBuf)> {
    #[cfg(windows)]
    {
        let mut out: Vec<(FoundGame, PathBuf)> = Vec::new();
        for e in super::uninstall::entries() {
            let Some(dir) = e.install_dir.as_deref() else {
                continue;
            };
            if let Some((g, exe)) = game_in(dir, &e.name)
                && exe.is_file()
                && !out.iter().any(|(x, _)| x.external_id == g.external_id)
            {
                out.push((g, exe));
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub struct Ea;

impl Integration for Ea {
    fn key(&self) -> &'static str {
        "ea"
    }
    fn name(&self) -> &'static str {
        "EA app"
    }
    fn detect(&self) -> Option<PathBuf> {
        ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .map(|p| PathBuf::from(p).join("Electronic Arts").join("EA Desktop"))
            .find(|p| p.is_dir())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = installed().into_iter().map(|(g, _)| g).collect();
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        match installed()
            .into_iter()
            .find(|(g, _)| g.external_id == external_id)
        {
            Some((_, exe)) => LaunchTarget::Program {
                program: exe,
                args: Vec::new(),
                raw: false,
            },
            None => LaunchTarget::Uri("origin2://library/open".into()),
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["eadesktop.exe", "ealauncher.exe"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["EADesktop.exe".into()]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some((_, exe)) = installed()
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
    fn jeu_ea() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("Apex");
        std::fs::create_dir_all(dir.join("__Installer")).unwrap();
        std::fs::write(
            dir.join("__Installer/installerdata.xml"),
            r#"<DiPManifest><contentIDs><contentID>1110</contentID></contentIDs><gameTitle>Apex Legends</gameTitle>
            <runtime><launcher><filePath>[HKEY_LOCAL_MACHINE\SOFTWARE\Respawn\Apex\Install Dir]r5apex.exe</filePath></launcher></runtime></DiPManifest>"#,
        )
        .unwrap();
        let (g, exe) = game_in(&dir, "Apex").unwrap();
        assert_eq!(g.name, "Apex Legends");
        assert_eq!(g.external_id, "1110");
        assert_eq!(exe, dir.join("r5apex.exe"));
    }
}
