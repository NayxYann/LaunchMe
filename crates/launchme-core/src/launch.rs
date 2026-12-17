//! Lancement d'un élément et suivi de ses processus.
//!
//! - Le programme est lancé **sans shell** : le nom et les arguments ne sont
//!   jamais interprétés, aucune injection possible.
//! - Le suivi garde l'ensemble des processus du jeu : le processus lancé, ses
//!   descendants, et les programmes démarrés ensuite depuis le dossier du jeu
//!   (cas d'un petit lanceur qui démarre le vrai jeu puis se ferme). Le jeu est
//!   considéré fermé quand plus aucun de ces processus ne tourne.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::model::Item;
use crate::{Error, Result};

/// Ce qu'il faut exécuter pour lancer un élément.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub workdir: Option<PathBuf>,
}

impl LaunchPlan {
    /// Plan d'un élément ajouté à la main. Erreur claire si le programme a disparu.
    pub fn for_item(item: &Item) -> Result<Self> {
        let program = item
            .exe
            .clone()
            .ok_or_else(|| Error::MissingPath(PathBuf::new()))?;
        if !program.is_file() {
            return Err(Error::MissingPath(program));
        }
        let workdir = item
            .workdir
            .clone()
            .filter(|d| d.is_dir())
            .or_else(|| program.parent().map(Path::to_path_buf));
        Ok(Self {
            program,
            args: split_args(&item.args),
            workdir,
        })
    }

    /// Démarre le programme et renvoie l'identifiant de son processus.
    pub fn spawn(&self) -> Result<u32> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        if let Some(dir) = &self.workdir {
            cmd.current_dir(dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Groupe de processus à part : un Ctrl+C ou la fermeture de LaunchMe
            // n'est pas transmis au jeu.
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
        }
        let mut child = cmd.spawn()?;
        let pid = child.id();
        // On attend le processus dans un fil à part pour qu'il ne reste pas
        // « zombie » une fois fermé (sinon il paraîtrait toujours en cours).
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(pid)
    }
}

/// Découpe une ligne d'arguments en respectant les guillemets :
/// `-w "C:\Mes jeux\rom.iso" --plein-ecran` → 3 arguments.
pub fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for c in line.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    out.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        out.push(cur);
    }
    out
}

/// Un processus tel que vu par le suivi.
#[derive(Clone, Debug)]
pub struct ProcInfo {
    pub pid: u32,
    pub parent: Option<u32>,
    pub exe: Option<PathBuf>,
    /// Démarrage, en secondes depuis l'époque Unix.
    pub start: u64,
    /// Ligne de commande (utile pour les jeux lancés par Proton/Wine, dont
    /// l'exécutable est celui de Wine).
    pub cmd: String,
    /// Nom donné par le système, en minuscules. Sous Linux, celui d'un script
    /// (Lutris : `lutris`, alors que l'exécutable est `python3`), limité à
    /// 15 caractères.
    pub name: String,
}

/// Suit les processus d'un jeu lancé.
pub struct Tracker {
    known: HashSet<u32>,
    program: PathBuf,
    /// Dossier du jeu, sauf si c'est un dossier système (trop large), sous sa
    /// forme donnée et sous son chemin réel (liens résolus : sous Linux, Steam
    /// est souvent vu par `~/.steam/steam`, le jeu tourne depuis
    /// `~/.local/share/Steam`).
    game_dirs: Vec<PathBuf>,
    /// Les mêmes dossiers, tels qu'ils peuvent apparaître dans une ligne de commande.
    dirs_in_cmd: Vec<String>,
    launched_at: u64,
}

/// Chemin normalisé pour comparer des lignes de commande : minuscules,
/// séparateurs `/`, sans lecteur `z:` ajouté par Wine.
fn norm(s: &str) -> String {
    let s = s.to_lowercase().replace('\\', "/");
    s.strip_prefix("z:").map(str::to_string).unwrap_or(s)
}

impl Tracker {
    pub fn new(root_pid: u32, program: &Path, launched_at: u64) -> Self {
        let game_dirs = program
            .parent()
            .filter(|d| !is_system_dir(d))
            .map(with_real_path)
            .unwrap_or_default();
        Self {
            known: HashSet::from([root_pid]),
            program: program.to_path_buf(),
            game_dirs,
            dirs_in_cmd: Vec::new(),
            launched_at,
        }
    }

    /// Suivi d'un jeu lancé par son launcher (pas de processus de départ) :
    /// on reconnaît les programmes démarrés depuis son dossier d'installation,
    /// y compris à travers Proton (dossier présent dans la ligne de commande).
    pub fn for_install_dir(dir: &Path, launched_at: u64) -> Self {
        let game_dirs = if is_system_dir(dir) {
            Vec::new()
        } else {
            with_real_path(dir)
        };
        let dirs_in_cmd = game_dirs
            .iter()
            .map(|d| norm(&d.to_string_lossy()).trim_end_matches('/').to_string() + "/")
            .filter(|d| d.len() > 6)
            .collect();
        Self {
            known: HashSet::new(),
            program: PathBuf::new(),
            game_dirs,
            dirs_in_cmd,
            launched_at,
        }
    }

    /// Met à jour l'ensemble suivi avec la liste actuelle des processus.
    /// Renvoie `true` si au moins un processus du jeu tourne encore.
    pub fn update(&mut self, procs: &[ProcInfo]) -> bool {
        let alive: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
        // Plusieurs passes : un petit-enfant est rattaché une fois son parent connu.
        loop {
            let before = self.known.len();
            for p in procs {
                if self.known.contains(&p.pid) {
                    continue;
                }
                let child_of_game = p.parent.is_some_and(|pp| self.known.contains(&pp));
                let same_program = !self.program.as_os_str().is_empty()
                    && p.exe.as_deref() == Some(self.program.as_path());
                let recent = p.start + 2 >= self.launched_at;
                let from_game_dir = recent
                    && p.exe
                        .as_ref()
                        .is_some_and(|exe| self.game_dirs.iter().any(|d| exe.starts_with(d)));
                let dir_in_cmd = recent && {
                    let cmd = norm(&p.cmd);
                    self.dirs_in_cmd.iter().any(|d| cmd.contains(d.as_str()))
                };
                if child_of_game || same_program || from_game_dir || dir_in_cmd {
                    self.known.insert(p.pid);
                }
            }
            if self.known.len() == before {
                break;
            }
        }
        // On oublie les processus terminés (un identifiant peut être réutilisé).
        self.known.retain(|pid| alive.contains(pid));
        !self.known.is_empty()
    }
}

/// Le dossier, plus son chemin réel s'il est différent (liens résolus).
fn with_real_path(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![dir.to_path_buf()];
    if let Ok(real) = dir.canonicalize()
        && real != dir
    {
        out.push(real);
    }
    out
}

/// Dossiers trop généraux pour y reconnaître « les programmes du jeu ».
fn is_system_dir(dir: &Path) -> bool {
    let s = dir.to_string_lossy().to_lowercase().replace('\\', "/");
    let s = s.trim_end_matches('/');
    let exact = [
        "/usr/bin",
        "/bin",
        "/usr/local/bin",
        "/usr/games",
        "/opt",
        "c:",
        "c:/program files",
        "c:/program files (x86)",
        "c:/windows",
    ];
    exact.contains(&s) || s.starts_with("c:/windows/") || s.ends_with("/system32")
}

/// Liste des processus du système, pour [`Tracker::update`].
pub fn snapshot(sys: &mut sysinfo::System) -> Vec<ProcInfo> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .values()
        .map(|p| ProcInfo {
            pid: p.pid().as_u32(),
            parent: p.parent().map(|pp| pp.as_u32()),
            exe: p.exe().map(Path::to_path_buf),
            start: p.start_time(),
            cmd: p
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            name: p.name().to_string_lossy().to_lowercase(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoupage_des_arguments() {
        assert_eq!(split_args(""), Vec::<String>::new());
        assert_eq!(split_args("-w  --fast"), ["-w", "--fast"]);
        assert_eq!(
            split_args(r#"-rom "C:\Mes jeux\a b.iso" x"#),
            ["-rom", r"C:\Mes jeux\a b.iso", "x"]
        );
        assert_eq!(split_args(r#"--nom """#), ["--nom", ""]);
    }

    #[cfg(unix)]
    #[test]
    fn dossier_vu_par_un_lien() {
        // Steam vu par ~/.steam/steam (lien), le jeu tourne depuis le vrai dossier.
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("share/Steam/steamapps/common/Jeu");
        std::fs::create_dir_all(&real).unwrap();
        let link = t.path().join("steam");
        std::os::unix::fs::symlink(t.path().join("share/Steam"), &link).unwrap();
        let via_link = link.join("steamapps/common/Jeu");
        let mut tr = Tracker::for_install_dir(&via_link, 100);
        let game = p(7, Some(1), &real.join("jeu.x86_64").to_string_lossy(), 101);
        assert!(tr.update(&[game]));
    }
    fn p(pid: u32, parent: Option<u32>, exe: &str, start: u64) -> ProcInfo {
        ProcInfo {
            pid,
            parent,
            exe: Some(PathBuf::from(exe)),
            start,
            cmd: String::new(),
            name: String::new(),
        }
    }

    #[test]
    fn suit_les_enfants_et_le_dossier_du_jeu() {
        let mut t = Tracker::new(10, Path::new("/jeux/hades/lanceur"), 1000);
        // Le lanceur démarre le jeu, puis se ferme.
        assert!(t.update(&[
            p(10, Some(1), "/jeux/hades/lanceur", 1000),
            p(11, Some(10), "/jeux/hades/Hades", 1001)
        ]));
        assert!(t.update(&[p(11, Some(1), "/jeux/hades/Hades", 1001)]));
        // Un programme du même dossier démarré plus tard (sans lien de parenté).
        assert!(t.update(&[
            p(11, Some(1), "/jeux/hades/Hades", 1001),
            p(20, Some(1), "/jeux/hades/crash", 1500)
        ]));
        // Tout est fermé.
        assert!(!t.update(&[p(99, Some(1), "/usr/bin/bash", 10)]));
    }

    #[test]
    fn ignore_le_reste_du_systeme() {
        let mut t = Tracker::new(10, Path::new("/usr/bin/retroarch"), 1000);
        // Dossier système : un autre programme de /usr/bin n'est pas pris pour le jeu.
        assert!(!t.update(&[p(50, Some(1), "/usr/bin/firefox", 1200)]));
        // Un processus déjà là avant le lancement n'est pas pris non plus.
        let mut t = Tracker::new(10, Path::new("/jeux/a/a"), 1000);
        assert!(!t.update(&[p(60, Some(1), "/jeux/a/vieux", 10)]));
    }

    #[test]
    fn dossiers_systeme() {
        assert!(is_system_dir(Path::new(r"C:\Windows\System32")));
        assert!(is_system_dir(Path::new(r"C:\Program Files")));
        assert!(is_system_dir(Path::new("/usr/bin")));
        assert!(!is_system_dir(Path::new(r"C:\Program Files\Hades")));
        assert!(!is_system_dir(Path::new("/home/moi/Jeux/Celeste")));
    }

    #[test]
    fn suit_un_jeu_lance_par_son_launcher() {
        let dir = Path::new("/jeux/steamapps/common/Hollow Knight");
        let mut t = Tracker::for_install_dir(dir, 1000);
        // Avant que le jeu ne démarre : rien.
        let steam = p(1, None, "/home/a/.local/share/Steam/ubuntu12_32/steam", 10);
        assert!(!t.update(std::slice::from_ref(&steam)));
        // Jeu natif dans son dossier.
        let game = p(
            50,
            Some(1),
            "/jeux/steamapps/common/Hollow Knight/hollow_knight.x86_64",
            1001,
        );
        assert!(t.update(&[steam.clone(), game]));
        // Jeu sous Proton : exécutable de Wine, dossier du jeu dans la commande.
        let mut t = Tracker::for_install_dir(dir, 1000);
        let mut wine = p(
            60,
            Some(1),
            "/home/a/Proton/files/bin/wine64-preloader",
            1002,
        );
        wine.cmd = r"Z:\jeux\steamapps\common\Hollow Knight\hollow_knight.exe".into();
        assert!(t.update(&[steam.clone(), wine]));
        // Un ancien processus du même dossier (lancé avant) ne compte pas.
        let mut t = Tracker::for_install_dir(dir, 1000);
        let old = p(70, None, "/jeux/steamapps/common/Hollow Knight/x", 500);
        assert!(!t.update(&[steam, old]));
    }

    #[cfg(unix)]
    #[test]
    fn lance_et_suit_un_vrai_processus() {
        let plan = LaunchPlan {
            program: "/bin/sleep".into(),
            args: vec!["1".into()],
            workdir: None,
        };
        let pid = plan.spawn().unwrap();
        let mut sys = sysinfo::System::new().expect("liste des processus");
        let mut t = Tracker::new(pid, &plan.program, crate::db::now() as u64);
        assert!(t.update(&snapshot(&mut sys)));
        let mut alive = true;
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            alive = t.update(&snapshot(&mut sys));
            if !alive {
                break;
            }
        }
        assert!(!alive, "le processus terminé doit être détecté");
    }
}
