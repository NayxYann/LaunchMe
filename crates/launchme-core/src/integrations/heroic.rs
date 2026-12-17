//! Heroic Games Launcher (Linux surtout, Windows aussi) : jeux Epic (Legendary),
//! GOG et Amazon (Nile) installés par Heroic, version normale ou Flatpak.
//!
//! - Installés : `legendaryConfig/legendary/installed.json`,
//!   `gog_store/installed.json`, `nile_config/nile/installed.json`.
//! - Titres et jaquettes : `store_cache/{legendary,gog,nile}_library.json`.
//! - Lancement : `heroic://launch?appName=<id>&runner=<legendary|gog|nile>`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running, json_text,
};
use crate::Result;
use crate::launch::ProcInfo;

#[derive(Default)]
pub struct Heroic {
    /// Dossier de configuration imposé (tests).
    pub root: Option<PathBuf>,
}

impl Heroic {
    fn roots(&self) -> Vec<PathBuf> {
        if let Some(r) = &self.root {
            return vec![r.clone()];
        }
        let mut roots = Vec::new();
        if let Some(cfg) = dirs::config_dir() {
            roots.push(cfg.join("heroic"));
        }
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"));
        }
        roots.into_iter().filter(|r| r.is_dir()).collect()
    }
}

fn read(path: &Path) -> Option<Value> {
    json_text(path).and_then(|t| serde_json::from_str(&t).ok())
}

/// Infos d'un jeu dans les caches de bibliothèque : (titre, jaquette).
fn library_info(root: &Path, runner: &str, app: &str) -> (Option<String>, Option<String>) {
    let file = match runner {
        "legendary" => "legendary_library.json",
        "gog" => "gog_library.json",
        _ => "nile_library.json",
    };
    let Some(v) = read(&root.join("store_cache").join(file)) else {
        return (None, None);
    };
    let list = ["library", "games"]
        .iter()
        .find_map(|k| v.get(k).and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    let g = list
        .iter()
        .find(|g| g.get("app_name").and_then(Value::as_str) == Some(app));
    let s = |k: &str| {
        g.and_then(|g| g.get(k))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    (
        s("title"),
        s("art_cover")
            .or_else(|| s("art_square"))
            .filter(|u| u.starts_with("https://")),
    )
}

/// Jeux installés par Heroic : (identifiant `runner:app`, nom, dossier).
pub fn installed_in(root: &Path) -> Vec<FoundGame> {
    let mut out: Vec<FoundGame> = Vec::new();
    let mut push = |runner: &str, app: &str, title: Option<String>, dir: Option<PathBuf>| {
        let id = format!("{runner}:{app}");
        if out.iter().any(|g| g.external_id == id) {
            return;
        }
        let (lib_title, _) = library_info(root, runner, app);
        out.push(FoundGame {
            external_id: id,
            name: title.or(lib_title).unwrap_or_else(|| app.to_string()),
            install_dir: dir,
        });
    };
    if let Some(Value::Object(map)) = read(&root.join("legendaryConfig/legendary/installed.json")) {
        for (app, info) in map {
            if info.get("is_dlc").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let title = info
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string);
            let dir = info
                .get("install_path")
                .and_then(Value::as_str)
                .map(PathBuf::from);
            push("legendary", &app, title, dir);
        }
    }
    if let Some(v) = read(&root.join("gog_store/installed.json")) {
        for g in v
            .get("installed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if g.get("is_dlc").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(app) = g.get("appName").and_then(Value::as_str) else {
                continue;
            };
            let dir = g
                .get("install_path")
                .and_then(Value::as_str)
                .map(PathBuf::from);
            push("gog", app, None, dir);
        }
    }
    if let Some(Value::Array(list)) = read(&root.join("nile_config/nile/installed.json")) {
        for g in list {
            let Some(app) = g.get("id").and_then(Value::as_str) else {
                continue;
            };
            let dir = g.get("path").and_then(Value::as_str).map(PathBuf::from);
            push("nile", app, None, dir);
        }
    }
    out
}

/// Adresse de lancement ; seuls des caractères d'identifiant sont gardés.
pub fn launch_uri(external_id: &str) -> String {
    let (runner, app) = external_id
        .split_once(':')
        .unwrap_or(("legendary", external_id));
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
            .collect()
    };
    format!(
        "heroic://launch?appName={}&runner={}",
        clean(app),
        clean(runner)
    )
}

impl Integration for Heroic {
    fn key(&self) -> &'static str {
        "heroic"
    }
    fn name(&self) -> &'static str {
        "Heroic"
    }
    fn detect(&self) -> Option<PathBuf> {
        self.roots().into_iter().next()
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = Vec::new();
        for root in self.roots() {
            for g in installed_in(&root) {
                if !out.iter().any(|x| x.external_id == g.external_id) {
                    out.push(g);
                }
            }
        }
        out.retain(|g| g.install_dir.as_ref().is_none_or(|d| d.is_dir()));
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        LaunchTarget::Uri(launch_uri(external_id))
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["heroic", "heroic.exe"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["heroic".into()]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        let (runner, app) = external_id
            .split_once(':')
            .unwrap_or(("legendary", external_id));
        for root in self.roots() {
            if let (_, Some(url)) = library_info(&root, runner, app) {
                out.cover.push(ImageRef::Url(url));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jeux_heroic() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let w = |p: &str, s: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w(
            "legendaryConfig/legendary/installed.json",
            r#"{"Sugar":{"title":"Hades","install_path":"/jeux/Hades","is_dlc":false},"Pack":{"title":"DLC","is_dlc":true}}"#,
        );
        w(
            "gog_store/installed.json",
            r#"{"installed":[{"appName":"1207658924","install_path":"/jeux/Witcher3","is_dlc":false}]}"#,
        );
        w(
            "store_cache/gog_library.json",
            r#"{"games":[{"app_name":"1207658924","title":"The Witcher 3","art_cover":"https://images.gog.com/w3.jpg"}]}"#,
        );
        let games = installed_in(root);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert!(names.contains(&"Hades") && names.contains(&"The Witcher 3"));
        assert!(!names.contains(&"DLC"));
        let h = Heroic {
            root: Some(root.to_path_buf()),
        };
        assert_eq!(
            h.images("gog:1207658924").cover,
            vec![ImageRef::Url("https://images.gog.com/w3.jpg".into())]
        );
        assert_eq!(
            launch_uri("gog:12&x=1"),
            "heroic://launch?appName=12x1&runner=gog"
        );
    }
}
