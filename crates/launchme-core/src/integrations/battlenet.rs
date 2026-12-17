//! Battle.net (Windows) : jeux Blizzard et Activision.
//!
//! - Jeux : entrées « Ajouter ou supprimer des programmes » dont la
//!   désinstallation est `Blizzard Uninstaller.exe … --uid=<identifiant>`.
//!   **L'application Battle.net s'y inscrit aussi** (`--uid=battle.net`) :
//!   ce n'est pas un jeu, elle est écartée.
//! - Lancement : `Battle.net.exe --exec="launch <code>"`, argument transmis
//!   **tel quel** (sinon Rust le met entre guillemets et Battle.net l'ignore).
//! - **Battle.net fermé** : il s'ouvre sur la page du jeu sans le lancer. On
//!   l'ouvre donc d'abord, on attend son processus (60 s au plus), on laisse
//!   ~8 s de connexion au compte, **puis** on envoie la commande.
//!
//! Voir `docs/pieges-launchers.md` › Battle.net.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{FoundGame, Integration, LaunchTarget, Options, any_running};
use crate::launch::ProcInfo;
use crate::{Error, Result};

/// Entrée de « Ajouter ou supprimer des programmes ».
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Nom de la clé de registre (`Uplay Install 5266`…).
    pub key: String,
    pub name: String,
    pub install_dir: Option<PathBuf>,
    pub uninstall: String,
}

const PROCESSES: &[&str] = &["battle.net.exe"];

/// Identifiant d'installation (`--uid=`) → code du jeu pour `--exec="launch <code>"`.
pub fn product_code(uid: &str) -> Option<&'static str> {
    Some(match uid.to_lowercase().as_str() {
        "prometheus" => "Pro",
        "wow" => "WoW",
        "wow_classic" | "wow_classic_era" => "WoWC",
        "diablo3" => "D3",
        "fenris" => "Fen",
        "osi" => "OSI",
        "anbs" => "ANBS",
        "hs_beta" => "WTCG",
        "heroes" => "Hero",
        "s2" => "S2",
        "s1" => "S1",
        "w3" => "W3",
        "viper" => "VIPR",
        "odin" => "ODIN",
        "zeus" => "ZEUS",
        "fore" => "FORE",
        "auks" => "AUKS",
        "wlby" => "WLBY",
        "lazarus" => "LAZR",
        "rtro" => "RTRO",
        "aqua" => "AQUA",
        "gryphon" => "GRY",
        _ => return None,
    })
}

/// Valeur d'un argument `--cle=valeur` (guillemets acceptés) d'une ligne de commande.
pub fn arg_value(cmd: &str, prefix: &str) -> Option<String> {
    let lower = cmd.to_lowercase();
    let start = lower.find(&prefix.to_lowercase())? + prefix.len();
    let rest = &cmd[start..];
    let rest = rest.strip_prefix('"').unwrap_or(rest);
    let end = rest
        .find(|c: char| c == '"' || c.is_whitespace())
        .unwrap_or(rest.len());
    let v = rest[..end].trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// Identifiant d'un jeu Battle.net, ou `None` (autre programme, ou l'application Battle.net).
pub fn game_uid(e: &Entry) -> Option<String> {
    let u = e.uninstall.to_lowercase();
    if !u.contains("blizzard uninstaller") && !u.contains("battle.net") {
        return None;
    }
    if e.name.eq_ignore_ascii_case("Battle.net") {
        return None;
    }
    let uid = arg_value(&e.uninstall, "--uid=")?;
    let lower = uid.to_lowercase();
    if lower == "battle.net" || lower == "bna" || lower.starts_with("battle.net") {
        return None;
    }
    Some(uid)
}

/// Jeux trouvés parmi les entrées (identifiant externe : le code du jeu).
pub fn games_from(entries: &[Entry]) -> Vec<FoundGame> {
    let mut games: Vec<FoundGame> = Vec::new();
    for e in entries {
        let Some(uid) = game_uid(e) else { continue };
        let Some(code) = product_code(&uid) else {
            log::info!("Battle.net : jeu inconnu « {} » ({uid}), ignoré", e.name);
            continue;
        };
        if games.iter().any(|g| g.external_id == code) {
            continue;
        }
        games.push(FoundGame {
            external_id: code.to_string(),
            name: e.name.clone(),
            install_dir: e.install_dir.clone(),
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// Battle.net.exe : entrée « Battle.net » du registre, sinon dossier par défaut.
pub fn client_from(entries: &[Entry]) -> Option<PathBuf> {
    let from_registry = entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("Battle.net"))
        .and_then(|e| e.install_dir.clone())
        .map(|d| d.join("Battle.net.exe"));
    let default = std::env::var("ProgramFiles(x86)")
        .map(|p| PathBuf::from(p).join("Battle.net").join("Battle.net.exe"))
        .ok();
    [from_registry, default]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
}

fn entries() -> Vec<Entry> {
    #[cfg(windows)]
    {
        super::uninstall::entries()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Commande de lancement d'un jeu, Battle.net déjà ouvert.
pub fn exec_command(client: &Path, code: &str) -> LaunchTarget {
    LaunchTarget::Program {
        program: client.to_path_buf(),
        args: vec![format!("--exec=\"launch {code}\"")],
        raw: true,
    }
}

/// Un programme du jeu tourne-t-il (exécutable dans son dossier d'installation) ?
/// Sert à vérifier que Battle.net a bien lancé le jeu, et pas seulement sa page.
pub fn game_running(procs: &[ProcInfo], install_dir: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    let mut dir = norm(install_dir);
    if dir.is_empty() {
        return false;
    }
    if !dir.ends_with('/') {
        dir.push('/');
    }
    procs
        .iter()
        .filter_map(|p| p.exe.as_deref())
        .any(|exe| norm(exe).starts_with(&dir))
}

/// Envois de la commande de lancement au plus, et attente du jeu après chacun.
const LAUNCH_ATTEMPTS: u32 = 3;
const LAUNCH_WAIT_SECS: u32 = 25;

fn running() -> bool {
    sysinfo::System::new()
        .map(|mut sys| any_running(&crate::launch::snapshot(&mut sys), PROCESSES))
        .unwrap_or(false)
}

pub struct BattleNet;

impl Integration for BattleNet {
    fn key(&self) -> &'static str {
        "battlenet"
    }
    fn name(&self) -> &'static str {
        "Battle.net"
    }
    fn detect(&self) -> Option<PathBuf> {
        client_from(&entries())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        Ok(games_from(&entries()))
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let client = self
            .detect()
            .unwrap_or_else(|| PathBuf::from("Battle.net.exe"));
        // Le code vient de la base : lettres et chiffres seulement.
        let code: String = external_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        exec_command(&client, &code)
    }
    fn start(&self, external_id: &str, _args: &str) -> Result<()> {
        let client = self
            .detect()
            .ok_or_else(|| Error::MissingPath(PathBuf::from("Battle.net.exe")))?;
        if !running() {
            log::info!("Battle.net fermé : ouverture, puis attente avant le lancement");
            LaunchTarget::Program {
                program: client.clone(),
                args: Vec::new(),
                raw: false,
            }
            .run()?;
            let mut waited = 0;
            while !running() && waited < 60 {
                std::thread::sleep(Duration::from_secs(1));
                waited += 1;
            }
            // Le temps de se connecter au compte : sinon il ignore la commande.
            std::thread::sleep(Duration::from_secs(8));
        }
        // Battle.net encore occupé (connexion, mise à jour) ignore la commande et
        // n'affiche que la page du jeu : on vérifie que le jeu démarre, sinon on
        // renvoie la commande. Sans dossier connu, un seul envoi.
        let dir = games_from(&entries())
            .into_iter()
            .find(|g| g.external_id == external_id)
            .and_then(|g| g.install_dir);
        for attempt in 1..=LAUNCH_ATTEMPTS {
            self.launch(external_id).run()?;
            let Some(dir) = dir.as_deref() else {
                return Ok(());
            };
            let Ok(mut sys) = sysinfo::System::new() else {
                return Ok(());
            };
            for _ in 0..LAUNCH_WAIT_SECS {
                std::thread::sleep(Duration::from_secs(1));
                if game_running(&crate::launch::snapshot(&mut sys), dir) {
                    log::info!("Battle.net : jeu démarré (envoi {attempt})");
                    return Ok(());
                }
            }
            log::warn!(
                "Battle.net : le jeu n'a pas démarré après l'envoi {attempt}/{LAUNCH_ATTEMPTS}"
            );
        }
        Ok(())
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, PROCESSES)
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["Battle.net.exe".into()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc_at(exe: &str) -> ProcInfo {
        ProcInfo {
            pid: 1,
            parent: None,
            exe: Some(PathBuf::from(exe)),
            start: 0,
            cmd: String::new(),
            name: String::new(),
        }
    }

    #[test]
    fn jeu_demarre_dans_son_dossier() {
        let dir = Path::new(r"C:\Program Files (x86)\Overwatch");
        // Battle.net seul : le jeu n'a pas démarré.
        let bnet = [proc_at(r"C:\Program Files (x86)\Battle.net\Battle.net.exe")];
        assert!(!game_running(&bnet, dir));
        // Exécutable du jeu (casse et séparateurs différents).
        let game = [proc_at(
            "c:/program files (x86)/overwatch/_retail_/Overwatch.exe",
        )];
        assert!(game_running(&game, dir));
        // Dossier voisin au nom proche : pas le jeu.
        let other = [proc_at(r"C:\Program Files (x86)\Overwatch 2 Tools\x.exe")];
        assert!(!game_running(&other, dir));
        assert!(!game_running(&game, Path::new("")));
    }

    fn e(name: &str, uninstall: &str) -> Entry {
        Entry {
            key: String::new(),
            name: name.into(),
            install_dir: Some(PathBuf::from(format!("C:/Jeux/{name}"))),
            uninstall: uninstall.into(),
        }
    }

    #[test]
    fn jeux_et_application_ecartee() {
        let list = vec![
            e(
                "Battle.net",
                r#""C:\Program Files (x86)\Battle.net\Battle.net Launcher.exe" --uid=battle.net"#,
            ),
            e(
                "Overwatch",
                r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=frFR --uid=prometheus --displayname="Overwatch""#,
            ),
            e(
                "Diablo IV",
                r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --uid="fenris""#,
            ),
            e(
                "Jeu inconnu",
                r#""…\Blizzard Uninstaller.exe" --uid=nouveau"#,
            ),
            e("Steam", r#""C:\Program Files (x86)\Steam\uninstall.exe""#),
        ];
        let games = games_from(&list);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Diablo IV", "Overwatch"]);
        assert_eq!(games[1].external_id, "Pro");
        assert_eq!(games[0].external_id, "Fen");
    }

    #[test]
    fn commande_exacte() {
        let t = exec_command(Path::new("C:/B/Battle.net.exe"), "Pro");
        assert_eq!(
            t,
            LaunchTarget::Program {
                program: PathBuf::from("C:/B/Battle.net.exe"),
                args: vec!["--exec=\"launch Pro\"".into()],
                raw: true
            }
        );
        // Code venu de la base : rien d'autre que des lettres et des chiffres.
        match BattleNet.launch("Pro\" & calc") {
            LaunchTarget::Program { args, .. } => {
                assert_eq!(args, vec!["--exec=\"launch Procalc\"".to_string()])
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(arg_value("x --UID=wow y", "--uid="), Some("wow".into()));
    }
}
