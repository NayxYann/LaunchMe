//! Intégrations des launchers (cahier des charges §6).
//!
//! Chaque launcher implémente [`Integration`] : détection, jeux installés,
//! lancement, état du launcher (pour la fermeture automatique) et réglages
//! **déclarés**, dont l'interface génère la page. Avant d'en écrire une :
//! relire `docs/pieges-launchers.md`.

pub mod battlenet;
pub mod ea;
pub mod epic;
pub mod gog;
pub mod heroic;
pub mod itch;
pub mod lutris;
pub mod minecraft;
#[cfg(windows)]
pub mod registry;
pub mod riot;
pub mod steam;
pub mod ubisoft;
#[cfg(windows)]
pub mod uninstall;
pub mod xbox;

use std::collections::HashMap;
use std::path::PathBuf;

use crate::Result;
use crate::launch::ProcInfo;

/// Jeu trouvé par une intégration.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundGame {
    /// Identifiant chez le launcher (appid Steam…).
    pub external_id: String,
    pub name: String,
    /// Dossier d'installation : sert au suivi des processus du jeu.
    pub install_dir: Option<PathBuf>,
}

/// Comment lancer un jeu (ou fermer un launcher).
#[derive(Clone, Debug, PartialEq)]
pub enum LaunchTarget {
    /// Adresse ouverte par le système (`steam://rungameid/…`).
    Uri(String),
    /// Programme et arguments, sans shell. `raw` : arguments transmis tels quels
    /// sous Windows (Battle.net exige `--exec="launch X"` exactement).
    Program {
        program: PathBuf,
        args: Vec<String>,
        raw: bool,
    },
    /// Fermeture polie de programmes par leur nom (`taskkill /IM …` sous Windows).
    CloseProcesses(Vec<String>),
}

impl LaunchTarget {
    /// Exécute : ouvre l'adresse, démarre le programme ou demande la fermeture.
    pub fn run(&self) -> Result<()> {
        match self {
            LaunchTarget::Uri(u) => open::that_detached(u).map_err(crate::Error::Io),
            LaunchTarget::Program { program, args, raw } => {
                let mut cmd = std::process::Command::new(program);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    if *raw {
                        for a in args {
                            cmd.raw_arg(a);
                        }
                    } else {
                        cmd.args(args);
                    }
                    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
                    cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
                }
                #[cfg(not(windows))]
                {
                    let _ = raw;
                    cmd.args(args);
                }
                if let Some(dir) = program.parent() {
                    cmd.current_dir(dir);
                }
                let mut child = cmd.spawn()?;
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                Ok(())
            }
            LaunchTarget::CloseProcesses(names) => {
                close_processes(names);
                Ok(())
            }
        }
    }
}

/// Programme compagnon lancé avec un jeu (Porofessor avec League of Legends…).
#[derive(Clone, Debug, PartialEq)]
pub struct Companion {
    pub name: String,
    pub target: LaunchTarget,
    /// Nom de processus (minuscules) : sert à ne pas le relancer s'il tourne
    /// déjà, et à le fermer à la fin.
    pub process: Option<String>,
    pub close_at_end: bool,
}

/// Clé personnelle d'un service (clé API Steam…), rangée dans le trousseau.
#[derive(Clone, Debug, PartialEq)]
pub struct SecretDecl {
    pub title: &'static str,
    pub hint: &'static str,
    /// Page où l'utilisateur crée sa clé.
    pub create_url: &'static str,
}

/// Réglage propre à une intégration ; l'interface en fait un interrupteur.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingDecl {
    pub key: &'static str,
    /// Textes en français ; l'application les traduit.
    pub title: &'static str,
    pub hint: &'static str,
    pub default: bool,
}

/// Emplacement à indiquer par l'utilisateur (dossier de MultiMC…).
#[derive(Clone, Debug, PartialEq)]
pub struct PathDecl {
    pub title: &'static str,
    pub hint: &'static str,
}

/// Valeurs des réglages d'une intégration (clé → valeur).
pub type Options = HashMap<String, bool>;

/// Lit un réglage déclaré, ou sa valeur par défaut.
pub fn option(decls: &[SettingDecl], opts: &Options, key: &str) -> bool {
    opts.get(key)
        .copied()
        .or_else(|| decls.iter().find(|d| d.key == key).map(|d| d.default))
        .unwrap_or(false)
}

/// Images trouvées pour un jeu : fichiers locaux d'abord, puis adresses web.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageSources {
    pub cover: Vec<ImageRef>,
    pub icon: Vec<ImageRef>,
    pub background: Vec<ImageRef>,
    /// Logo du jeu (fond transparent), affiché à la place du titre.
    pub logo: Vec<ImageRef>,
}

impl ImageSources {
    pub fn get(&self, kind: crate::images::Kind) -> &Vec<ImageRef> {
        use crate::images::Kind;
        match kind {
            Kind::Cover => &self.cover,
            Kind::Icon => &self.icon,
            Kind::Background => &self.background,
            Kind::Logo => &self.logo,
        }
    }

    /// Ajoute les images de `other` après les siennes.
    pub fn extend(&mut self, other: ImageSources) {
        self.cover.extend(other.cover);
        self.icon.extend(other.icon);
        self.background.extend(other.background);
        self.logo.extend(other.logo);
    }

    /// Met les images de `other` avant les siennes (priorité).
    pub fn prepend(&mut self, mut other: ImageSources) {
        other.extend(std::mem::take(self));
        *self = other;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageRef {
    File(PathBuf),
    Url(String),
}

pub trait Integration: Send + Sync {
    /// Clé stable (`steam`), aussi utilisée pour la source et les réglages.
    fn key(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// Dossier du launcher s'il est installé.
    fn detect(&self) -> Option<PathBuf>;
    /// Jeux installés. Une erreur laisse la bibliothèque inchangée.
    fn scan(&self, opts: &Options) -> Result<Vec<FoundGame>>;
    fn launch(&self, external_id: &str) -> LaunchTarget;
    /// Lance le jeu, avec les arguments choisis par l'utilisateur si le launcher
    /// sait les transmettre. Peut bloquer (Battle.net attend son launcher) :
    /// appelé hors du fil de l'interface.
    fn start(&self, external_id: &str, args: &str) -> Result<()> {
        self.launch_with_args(external_id, args).run()
    }
    /// Le launcher transmet-il des arguments de lancement au jeu ?
    fn supports_args(&self) -> bool {
        false
    }
    /// Lancement avec arguments ; par défaut ils sont ignorés.
    fn launch_with_args(&self, external_id: &str, _args: &str) -> LaunchTarget {
        self.launch(external_id)
    }
    /// Jeux possédés mais non installés (`secret` : clé personnelle éventuelle).
    fn owned(&self, _opts: &Options, _secret: Option<&str>) -> Result<Vec<FoundGame>> {
        Ok(Vec::new())
    }
    /// Ouvre l'installation d'un jeu non installé (page du jeu dans le launcher).
    fn install(&self, _external_id: &str) -> Option<LaunchTarget> {
        None
    }
    /// Clé personnelle demandée par l'intégration (facultative).
    fn secret(&self) -> Option<SecretDecl> {
        None
    }
    /// Emplacement que l'utilisateur peut (ou doit) indiquer.
    fn path_setting(&self) -> Option<PathDecl> {
        None
    }
    /// Programmes à démarrer avec ce jeu.
    fn companions(&self, _external_id: &str, _opts: &Options) -> Vec<Companion> {
        Vec::new()
    }
    /// Le launcher tourne-t-il ?
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool;
    /// Jeu en cours selon le launcher lui-même (`None` : il ne le dit pas).
    fn running_game(&self) -> Option<String> {
        None
    }
    /// Fermeture propre du launcher.
    fn close(&self) -> Option<LaunchTarget> {
        None
    }
    fn settings(&self) -> Vec<SettingDecl> {
        Vec::new()
    }
    /// Images connues du launcher pour ce jeu (cache local, boutique).
    fn images(&self, _external_id: &str) -> ImageSources {
        ImageSources::default()
    }
}

/// Toutes les intégrations, dans l'ordre proposé par défaut.
pub fn all() -> Vec<Box<dyn Integration>> {
    all_with(&HashMap::new())
}

/// Toutes les intégrations, avec les emplacements indiqués par l'utilisateur
/// (clé de l'intégration → dossier).
pub fn all_with(paths: &HashMap<String, PathBuf>) -> Vec<Box<dyn Integration>> {
    let mut list: Vec<Box<dyn Integration>> = vec![Box::new(steam::Steam::default())];
    // Launchers qui n'existent que sous Windows (sous Linux, leurs jeux passent
    // par Heroic, Lutris ou Steam/Proton).
    if cfg!(windows) {
        list.push(Box::new(epic::Epic::default()));
        list.push(Box::new(battlenet::BattleNet));
        list.push(Box::new(riot::Riot::default()));
        list.push(Box::new(gog::Gog));
        list.push(Box::new(ea::Ea));
        list.push(Box::new(ubisoft::Ubisoft));
        list.push(Box::new(xbox::Xbox));
    }
    list.push(Box::new(heroic::Heroic::default()));
    list.push(Box::new(itch::Itch::default()));
    list.push(Box::new(minecraft::Minecraft {
        user_dir: paths.get("minecraft").cloned(),
    }));
    // Lutris n'existe que sous Linux.
    if cfg!(target_os = "linux") {
        list.push(Box::new(lutris::Lutris::default()));
    }
    list
}

/// Intégrations prévues, affichées « bientôt » dans les paramètres (clé, nom).
pub const PLANNED: &[(&str, &str)] = if cfg!(windows) {
    &[("amazon", "Amazon Games")]
} else {
    &[]
};

/// Nom de fichier d'un processus, en minuscules (`steam.exe`).
pub fn proc_name(p: &ProcInfo) -> Option<String> {
    let exe = p.exe.as_ref()?.to_string_lossy().to_lowercase();
    // Séparateurs des deux systèmes (chemins Windows vus sous Linux, Proton…).
    exe.rsplit(['/', '\\']).next().map(str::to_string)
}

/// Texte JSON sans marque d'ordre des octets (BOM), que le lecteur JSON refuse.
pub fn json_text(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.trim_start_matches('\u{feff}').to_string())
}

/// Un des processus nommés tourne-t-il ? (noms en minuscules)
pub fn any_running(procs: &[ProcInfo], names: &[&str]) -> bool {
    procs.iter().any(|p| is_named(p, names))
}

/// Le processus porte-t-il l'un de ces noms ? Comparés au nom de l'exécutable
/// et au nom donné par le système (un script Lutris s'appelle `lutris` alors
/// que son exécutable est `python3`), sans tenir compte de la casse ni de
/// `.exe`, et en acceptant la coupure à 15 caractères des noms sous Linux.
pub fn is_named(p: &ProcInfo, names: &[&str]) -> bool {
    let base = |n: &str| {
        let n = n.to_lowercase();
        n.strip_suffix(".exe").map(str::to_string).unwrap_or(n)
    };
    let mut seen: Vec<String> = Vec::new();
    if let Some(n) = proc_name(p) {
        seen.push(base(&n));
    }
    if !p.name.is_empty() {
        seen.push(base(&p.name));
    }
    names.iter().map(|n| base(n)).any(|want| {
        seen.iter().any(|got| {
            *got == want || (got.len() == 15 && want.len() > 15 && want.starts_with(got.as_str()))
        })
    })
}

/// Valeur d'un attribut `nom="…"` de la première balise `<tag …>` d'un XML simple.
pub fn xml_attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag} "))?;
    let element = &xml[start..start + xml[start..].find('>')?];
    let key = format!(" {name}=\"");
    let pos = element.find(&key)? + key.len();
    let end = element[pos..].find('"')?;
    let v = element[pos..pos + end].trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// Texte de la première balise `<tag>…</tag>` (pas `<tagX>`).
pub fn xml_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let mut from = 0;
    while let Some(i) = xml[from..].find(&open) {
        let start = from + i + open.len();
        let next = xml[start..].chars().next()?;
        if next == '>' || next.is_whitespace() {
            let body = &xml[start + xml[start..].find('>')? + 1..];
            let end = body.find(&format!("</{tag}>"))?;
            let v = body[..end].trim().to_string();
            return (!v.is_empty()).then_some(v);
        }
        from = start;
    }
    None
}

/// Chemin écrit à la façon de Windows (`a\\b.exe`) sous ce dossier.
pub fn join_win(dir: &std::path::Path, rel: &str) -> PathBuf {
    let rel = rel.trim().trim_start_matches(['\\', '/']);
    dir.join(rel.replace('\\', std::path::MAIN_SEPARATOR_STR))
}

/// Arguments d'une ligne de commande simple (guillemets gérés).
pub fn split_args(s: &str) -> Vec<String> {
    crate::launch::split_args(s)
}

/// Ferme des programmes par leur nom : d'abord poliment (comme la croix de la
/// fenêtre), puis, s'ils tournent encore après 5 s (applications de la zone de
/// notification, Electron…), de force avec leurs processus enfants.
pub fn close_processes(names: &[String]) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let taskkill = |force: bool| {
            let mut cmd = std::process::Command::new("taskkill");
            if force {
                cmd.args(["/F", "/T"]);
            }
            for n in names {
                cmd.arg("/IM").arg(n);
            }
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output();
        };
        taskkill(false);
        let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        let still_running = || {
            sysinfo::System::new()
                .map(|mut sys| {
                    let procs = crate::launch::snapshot(&mut sys);
                    let refs: Vec<&str> = lower.iter().map(String::as_str).collect();
                    any_running(&procs, &refs)
                })
                .unwrap_or(false)
        };
        for _ in 0..10 {
            if !still_running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        log::info!("fermeture forcée : {names:?}");
        taskkill(true);
    }
    #[cfg(not(windows))]
    {
        // Linux : signal de fin poli (SIGTERM) aux processus de ces noms
        // (mêmes règles que pour les reconnaître).
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Ok(mut sys) = sysinfo::System::new() {
            let procs = crate::launch::snapshot(&mut sys);
            for p in procs.iter().filter(|p| is_named(p, &refs)) {
                if let Some(proc) = sys.process(sysinfo::Pid::from_u32(p.pid)) {
                    let _ = proc.kill_with(sysinfo::Signal::Term);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_processus() {
        let p = |exe: &str, name: &str| ProcInfo {
            pid: 1,
            parent: None,
            exe: Some(std::path::PathBuf::from(exe)),
            start: 0,
            cmd: String::new(),
            name: name.into(),
        };
        // Lutris : script Python, reconnu par son nom système.
        assert!(any_running(
            &[p("/usr/bin/python3.12", "lutris")],
            &["lutris"]
        ));
        // Avec ou sans « .exe », quelle que soit la casse.
        assert!(any_running(
            &[p(r"C:\\MultiMC\\MultiMC.exe", "")],
            &["multimc"]
        ));
        assert!(any_running(
            &[p("/opt/prism/prismlauncher", "")],
            &["prismlauncher.exe"]
        ));
        // Nom coupé à 15 caractères sous Linux.
        assert!(any_running(
            &[p("/x/python3", "epicgameslaunch")],
            &["epicgameslauncher"]
        ));
        // Pas de confusion avec un nom proche.
        assert!(!any_running(
            &[p("/usr/bin/steamwebhelper", "steamwebhelper")],
            &["steam"]
        ));
    }
}
