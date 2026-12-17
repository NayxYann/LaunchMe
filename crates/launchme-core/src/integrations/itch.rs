//! itch.io : jeux installés avec l'application itch (Windows et Linux).
//!
//! Chaque jeu de `apps/` contient un reçu `.itch/receipt.json.gz` (titre,
//! identifiant, jaquette). Le jeu est lancé directement (programme principal
//! trouvé comme pour les dossiers surveillés).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running};
use crate::Result;
use crate::launch::ProcInfo;

#[derive(Default)]
pub struct Itch {
    /// Dossier `apps` imposé (tests).
    pub apps: Option<PathBuf>,
}

impl Itch {
    fn apps_dirs(&self) -> Vec<PathBuf> {
        if let Some(a) = &self.apps {
            return vec![a.clone()];
        }
        let mut dirs = Vec::new();
        if let Some(c) = dirs::config_dir() {
            dirs.push(c.join("itch").join("apps"));
        }
        if let Some(d) = dirs::data_dir() {
            dirs.push(d.join("itch").join("apps"));
        }
        dirs.dedup();
        dirs.into_iter().filter(|d| d.is_dir()).collect()
    }
}

/// Reçu d'un jeu : (identifiant, titre, jaquette).
pub fn read_receipt(dir: &Path) -> Option<(String, String, Option<String>)> {
    let file = std::fs::File::open(dir.join(".itch").join("receipt.json.gz")).ok()?;
    let mut text = String::new();
    flate2::read::GzDecoder::new(file)
        .take(4 * 1024 * 1024)
        .read_to_string(&mut text)
        .ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let game = v.get("game")?;
    let title = game.get("title")?.as_str()?.to_string();
    let id = game
        .get("id")
        .and_then(Value::as_i64)
        .map(|i| i.to_string())
        .unwrap_or_else(|| {
            dir.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        });
    let cover = ["stillCoverUrl", "coverUrl"]
        .iter()
        .find_map(|k| game.get(k).and_then(Value::as_str))
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string);
    Some((id, title, cover))
}

/// Jeux d'un dossier `apps` : (jeu, dossier, jaquette).
pub fn scan_in(apps: &Path) -> Vec<(FoundGame, Option<String>)> {
    let mut out: Vec<(FoundGame, Option<String>)> = Vec::new();
    let Ok(rd) = std::fs::read_dir(apps) else {
        return out;
    };
    for e in rd.flatten() {
        let dir = e.path();
        let Some((id, title, cover)) = read_receipt(&dir) else {
            continue;
        };
        if out.iter().any(|(g, _)| g.external_id == id) {
            continue;
        }
        out.push((
            FoundGame {
                external_id: id,
                name: title,
                install_dir: Some(dir),
            },
            cover,
        ));
    }
    out
}

impl Itch {
    fn find(&self, external_id: &str) -> Option<(FoundGame, Option<String>)> {
        self.apps_dirs()
            .iter()
            .flat_map(|a| scan_in(a))
            .find(|(g, _)| g.external_id == external_id)
    }
}

impl Integration for Itch {
    fn key(&self) -> &'static str {
        "itch"
    }
    fn name(&self) -> &'static str {
        "itch.io"
    }
    fn detect(&self) -> Option<PathBuf> {
        self.apps_dirs().into_iter().next()
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = self
            .apps_dirs()
            .iter()
            .flat_map(|a| scan_in(a))
            .map(|(g, _)| g)
            .collect();
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let exe = self
            .find(external_id)
            .and_then(|(g, _)| g.install_dir)
            .and_then(|d| crate::watched::main_program(&d));
        match exe {
            Some(program) => LaunchTarget::Program {
                program,
                args: Vec::new(),
                raw: false,
            },
            None => LaunchTarget::Uri("itch://library".into()),
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["itch", "itch.exe"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["itch".into()]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some((g, cover)) = self.find(external_id) {
            out.cover.extend(cover.map(ImageRef::Url));
            if let Some(exe) = g.install_dir.and_then(|d| crate::watched::main_program(&d)) {
                out.icon.push(ImageRef::File(exe));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn recu_itch() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("celeste-classic");
        std::fs::create_dir_all(dir.join(".itch")).unwrap();
        let mut gz = flate2::write::GzEncoder::new(
            std::fs::File::create(dir.join(".itch/receipt.json.gz")).unwrap(),
            flate2::Compression::default(),
        );
        gz.write_all(br#"{"game":{"id":42,"title":"Celeste Classic","coverUrl":"https://img.itch.zone/c.png"}}"#)
            .unwrap();
        gz.finish().unwrap();
        let games = scan_in(t.path());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].0.name, "Celeste Classic");
        assert_eq!(games[0].0.external_id, "42");
        assert_eq!(games[0].1.as_deref(), Some("https://img.itch.zone/c.png"));
    }
}
