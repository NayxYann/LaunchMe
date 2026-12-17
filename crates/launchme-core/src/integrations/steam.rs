//! Steam (Windows et Linux, y compris Flatpak et Snap).
//!
//! - Bibliothèques : `steamapps/libraryfolders.vdf` (+ le dossier de Steam lui-même).
//! - Jeux installés : `steamapps/appmanifest_<appid>.acf`, `StateFlags & 4`.
//! - Lancement : `steam://rungameid/<appid>` ; fermeture propre : `steam://exit`.
//! - Jeu en cours selon Steam : `RunningAppID` (registre Windows, ou
//!   `~/.steam/registry.vdf` sous Linux).
//! - Images : `appcache/librarycache`, anciens **et** nouveaux formats.
//!
//! Pièges : voir `docs/pieges-launchers.md` › Steam.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, SecretDecl, SettingDecl,
    option, proc_name,
};
use crate::Result;
use crate::launch::ProcInfo;
use crate::vdf::{self, Vdf};

/// Outils Steam qui ne sont pas des jeux (Proton, environnements, redistribuables…).
const TOOL_APPIDS: &[u32] = &[
    228980,  // Steamworks Common Redistributables
    1007,    // Steamworks SDK Redist
    1070560, // Steam Linux Runtime 1.0 (scout)
    1391110, // Steam Linux Runtime 2.0 (soldier)
    1628350, // Steam Linux Runtime 3.0 (sniper)
    4183110, // Steam Linux Runtime 4.0
    1493710, // Proton Experimental
    2180100, // Proton Hotfix
    1826330, // Proton EasyAntiCheat Runtime
    1161040, // Proton BattlEye Runtime
    250820,  // SteamVR
];

/// Outil, environnement, serveur dédié ou bande-son : pas un jeu.
pub fn is_tool(appid: u32, name: &str) -> bool {
    let n = name.to_lowercase();
    TOOL_APPIDS.contains(&appid)
        || n.starts_with("proton ")
        || n == "proton"
        || n.starts_with("steam linux runtime")
        || n.contains("steamworks common")
        || n.contains("steamworks sdk")
        || n.ends_with("dedicated server")
        || n.ends_with("soundtrack")
        || n.ends_with(" ost")
}

/// Programme trouvé dans le PATH (Linux).
#[cfg(not(windows))]
fn find_in_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

#[derive(Default)]
pub struct Steam {
    /// Dossier de Steam imposé (tests) ; sinon recherche automatique.
    pub root: Option<PathBuf>,
}

impl Steam {
    fn roots(&self) -> Vec<PathBuf> {
        if let Some(r) = &self.root {
            return vec![r.clone()];
        }
        // Développement : fausse installation de Steam pour les essais.
        if cfg!(debug_assertions)
            && let Some(r) = std::env::var_os("LAUNCHME_STEAM_ROOT")
        {
            return vec![PathBuf::from(r)]
                .into_iter()
                .filter(|p| p.join("steamapps").is_dir())
                .collect();
        }
        candidate_roots()
    }
}

/// Emplacements habituels de Steam sur ce système.
pub fn candidate_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam")
            && let Ok(p) = k.get_value::<String, _>("SteamPath")
        {
            roots.push(PathBuf::from(p));
        }
        if let Ok(k) =
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
            && let Ok(p) = k.get_value::<String, _>("InstallPath")
        {
            roots.push(PathBuf::from(p));
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        roots.push(PathBuf::from(r"C:\Program Files\Steam"));
    }
    #[cfg(not(windows))]
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        roots.push(home.join("snap/steam/common/.local/share/Steam"));
    }
    // Un même dossier atteint par un lien (~/.steam/steam) n'est gardé qu'une fois.
    let mut seen = HashSet::new();
    roots
        .into_iter()
        .filter(|r| r.join("steamapps").is_dir())
        .filter(|r| seen.insert(r.canonicalize().unwrap_or_else(|_| r.clone())))
        .collect()
}

/// Bibliothèques d'un dossier Steam : lui-même + celles de `libraryfolders.vdf`.
pub fn library_paths(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        let v = vdf::parse(&text);
        if let Some(folders) = v.get("libraryfolders") {
            for (key, val) in folders.entries() {
                // Nouveau format : bloc avec "path" ; ancien : "1" "D:\\Steam".
                let path = match val {
                    Vdf::Map(_) => val.str("path"),
                    Vdf::Str(s) if key.chars().all(|c| c.is_ascii_digit()) => Some(s.as_str()),
                    Vdf::Str(_) => None,
                };
                if let Some(p) = path {
                    libs.push(PathBuf::from(p));
                }
            }
        }
    }
    let mut seen = HashSet::new();
    libs.into_iter()
        .filter(|l| l.join("steamapps").is_dir())
        .filter(|l| seen.insert(l.canonicalize().unwrap_or_else(|_| l.clone())))
        .collect()
}

/// Lit un manifeste `appmanifest_*.acf`. `None` : illisible ou pas installé.
pub fn read_manifest(library: &Path, text: &str) -> Option<(u32, FoundGame)> {
    let v = vdf::parse(text);
    let app = v.get("AppState")?;
    let appid: u32 = app.str("appid")?.trim().parse().ok()?;
    let name = app.str("name").unwrap_or_default().trim().to_string();
    let flags: u32 = app
        .str("StateFlags")
        .and_then(|f| f.trim().parse().ok())
        .unwrap_or(0);
    // 4 : entièrement installé (une mise à jour en cours garde ce bit).
    if flags & 4 == 0 || name.is_empty() {
        return None;
    }
    let install_dir = app
        .str("installdir")
        .filter(|d| !d.is_empty() && !d.contains(".."))
        .map(|d| library.join("steamapps").join("common").join(d));
    Some((
        appid,
        FoundGame {
            external_id: appid.to_string(),
            name,
            install_dir,
        },
    ))
}

/// Images locales d'un jeu dans `appcache/librarycache`.
/// Anciens clients : `<appid>_library_600x900.jpg` ; récents :
/// `<appid>/library_600x900.jpg`, parfois dans un sous-dossier, et l'icône
/// nommée par son empreinte (`<appid>/<40 caractères hexadécimaux>.jpg`).
pub fn local_images(root: &Path, appid: u32) -> ImageSources {
    let cache = root.join("appcache").join("librarycache");
    let mut out = ImageSources::default();
    let push = |list: &mut Vec<ImageRef>, p: PathBuf| {
        if p.is_file() {
            list.push(ImageRef::File(p));
        }
    };
    for f in ["library_600x900_2x.jpg", "library_600x900.jpg"] {
        push(&mut out.cover, cache.join(format!("{appid}_{f}")));
    }
    push(
        &mut out.background,
        cache.join(format!("{appid}_library_hero.jpg")),
    );
    push(&mut out.logo, cache.join(format!("{appid}_logo.png")));
    push(&mut out.icon, cache.join(format!("{appid}_icon.jpg")));

    let dir = cache.join(appid.to_string());
    let mut dirs = vec![dir.clone()];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if is_hash_name(&p) {
                out.icon.push(ImageRef::File(p));
            }
        }
    }
    for d in &dirs {
        for f in [
            "library_600x900_2x.jpg",
            "library_600x900.jpg",
            "library_capsule.jpg",
        ] {
            push(&mut out.cover, d.join(f));
        }
        push(&mut out.background, d.join("library_hero.jpg"));
        push(&mut out.logo, d.join("logo.png"));
    }
    out
}

fn is_hash_name(p: &Path) -> bool {
    let ext_ok = p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("png"));
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    ext_ok && stem.len() == 40 && stem.chars().all(|c| c.is_ascii_hexdigit())
}

/// SteamID64 du compte utilisé en dernier (`config/loginusers.vdf`), lu en local :
/// aucune connexion ni mot de passe.
pub fn steam_id_from_loginusers(text: &str) -> Option<String> {
    let users = vdf::parse(text);
    let users = users.get("users")?;
    let valid = |id: &str| id.len() == 17 && id.chars().all(|c| c.is_ascii_digit());
    users
        .entries()
        .iter()
        .find(|(id, u)| valid(id) && u.str("MostRecent") == Some("1"))
        .or_else(|| users.entries().iter().find(|(id, _)| valid(id)))
        .map(|(id, _)| id.clone())
}

/// Jeux possédés d'après `IPlayerService/GetOwnedGames` : (appid, nom).
pub fn parse_owned(v: &serde_json::Value) -> Vec<(u32, String)> {
    v["response"]["games"]
        .as_array()
        .map(|games| {
            games
                .iter()
                .filter_map(|g| {
                    let id = u32::try_from(g["appid"].as_u64()?).ok()?;
                    let name = g["name"].as_str()?.trim().to_string();
                    (!name.is_empty()).then_some((id, name))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `RunningAppID` lu dans le « registre » texte de Steam sous Linux.
pub fn running_appid_from_registry_vdf(text: &str) -> Option<u32> {
    vdf::parse(text)
        .path(&["Registry", "HKCU", "Software", "Valve", "Steam"])?
        .str("RunningAppID")?
        .trim()
        .parse()
        .ok()
        .filter(|id| *id != 0)
}

impl Integration for Steam {
    fn key(&self) -> &'static str {
        "steam"
    }
    fn name(&self) -> &'static str {
        "Steam"
    }

    fn detect(&self) -> Option<PathBuf> {
        self.roots().into_iter().next()
    }

    fn scan(&self, opts: &Options) -> Result<Vec<FoundGame>> {
        let skip_tools = option(&self.settings(), opts, "skip_tools");
        let mut seen = HashSet::new();
        let mut games = Vec::new();
        for root in self.roots() {
            for lib in library_paths(&root) {
                let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else {
                    continue;
                };
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                        continue;
                    }
                    let Ok(text) = std::fs::read_to_string(e.path()) else {
                        continue;
                    };
                    if let Some((appid, game)) = read_manifest(&lib, &text)
                        && !(skip_tools && is_tool(appid, &game.name))
                        && seen.insert(appid)
                    {
                        games.push(game);
                    }
                }
            }
        }
        games.sort_by_key(|g| g.name.to_lowercase());
        Ok(games)
    }

    fn launch(&self, external_id: &str) -> LaunchTarget {
        // L'identifiant vient de la base : on n'accepte qu'un nombre.
        let id: u32 = external_id.trim().parse().unwrap_or(0);
        LaunchTarget::Uri(format!("steam://rungameid/{id}"))
    }

    fn supports_args(&self) -> bool {
        true
    }

    /// Arguments : `steam -applaunch <id> <arguments>` (Steam les transmet au
    /// jeu, en plus de ses propres options de lancement).
    fn launch_with_args(&self, external_id: &str, args: &str) -> LaunchTarget {
        if args.trim().is_empty() {
            return self.launch(external_id);
        }
        let id: u32 = external_id.trim().parse().unwrap_or(0);
        #[cfg(windows)]
        let exe = self
            .roots()
            .into_iter()
            .map(|r| r.join("steam.exe"))
            .find(|p| p.is_file());
        #[cfg(not(windows))]
        let exe = find_in_path("steam");
        match exe {
            Some(program) => {
                let mut all = vec!["-applaunch".to_string(), id.to_string()];
                all.extend(super::split_args(args));
                LaunchTarget::Program {
                    program,
                    args: all,
                    raw: false,
                }
            }
            // Steam introuvable (Flatpak…) : adresse équivalente.
            None => LaunchTarget::Uri(format!(
                "steam://run/{id}//{}/",
                args.trim().replace('%', "%25").replace(' ', "%20")
            )),
        }
    }

    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        procs
            .iter()
            .filter_map(proc_name)
            .any(|n| n == "steam.exe" || n == "steam")
    }

    fn running_game(&self) -> Option<String> {
        #[cfg(windows)]
        {
            use winreg::RegKey;
            use winreg::enums::HKEY_CURRENT_USER;
            let id: u32 = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(r"Software\Valve\Steam")
                .and_then(|k| k.get_value("RunningAppID"))
                .ok()?;
            (id != 0).then(|| id.to_string())
        }
        #[cfg(not(windows))]
        {
            let home = dirs::home_dir()?;
            [
                home.join(".steam/registry.vdf"),
                home.join(".var/app/com.valvesoftware.Steam/.steam/registry.vdf"),
            ]
            .iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .find_map(|t| running_appid_from_registry_vdf(&t))
            .map(|id| id.to_string())
        }
    }

    fn close(&self) -> Option<LaunchTarget> {
        // Linux : `steam -shutdown` ferme Steam directement ; l'adresse
        // steam://exit dépend de xdg-open et d'un gestionnaire d'adresses.
        #[cfg(not(windows))]
        if let Some(steam) = find_in_path("steam") {
            return Some(LaunchTarget::Program {
                program: steam,
                args: vec!["-shutdown".into()],
                raw: false,
            });
        }
        Some(LaunchTarget::Uri("steam://exit".into()))
    }

    fn install(&self, external_id: &str) -> Option<LaunchTarget> {
        // Page du jeu dans la bibliothèque Steam, avec son bouton « installer ».
        let id: u32 = external_id.trim().parse().ok()?;
        Some(LaunchTarget::Uri(format!("steam://nav/games/details/{id}")))
    }

    fn secret(&self) -> Option<SecretDecl> {
        Some(SecretDecl {
            title: "Clé API Steam (jeux non installés)",
            hint: "Gratuite, créée sur ton compte Steam ; jamais de mot de passe. Ton compte est reconnu sur ce PC. Si la liste reste vide : profil Steam › confidentialité › « détails des jeux » public.",
            create_url: "https://steamcommunity.com/dev/apikey",
        })
    }

    fn owned(&self, opts: &Options, secret: Option<&str>) -> Result<Vec<FoundGame>> {
        let Some(key) = secret.map(str::trim).filter(|k| !k.is_empty()) else {
            return Ok(Vec::new());
        };
        if !key.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(crate::Error::Http("clé API Steam invalide".into()));
        }
        let Some(steam_id) = self
            .roots()
            .iter()
            .filter_map(|r| std::fs::read_to_string(r.join("config/loginusers.vdf")).ok())
            .find_map(|t| steam_id_from_loginusers(&t))
        else {
            return Ok(Vec::new());
        };
        let url = format!(
            "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={steam_id}&include_appinfo=1&include_played_free_games=1"
        );
        let mut resp = crate::update::agent().get(&url).call()?;
        let v: serde_json::Value = resp
            .body_mut()
            .read_json()
            .map_err(|e| crate::Error::Http(e.to_string()))?;
        let skip_tools = option(&self.settings(), opts, "skip_tools");
        Ok(parse_owned(&v)
            .into_iter()
            .filter(|(id, name)| !(skip_tools && is_tool(*id, name)))
            .map(|(id, name)| FoundGame {
                external_id: id.to_string(),
                name,
                install_dir: None,
            })
            .collect())
    }

    fn settings(&self) -> Vec<SettingDecl> {
        vec![SettingDecl {
            key: "skip_tools",
            title: "Écarter les outils et les bandes-son",
            hint: "Proton, environnements d’exécution, serveurs dédiés, musiques.",
            default: true,
        }]
    }

    fn images(&self, external_id: &str) -> ImageSources {
        let Ok(appid) = external_id.parse::<u32>() else {
            return ImageSources::default();
        };
        let mut out = ImageSources::default();
        for root in self.roots() {
            let local = local_images(&root, appid);
            out.cover.extend(local.cover);
            out.icon.extend(local.icon);
            out.background.extend(local.background);
            out.logo.extend(local.logo);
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

    fn manifest(appid: u32, name: &str, dir: &str, flags: u32) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{appid}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{dir}\"\n}}\n"
        )
    }

    #[test]
    fn bibliotheques_et_jeux() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("Steam");
        let other = t.path().join("Disque2");
        let other_s = other.to_string_lossy().replace('\\', "\\\\");
        write(
            &root.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"libraryfolders\"\n{{\n\"0\" {{ \"path\" \"{}\" }}\n\"1\" {{ \"path\" \"{other_s}\" \"apps\" {{ \"367520\" \"1\" }} }}\n\"2\" {{ \"path\" \"/nexiste/pas\" }}\n}}",
                root.to_string_lossy().replace('\\', "\\\\")
            ),
        );
        write(
            &root.join("steamapps/appmanifest_504230.acf"),
            &manifest(504230, "Celeste", "Celeste", 4),
        );
        write(
            &other.join("steamapps/appmanifest_367520.acf"),
            &manifest(367520, "Hollow Knight", "Hollow Knight", 1030),
        );
        // En cours de téléchargement : pas encore installé.
        write(
            &other.join("steamapps/appmanifest_1145360.acf"),
            &manifest(1145360, "Hades", "Hades", 1026),
        );
        // Outils et bande-son écartés.
        write(
            &root.join("steamapps/appmanifest_1493710.acf"),
            &manifest(1493710, "Proton Experimental", "Proton - Experimental", 4),
        );
        write(
            &root.join("steamapps/appmanifest_9999.acf"),
            &manifest(9999, "Celeste Soundtrack", "Celeste OST", 4),
        );
        // Manifeste illisible : ignoré sans erreur.
        write(&root.join("steamapps/appmanifest_1.acf"), "\u{0}\u{1}{{{");

        assert_eq!(library_paths(&root).len(), 2);
        let steam = Steam {
            root: Some(root.clone()),
        };
        let games = steam.scan(&Options::new()).unwrap();
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Celeste", "Hollow Knight"]);
        assert_eq!(
            games[1].install_dir.as_deref(),
            Some(other.join("steamapps/common/Hollow Knight").as_path())
        );
        // Outils gardés si on le demande.
        let all = steam
            .scan(&Options::from([("skip_tools".to_string(), false)]))
            .unwrap();
        assert_eq!(all.len(), 4);
    }

    #[test]
    fn ancien_format_des_bibliotheques() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("Steam");
        let other = t.path().join("D");
        std::fs::create_dir_all(other.join("steamapps")).unwrap();
        write(
            &root.join("steamapps/libraryfolders.vdf"),
            &format!(
                "\"LibraryFolders\"\n{{\n\"TimeNextStatsReport\" \"123\"\n\"1\" \"{}\"\n}}",
                other.to_string_lossy().replace('\\', "\\\\")
            ),
        );
        assert_eq!(library_paths(&root).len(), 2);
    }

    #[test]
    fn dossier_d_installation_pieges() {
        let lib = Path::new("/lib");
        let (_, g) = read_manifest(lib, &manifest(1, "X", "../../etc", 4)).unwrap();
        assert_eq!(g.install_dir, None);
    }

    #[test]
    fn images_locales_anciens_et_nouveaux_clients() {
        let t = tempfile::tempdir().unwrap();
        let cache = t.path().join("appcache/librarycache");
        write(&cache.join("10_library_600x900.jpg"), "x");
        write(&cache.join("20/abc123/library_600x900_2x.jpg"), "x");
        write(&cache.join("20/library_hero.jpg"), "x");
        write(
            &cache.join("20/0123456789abcdef0123456789abcdef01234567.jpg"),
            "x",
        );
        let old = local_images(t.path(), 10);
        assert_eq!(old.cover.len(), 1);
        let new = local_images(t.path(), 20);
        assert_eq!(new.cover.len(), 1);
        assert_eq!(new.background.len(), 1);
        assert_eq!(new.icon.len(), 1);
    }

    #[test]
    fn lancement_et_jeu_en_cours() {
        let s = Steam::default();
        assert_eq!(
            s.launch("367520"),
            LaunchTarget::Uri("steam://rungameid/367520".into())
        );
        // Identifiant inattendu : jamais injecté dans l'adresse.
        assert_eq!(
            s.launch("1;calc"),
            LaunchTarget::Uri("steam://rungameid/0".into())
        );
        let reg = "\"Registry\" { \"HKCU\" { \"Software\" { \"Valve\" { \"Steam\" { \"RunningAppID\" \"367520\" } } } } }";
        assert_eq!(running_appid_from_registry_vdf(reg), Some(367520));
        let none = reg.replace("367520", "0");
        assert_eq!(running_appid_from_registry_vdf(&none), None);
    }

    #[test]
    fn compte_et_jeux_possedes() {
        let users = r#""users"
{
	"76561197960287930" { "AccountName" "a" "MostRecent" "0" }
	"76561198000000001" { "AccountName" "b" "MostRecent" "1" }
}"#;
        assert_eq!(
            steam_id_from_loginusers(users).as_deref(),
            Some("76561198000000001")
        );
        assert_eq!(steam_id_from_loginusers("\"users\" { \"123\" {} }"), None);
        let v: serde_json::Value = serde_json::from_str(
            r#"{"response":{"game_count":2,"games":[{"appid":367520,"name":"Hollow Knight","playtime_forever":10},{"appid":5}]}}"#,
        )
        .unwrap();
        assert_eq!(parse_owned(&v), vec![(367520, "Hollow Knight".into())]);
        assert_eq!(
            Steam::default().install("367520"),
            Some(LaunchTarget::Uri("steam://nav/games/details/367520".into()))
        );
        // Clé piégée : refusée avant tout appel réseau.
        assert!(
            Steam::default()
                .owned(&Options::new(), Some("abc&x=1"))
                .is_err()
        );
    }

    #[test]
    fn arguments_de_lancement() {
        let s = Steam::default();
        assert!(s.supports_args());
        // Sans arguments : lancement habituel.
        assert_eq!(s.launch_with_args("620", "  "), s.launch("620"));
        // Avec : -applaunch (Steam dans le PATH) ou adresse steam://run.
        match s.launch_with_args("620", "-novid -console") {
            LaunchTarget::Program { args, .. } => {
                assert_eq!(args, ["-applaunch", "620", "-novid", "-console"])
            }
            LaunchTarget::Uri(u) => assert_eq!(u, "steam://run/620//-novid%20-console/"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn processus_de_steam() {
        let p = |exe: &str| ProcInfo {
            pid: 1,
            parent: None,
            exe: Some(PathBuf::from(exe)),
            start: 0,
            cmd: String::new(),
            name: String::new(),
        };
        let s = Steam::default();
        assert!(s.launcher_running(&[p("/home/a/.local/share/Steam/ubuntu12_32/steam")]));
        assert!(s.launcher_running(&[p(r"C:\Program Files (x86)\Steam\Steam.exe")]));
        assert!(!s.launcher_running(&[p("/usr/bin/steamwebhelper2")]));
    }
}
