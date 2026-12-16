//! Epic Games (Windows) : ancien **et** nouveau launcher.
//!
//! - Ancien : `%PROGRAMDATA%\Epic\EpicGamesLauncher\Data\Manifests\*.item`,
//!   secours `UnrealEngineLauncher\LauncherInstalled.dat`, jaquettes dans
//!   `Data\Catalog\catcache.bin` (JSON en base64).
//! - **Nouveau (2026)** : `%LOCALAPPDATA%\com.epicgames.eglv2` —
//!   `installations.jsonl` (la **dernière** ligne d'une installation fait foi),
//!   `cache/prod/catalog-cache.json`, `cache/prod/account/<compte>/library-cache.json`.
//! - Identifiant externe : `espace:article:application`, ce qu'il faut pour
//!   l'adresse `com.epicgames.launcher://apps/…?action=launch&silent=true`.
//!
//! Voir `docs/pieges-launchers.md` › Epic Games.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde_json::Value;

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running, json_text,
};
use crate::Result;
use crate::launch::ProcInfo;

const PROCESSES: &[&str] = &["epicgameslauncher.exe"];

#[derive(Default)]
pub struct Epic {
    /// Dossiers imposés (tests) : `ProgramData\Epic` et `com.epicgames.eglv2`.
    pub roots: Option<(PathBuf, PathBuf)>,
}

impl Epic {
    fn old_root(&self) -> PathBuf {
        if let Some((o, _)) = &self.roots {
            return o.clone();
        }
        let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".into());
        PathBuf::from(pd).join("Epic")
    }

    fn v2_root(&self) -> Option<PathBuf> {
        if let Some((_, n)) = &self.roots {
            return Some(n.clone());
        }
        if !cfg!(windows) {
            return None;
        }
        dirs::data_local_dir().map(|d| d.join("com.epicgames.eglv2"))
    }

    /// Infos de catalogue (anciennes et nouvelles), par identifiant d'article.
    fn catalog(&self) -> HashMap<String, CatalogItem> {
        let mut map = old_catalog(
            &self
                .old_root()
                .join("EpicGamesLauncher/Data/Catalog/catcache.bin"),
        );
        if let Some(v2) = self.v2_root() {
            map.extend(v2_catalog(&v2.join("cache/prod/catalog-cache.json")));
        }
        map
    }
}

/// Article du catalogue en cache.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogItem {
    pub title: String,
    pub cover: Option<String>,
    pub wide: Option<String>,
    pub logo: Option<String>,
    pub is_game: bool,
}

/// Identifiant externe et adresse de lancement.
pub fn external_id(ns: &str, item: &str, app: &str) -> String {
    format!("{ns}:{item}:{app}")
}

fn uri(external_id: &str, action: &str) -> String {
    // Seuls lettres, chiffres, « - », « _ », « . » et « : » sont gardés.
    let clean: String = external_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.:".contains(*c))
        .collect();
    format!(
        "com.epicgames.launcher://apps/{}?action={action}&silent=true",
        clean.replace(':', "%3A")
    )
}

fn item_info(v: &Value) -> CatalogItem {
    let images = v
        .get("keyImages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let image = |kinds: &[&str]| {
        kinds.iter().find_map(|k| {
            images.iter().find_map(|img| {
                (img.get("type").and_then(Value::as_str) == Some(*k))
                    .then(|| img.get("url").and_then(Value::as_str).map(str::to_string))
                    .flatten()
            })
        })
    };
    let paths: Vec<String> = v
        .get("categories")
        .and_then(Value::as_array)
        .map(|c| {
            c.iter()
                .filter_map(|x| x.get("path").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    // Extensions (DLC) et modules : pas des jeux.
    let is_dlc = v.get("mainGameItem").is_some_and(|m| !m.is_null());
    let is_game = !is_dlc
        && (paths.is_empty()
            || (paths.iter().any(|p| p == "games")
                && !paths.iter().any(|p| p.starts_with("addons"))));
    CatalogItem {
        title: v
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        cover: image(&["DieselGameBoxTall", "OfferImageTall"]),
        wide: image(&["DieselGameBox", "OfferImageWide"]),
        logo: image(&["DieselGameBoxLogo"]),
        is_game,
    }
}

/// Ancien catalogue : JSON encodé en base64.
pub fn old_catalog(path: &Path) -> HashMap<String, CatalogItem> {
    let mut map = HashMap::new();
    let Ok(raw) = std::fs::read(path) else {
        return map;
    };
    let raw: Vec<u8> = raw
        .into_iter()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&raw) else {
        return map;
    };
    let Ok(items) = serde_json::from_slice::<Vec<Value>>(&bytes) else {
        return map;
    };
    for item in items {
        if let Some(id) = item.get("id").and_then(Value::as_str) {
            map.insert(id.to_string(), item_info(&item));
        }
    }
    map
}

/// Nouveau catalogue : `{"items": {"<id>": {"item": {…}}}}`.
pub fn v2_catalog(path: &Path) -> HashMap<String, CatalogItem> {
    let mut map = HashMap::new();
    let Some(v) = json_text(path).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return map;
    };
    if let Some(items) = v.get("items").and_then(Value::as_object) {
        for (id, entry) in items {
            map.insert(id.clone(), item_info(entry.get("item").unwrap_or(entry)));
        }
    }
    map
}

/// Jeux des manifestes de l'ancien launcher.
pub fn scan_manifests(dir: &Path) -> Vec<(FoundGame, Option<PathBuf>)> {
    let mut out: Vec<(FoundGame, Option<PathBuf>)> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        let Some(v) = json_text(&p).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            log::info!("Epic : manifeste illisible {}", p.display());
            continue;
        };
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let (Some(app), Some(name), Some(ns), Some(item)) = (
            s("AppName"),
            s("DisplayName"),
            s("CatalogNamespace"),
            s("CatalogItemId"),
        ) else {
            continue;
        };
        if v.get("bIsIncompleteInstall").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(main) = s("MainGameAppName")
            && main != app
        {
            continue;
        }
        let cats: Vec<String> = v
            .get("AppCategories")
            .and_then(Value::as_array)
            .map(|c| {
                c.iter()
                    .filter_map(|x| x.as_str().map(str::to_lowercase))
                    .collect()
            })
            .unwrap_or_default();
        if !cats.is_empty() && !cats.iter().any(|c| c == "games") {
            continue;
        }
        let dir = s("InstallLocation").map(PathBuf::from);
        let exe = match (&dir, s("LaunchExecutable")) {
            (Some(d), Some(x)) => Some(d.join(x)),
            _ => None,
        };
        let id = external_id(&ns, &item, &app);
        if out.iter().any(|(g, _)| g.external_id == id) {
            continue;
        }
        out.push((
            FoundGame {
                external_id: id,
                name,
                install_dir: dir,
            },
            exe,
        ));
    }
    out
}

/// Secours de l'ancien launcher : `LauncherInstalled.dat`.
pub fn scan_installed_dat(path: &Path) -> Vec<FoundGame> {
    let Some(v) = json_text(path).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return Vec::new();
    };
    v.get("InstallationList")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let s = |k: &str| i.get(k).and_then(Value::as_str).map(str::to_string);
            let app = s("AppName")?;
            // Moteurs Unreal et outils : pas des jeux.
            if app.starts_with("UE_") {
                return None;
            }
            let dir = PathBuf::from(s("InstallLocation")?);
            let name = dir.file_name()?.to_string_lossy().to_string();
            Some(FoundGame {
                external_id: external_id(&s("NamespaceId")?, &s("ItemId")?, &app),
                name,
                install_dir: Some(dir),
            })
        })
        .collect()
}

/// Entrée de la bibliothèque du compte (nouveau launcher).
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryItem {
    pub external_id: String,
    pub item_id: String,
    pub title: String,
}

pub fn v2_library(root: &Path) -> Vec<LibraryItem> {
    let mut out: Vec<LibraryItem> = Vec::new();
    let Ok(accounts) = std::fs::read_dir(root.join("cache/prod/account")) else {
        return out;
    };
    for acc in accounts.flatten() {
        let Some(v) = json_text(&acc.path().join("library-cache.json"))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        else {
            continue;
        };
        for i in v
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if i.get("owned").and_then(Value::as_bool) == Some(false)
                || i.get("recordType").and_then(Value::as_str) != Some("APPLICATION")
            {
                continue;
            }
            let get = |k: &str| {
                i.pointer(&format!("/appId/{k}"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            };
            let (Some(ns), Some(item), Some(app)) =
                (get("namespaceId"), get("itemId"), get("appName"))
            else {
                continue;
            };
            let id = external_id(&ns, &item, &app);
            if out.iter().any(|x| x.external_id == id) {
                continue;
            }
            out.push(LibraryItem {
                title: i
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(&app)
                    .to_string(),
                external_id: id,
                item_id: item,
            });
        }
    }
    out
}

/// Jeux installés par le nouveau launcher.
pub fn scan_v2(
    root: &Path,
    catalog: &HashMap<String, CatalogItem>,
) -> Vec<(FoundGame, Option<PathBuf>)> {
    let Some(text) = json_text(&root.join("installations.jsonl")) else {
        return Vec::new();
    };
    let library = v2_library(root);
    // Une ligne par changement : la dernière ligne d'une installation fait foi.
    let mut last: Vec<(String, Value)> = Vec::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let Some(id) = v.get("installationId").and_then(Value::as_str) else {
            continue;
        };
        match last.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = v,
            None => last.push((id.to_string(), v)),
        }
    }
    let mut out = Vec::new();
    for (_, v) in last {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        if !flag("complete") || flag("removed") || flag("uninstalled") || flag("deleted") {
            continue;
        }
        let (Some(dir), Some(ns), Some(item), Some(app)) = (
            s("dir").map(PathBuf::from),
            s("namespace"),
            s("itemId"),
            s("artifactId"),
        ) else {
            continue;
        };
        let info = catalog.get(&item);
        if info.is_some_and(|i| !i.is_game) {
            continue;
        }
        let id = external_id(&ns, &item, &app);
        let name = library
            .iter()
            .find(|l| l.external_id == id)
            .map(|l| l.title.clone())
            .or_else(|| info.map(|i| i.title.clone()).filter(|t| !t.is_empty()))
            .or_else(|| dir.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| app.clone());
        let exe = s("launchExecutable").map(|x| dir.join(x));
        out.push((
            FoundGame {
                external_id: id,
                name,
                install_dir: Some(dir),
            },
            exe,
        ));
    }
    out
}

impl Epic {
    /// Tous les jeux installés (ancien + nouveau launcher), avec l'exécutable lancé.
    fn installed(&self) -> Vec<(FoundGame, Option<PathBuf>)> {
        let data = self.old_root();
        let mut games = scan_manifests(&data.join("EpicGamesLauncher/Data/Manifests"));
        for g in scan_installed_dat(&data.join("UnrealEngineLauncher/LauncherInstalled.dat")) {
            if !games.iter().any(|(x, _)| x.external_id == g.external_id) {
                games.push((g, None));
            }
        }
        if let Some(v2) = self.v2_root() {
            let catalog = v2_catalog(&v2.join("cache/prod/catalog-cache.json"));
            for (g, exe) in scan_v2(&v2, &catalog) {
                if !games.iter().any(|(x, _)| x.external_id == g.external_id) {
                    games.push((g, exe));
                }
            }
        }
        games.retain(|(g, _)| g.install_dir.as_ref().is_some_and(|d| d.is_dir()));
        games
    }
}

impl Integration for Epic {
    fn key(&self) -> &'static str {
        "epic"
    }
    fn name(&self) -> &'static str {
        "Epic Games"
    }
    fn detect(&self) -> Option<PathBuf> {
        let old = self.old_root().join("EpicGamesLauncher");
        if old.is_dir() {
            return Some(old);
        }
        self.v2_root().filter(|d| d.is_dir())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut games: Vec<FoundGame> = self.installed().into_iter().map(|(g, _)| g).collect();
        games.sort_by_key(|g| g.name.to_lowercase());
        Ok(games)
    }
    fn owned(&self, _opts: &Options, _secret: Option<&str>) -> Result<Vec<FoundGame>> {
        let Some(v2) = self.v2_root() else {
            return Ok(Vec::new());
        };
        let catalog = self.catalog();
        Ok(v2_library(&v2)
            .into_iter()
            .filter(|l| catalog.get(&l.item_id).is_none_or(|c| c.is_game))
            .map(|l| FoundGame {
                external_id: l.external_id,
                name: l.title,
                install_dir: None,
            })
            .collect())
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        LaunchTarget::Uri(uri(external_id, "launch"))
    }
    fn install(&self, external_id: &str) -> Option<LaunchTarget> {
        Some(LaunchTarget::Uri(uri(external_id, "install")))
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, PROCESSES)
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec![
            "EpicGamesLauncher.exe".into(),
        ]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        let item = external_id.split(':').nth(1).unwrap_or_default();
        if let Some(c) = self.catalog().get(item) {
            out.cover.extend(c.cover.clone().map(ImageRef::Url));
            out.background.extend(c.wide.clone().map(ImageRef::Url));
            out.logo.extend(c.logo.clone().map(ImageRef::Url));
        }
        // Icône : celle de l'exécutable lancé par Epic.
        if let Some((_, Some(exe))) = self
            .installed()
            .into_iter()
            .find(|(g, _)| g.external_id == external_id)
            && exe.is_file()
        {
            out.icon.push(ImageRef::File(exe));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn ancien_et_nouveau_launcher() {
        let t = tempfile::tempdir().unwrap();
        let old = t.path().join("Epic");
        let v2 = t.path().join("eglv2");
        let fortnite = t.path().join("Jeux/Fortnite");
        let rct = t.path().join("Jeux/RCT3");
        let dlc = t.path().join("Jeux/DLC");
        for d in [&fortnite, &rct, &dlc] {
            std::fs::create_dir_all(d).unwrap();
        }
        let esc = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        // Ancien : un jeu, un DLC, un manifeste incomplet ; BOM au début.
        write(
            &old.join("EpicGamesLauncher/Data/Manifests/A.item"),
            &format!(
                "\u{feff}{{\"AppName\":\"Fortnite\",\"DisplayName\":\"Fortnite\",\"CatalogNamespace\":\"fn\",\"CatalogItemId\":\"4fe7\",\"InstallLocation\":\"{}\",\"LaunchExecutable\":\"FortniteLauncher.exe\",\"AppCategories\":[\"public\",\"games\",\"applications\"]}}",
                esc(&fortnite)
            ),
        );
        write(
            &old.join("EpicGamesLauncher/Data/Manifests/B.item"),
            &format!(
                "{{\"AppName\":\"Pack\",\"DisplayName\":\"Pack\",\"CatalogNamespace\":\"fn\",\"CatalogItemId\":\"x\",\"MainGameAppName\":\"Fortnite\",\"InstallLocation\":\"{}\"}}",
                esc(&dlc)
            ),
        );
        write(
            &old.join("EpicGamesLauncher/Data/Manifests/C.item"),
            "{\"AppName\":\"Z\",\"DisplayName\":\"Z\",\"CatalogNamespace\":\"z\",\"CatalogItemId\":\"z\",\"bIsIncompleteInstall\":true}",
        );
        // Nouveau : dernière ligne qui fait foi, bibliothèque, catalogue.
        write(
            &v2.join("installations.jsonl"),
            &format!(
                "{{\"version\":1}}\n{{\"installationId\":\"9B\",\"complete\":false,\"dir\":\"{d}\",\"namespace\":\"f01b\",\"itemId\":\"df38\",\"artifactId\":\"281a\"}}\n{{\"installationId\":\"9B\",\"complete\":true,\"dir\":\"{d}\",\"namespace\":\"f01b\",\"itemId\":\"df38\",\"artifactId\":\"281a\",\"launchExecutable\":\"RCT3.exe\"}}\n",
                d = esc(&rct)
            ),
        );
        write(
            &v2.join("cache/prod/account/0fa6/library-cache.json"),
            r#"{"items":[
              {"appId":{"namespaceId":"f01b","itemId":"df38","appName":"281a"},"recordType":"APPLICATION","title":"RollerCoaster Tycoon® 3","owned":true},
              {"appId":{"namespaceId":"jaguar","itemId":"3257","appName":"Jaguar"},"recordType":"APPLICATION","title":"Subnautica","owned":true},
              {"appId":{"namespaceId":"a","itemId":"b","appName":"c"},"recordType":"ADDON","title":"Extension","owned":true}]}"#,
        );
        write(
            &v2.join("cache/prod/catalog-cache.json"),
            r#"{"items":{"3257":{"item":{"title":"Subnautica","keyImages":[{"type":"DieselGameBoxTall","url":"https://cdn1.epicgames.com/sn_tall"},{"type":"DieselGameBox","url":"https://cdn1.epicgames.com/sn_wide"}],"categories":[{"path":"games"}],"mainGameItem":null}}}}"#,
        );
        let epic = Epic {
            roots: Some((old, v2)),
        };
        let games = epic.scan(&Options::new()).unwrap();
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Fortnite", "RollerCoaster Tycoon® 3"]);
        assert_eq!(games[1].external_id, "f01b:df38:281a");
        assert_eq!(
            epic.launch("f01b:df38:281a"),
            LaunchTarget::Uri(
                "com.epicgames.launcher://apps/f01b%3Adf38%3A281a?action=launch&silent=true".into()
            )
        );
        // Jeux possédés : Subnautica (non installé) ; l'extension est écartée.
        let owned = epic.owned(&Options::new(), None).unwrap();
        assert!(owned.iter().any(|g| g.name == "Subnautica"));
        assert!(!owned.iter().any(|g| g.name == "Extension"));
        let imgs = epic.images("jaguar:3257:Jaguar");
        assert_eq!(
            imgs.cover,
            vec![ImageRef::Url("https://cdn1.epicgames.com/sn_tall".into())]
        );
        assert_eq!(imgs.background.len(), 1);
        // Identifiant piégé : caractères retirés.
        assert_eq!(
            uri("a:b:c&x=\"y", "install"),
            "com.epicgames.launcher://apps/a%3Ab%3Acxy?action=install&silent=true"
        );
    }
}
