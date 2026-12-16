//! Riot Games (Windows) : League of Legends, VALORANT, Legends of Runeterra…
//!
//! - Jeux : `%PROGRAMDATA%\Riot Games\Metadata\<produit>.<branche>\<produit>.<branche>.product_settings.yaml`
//!   (clé `product_install_full_path`). Le client Riot lui-même est écarté.
//! - Lancement : `RiotClientServices.exe --launch-product=<produit> --launch-patchline=<branche>`.
//! - Compagnon : **Porofessor** (version autonome, Overwolf ou raccourci),
//!   démarré avec League of Legends et/ou TFT au choix — jamais avec VALORANT,
//!   qu'il ne prend pas en charge. Seule la version autonome peut être fermée
//!   à la fin sans toucher à autre chose.

use std::path::{Path, PathBuf};

use super::{
    Companion, FoundGame, Integration, LaunchTarget, Options, SettingDecl, any_running, option,
};
use crate::Result;
use crate::launch::ProcInfo;

const PROCESSES: &[&str] = &[
    "riotclientservices.exe",
    "riot client.exe",
    "riotclientux.exe",
];

/// Identifiant de Porofessor dans Overwolf.
pub const OVERWOLF_APP_ID: &str = "pibhbkkgefgheeglaeemkkfjlhidhcedalapdggh";

#[derive(Default)]
pub struct Riot {
    /// Dossier imposé (tests) : `ProgramData\Riot Games`.
    pub data: Option<PathBuf>,
}

impl Riot {
    fn data_dir(&self) -> PathBuf {
        if let Some(d) = &self.data {
            return d.clone();
        }
        let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".into());
        PathBuf::from(pd).join("Riot Games")
    }
}

/// Nom affiché d'un produit Riot.
pub fn product_name(product: &str) -> String {
    match product {
        "league_of_legends" => "League of Legends".into(),
        "valorant" => "VALORANT".into(),
        "bacon" => "Legends of Runeterra".into(),
        "lion" => "2XKO".into(),
        "tft" | "teamfight_tactics" => "Teamfight Tactics".into(),
        other => other
            .split('_')
            .map(|w| {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Valeur d'une clé simple d'un fichier YAML (`cle: "valeur"`).
fn yaml_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(key)?.strip_prefix(':')?;
        let v = rest.trim().trim_matches('"').trim_matches('\'').to_string();
        (!v.is_empty()).then_some(v)
    })
}

/// RiotClientServices.exe (RiotClientInstalls.json, sinon emplacement par défaut).
pub fn client_services(data: &Path) -> PathBuf {
    if let Some(text) = super::json_text(&data.join("RiotClientInstalls.json"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
    {
        for key in ["rc_default", "rc_live", "rc_beta"] {
            if let Some(p) = v.get(key).and_then(|x| x.as_str()) {
                let p = PathBuf::from(p);
                if p.is_file() {
                    return p;
                }
            }
        }
    }
    PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe")
}

pub fn scan_in(data: &Path) -> Vec<FoundGame> {
    let mut games = Vec::new();
    let Ok(rd) = std::fs::read_dir(data.join("Metadata")) else {
        return games;
    };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        let Some((product, patchline)) = folder.split_once('.') else {
            continue;
        };
        // Le client Riot n'est pas un jeu.
        if product == "riot_client" {
            continue;
        }
        let settings = e.path().join(format!("{folder}.product_settings.yaml"));
        let Ok(text) = std::fs::read_to_string(&settings) else {
            continue;
        };
        let Some(install) = yaml_value(&text, "product_install_full_path").map(PathBuf::from)
        else {
            continue;
        };
        let mut name = product_name(product);
        if patchline != "live" {
            name = format!("{name} ({patchline})");
        }
        games.push(FoundGame {
            external_id: folder,
            name,
            install_dir: Some(install),
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// Jeu concerné par Porofessor : « lol », « tft », ou aucun.
pub fn porofessor_game(external_id: &str) -> Option<&'static str> {
    let product = external_id.split('.').next().unwrap_or_default();
    match product {
        "league_of_legends" => Some("lol"),
        p if p.starts_with("tft") || p.starts_with("teamfight") => Some("tft"),
        _ => None,
    }
}

/// Version de Porofessor trouvée.
#[derive(Clone, Debug, PartialEq)]
pub enum Porofessor {
    Standalone(PathBuf),
    Overwolf(PathBuf),
    Shortcut(PathBuf),
}

impl Porofessor {
    pub fn label(&self) -> &'static str {
        match self {
            Porofessor::Standalone(_) => "version autonome",
            Porofessor::Overwolf(_) => "version Overwolf",
            Porofessor::Shortcut(_) => "raccourci",
        }
    }

    pub fn path(&self) -> &Path {
        match self {
            Porofessor::Standalone(p) | Porofessor::Overwolf(p) | Porofessor::Shortcut(p) => p,
        }
    }
}

fn is_porofessor_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("porofessor") && !n.contains("uninstall")
}

/// Exécutable Porofessor dans un dossier ou ses sous-dossiers directs.
pub fn find_exe_in(dir: &Path) -> Option<PathBuf> {
    let mut dirs = vec![dir.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(dir) {
        dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    dirs.iter().find_map(|d| {
        std::fs::read_dir(d).ok()?.flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            (e.path().is_file()
                && name.to_lowercase().ends_with(".exe")
                && is_porofessor_name(&name))
            .then(|| e.path())
        })
    })
}

/// Cherche Porofessor : version autonome, Overwolf, puis raccourci.
pub fn find_porofessor() -> Option<Porofessor> {
    if !cfg!(windows) {
        return None;
    }
    let mut roots = Vec::new();
    if let Some(local) = dirs::data_local_dir() {
        roots.push(local.join("Programs"));
        roots.push(local.clone());
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(p) = std::env::var(var) {
            roots.push(PathBuf::from(p));
        }
    }
    for root in &roots {
        let Ok(rd) = std::fs::read_dir(root) else {
            continue;
        };
        for e in rd.flatten() {
            if e.file_name()
                .to_string_lossy()
                .to_lowercase()
                .contains("porofessor")
                && e.path().is_dir()
                && let Some(exe) = find_exe_in(&e.path())
            {
                return Some(Porofessor::Standalone(exe));
            }
        }
    }
    let in_overwolf = dirs::data_local_dir()
        .map(|d| d.join("Overwolf/Extensions").join(OVERWOLF_APP_ID))
        .is_some_and(|d| d.is_dir());
    if in_overwolf
        && let Some(launcher) = ["ProgramFiles(x86)", "ProgramFiles"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .map(|p| PathBuf::from(p).join("Overwolf/OverwolfLauncher.exe"))
            .find(|p| p.is_file())
    {
        return Some(Porofessor::Overwolf(launcher));
    }
    let mut places = Vec::new();
    places.extend(dirs::desktop_dir());
    if let Some(d) = dirs::data_dir() {
        places.push(d.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    for place in places {
        let mut dirs = vec![place.clone()];
        if let Ok(rd) = std::fs::read_dir(&place) {
            dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
        for d in dirs {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if is_porofessor_name(&name) && name.to_lowercase().ends_with(".lnk") {
                    return Some(Porofessor::Shortcut(e.path()));
                }
            }
        }
    }
    None
}

/// Compagnon Porofessor pour un jeu, selon les réglages. `close_overwolf` :
/// fermer aussi Overwolf à la fin (il ferme toutes ses applications).
pub fn porofessor_companion(
    found: &Porofessor,
    game: &str,
    on_lol: bool,
    on_tft: bool,
    close: bool,
    close_overwolf: bool,
) -> Option<Companion> {
    let wanted = match game {
        "lol" => on_lol,
        "tft" => on_tft,
        _ => false,
    };
    if !wanted {
        return None;
    }
    Some(match found {
        Porofessor::Standalone(exe) => Companion {
            name: "Porofessor".into(),
            target: LaunchTarget::Program {
                program: exe.clone(),
                args: Vec::new(),
                raw: false,
            },
            process: exe.file_name().map(|n| n.to_string_lossy().to_lowercase()),
            close_at_end: close,
        },
        Porofessor::Overwolf(launcher) => Companion {
            name: "Porofessor".into(),
            target: LaunchTarget::Program {
                program: launcher.clone(),
                args: vec![
                    "-launchapp".into(),
                    OVERWOLF_APP_ID.into(),
                    "-from-desktop".into(),
                ],
                raw: false,
            },
            process: Some("overwolf.exe".into()),
            close_at_end: close_overwolf,
        },
        // Raccourci : il ouvre en général la version autonome, nommée Porofessor.
        Porofessor::Shortcut(lnk) => Companion {
            name: "Porofessor".into(),
            target: LaunchTarget::Uri(lnk.to_string_lossy().into_owned()),
            process: Some("porofessor.exe".into()),
            close_at_end: close,
        },
    })
}

impl Integration for Riot {
    fn key(&self) -> &'static str {
        "riot"
    }
    fn name(&self) -> &'static str {
        "Riot Games"
    }
    fn detect(&self) -> Option<PathBuf> {
        let d = self.data_dir();
        (cfg!(windows) || self.data.is_some())
            .then_some(d)
            .filter(|d| d.join("Metadata").is_dir())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        Ok(scan_in(&self.data_dir())
            .into_iter()
            .filter(|g| g.install_dir.as_ref().is_some_and(|d| d.is_dir()))
            .collect())
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let clean = |s: &str| -> String {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect()
        };
        let (product, patchline) = external_id.split_once('.').unwrap_or((external_id, "live"));
        LaunchTarget::Program {
            program: client_services(&self.data_dir()),
            args: vec![
                format!("--launch-product={}", clean(product)),
                format!("--launch-patchline={}", clean(patchline)),
            ],
            raw: false,
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, PROCESSES)
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec![
            "RiotClientServices.exe".into(),
            "Riot Client.exe".into(),
        ]))
    }
    fn settings(&self) -> Vec<SettingDecl> {
        vec![
            SettingDecl {
                key: "porofessor",
                title: "Démarrer Porofessor avec mes parties",
                hint: "Aide en jeu (version autonome, Overwolf ou raccourci, trouvée toute seule). Pas avec VALORANT, qu’il ne prend pas en charge.",
                default: false,
            },
            SettingDecl {
                key: "porofessor_lol",
                title: "Porofessor avec League of Legends",
                hint: "",
                default: true,
            },
            SettingDecl {
                key: "porofessor_tft",
                title: "Porofessor avec Teamfight Tactics",
                hint: "TFT se lance depuis le client League of Legends : s’il n’a pas d’entrée à part, c’est le réglage League of Legends qui compte.",
                default: true,
            },
            SettingDecl {
                key: "porofessor_close",
                title: "Fermer Porofessor à la fin de la partie",
                hint: "Version autonome (ou raccourci) : fermée avec ses processus.",
                default: true,
            },
            SettingDecl {
                key: "porofessor_close_overwolf",
                title: "Fermer aussi Overwolf à la fin (version Overwolf)",
                hint: "Ferme Overwolf entier, donc ses autres applications aussi.",
                default: false,
            },
        ]
    }
    fn companions(&self, external_id: &str, opts: &Options) -> Vec<Companion> {
        let decls = self.settings();
        if !option(&decls, opts, "porofessor") {
            return Vec::new();
        }
        let Some(game) = porofessor_game(external_id) else {
            return Vec::new();
        };
        let Some(found) = find_porofessor() else {
            log::info!("Porofessor introuvable : pas de compagnon");
            return Vec::new();
        };
        porofessor_companion(
            &found,
            game,
            option(&decls, opts, "porofessor_lol"),
            option(&decls, opts, "porofessor_tft"),
            option(&decls, opts, "porofessor_close"),
            option(&decls, opts, "porofessor_close_overwolf"),
        )
        .into_iter()
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jeux_riot() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("Riot Games");
        let install = t.path().join("League of Legends");
        std::fs::create_dir_all(&install).unwrap();
        for (folder, path) in [
            (
                "league_of_legends.live",
                install.to_string_lossy().to_string(),
            ),
            ("valorant.live", "C:/nexiste/pas".to_string()),
            ("riot_client", "C:/Riot".to_string()),
        ] {
            let d = data.join("Metadata").join(folder);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join(format!("{folder}.product_settings.yaml")),
                format!("product_install_full_path: \"{path}\"\nproduct_install_root: \"C:/\"\n"),
            )
            .unwrap();
        }
        let riot = Riot {
            data: Some(data.clone()),
        };
        let games = riot.scan(&Options::new()).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "League of Legends");
        assert_eq!(games[0].external_id, "league_of_legends.live");
        match riot.launch("league_of_legends.live") {
            LaunchTarget::Program { args, .. } => assert_eq!(
                args,
                vec![
                    "--launch-product=league_of_legends".to_string(),
                    "--launch-patchline=live".to_string()
                ]
            ),
            other => panic!("{other:?}"),
        }
        assert_eq!(product_name("new_game"), "New Game");
    }

    #[test]
    fn porofessor_seulement_lol_et_tft() {
        assert_eq!(porofessor_game("league_of_legends.live"), Some("lol"));
        assert_eq!(porofessor_game("tft.live"), Some("tft"));
        assert_eq!(porofessor_game("valorant.live"), None);
        let found = Porofessor::Standalone(PathBuf::from("C:/P/Porofessor.exe"));
        let c = porofessor_companion(&found, "lol", true, false, true, false).unwrap();
        assert_eq!(c.process.as_deref(), Some("porofessor.exe"));
        assert!(c.close_at_end);
        assert!(porofessor_companion(&found, "tft", true, false, true, false).is_none());
        // Overwolf : fermé seulement si l’option le demande.
        let ow = Porofessor::Overwolf(PathBuf::from("C:/O/OverwolfLauncher.exe"));
        assert!(
            !porofessor_companion(&ow, "tft", false, true, true, false)
                .unwrap()
                .close_at_end
        );
        let ow_close = porofessor_companion(&ow, "tft", false, true, true, true).unwrap();
        assert!(ow_close.close_at_end);
        assert_eq!(ow_close.process.as_deref(), Some("overwolf.exe"));
        let riot = Riot::default();
        // Réglage principal coupé : aucun compagnon.
        assert!(
            riot.companions("league_of_legends.live", &Options::new())
                .is_empty()
        );
    }
}
