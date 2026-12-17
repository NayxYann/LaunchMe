//! Minecraft : instances de **MultiMC** et de **Prism Launcher** (même format).
//!
//! Comme dans Playnite, l'utilisateur indique l'emplacement du launcher
//! (indispensable pour MultiMC sous Windows, qui est « portable »). Sans
//! emplacement, on cherche aux endroits habituels.
//!
//! - Instances : dossiers de `instances/` (ou `InstanceDir=` du fichier de
//!   configuration) contenant `instance.cfg` (`name=`, `iconKey=`).
//! - Lancement : `<launcher> -d <dossier de données> -l <instance>`.
//! - Suivi : Java est lancé avec le dossier de l'instance dans sa ligne de
//!   commande (reconnu par le suivi des jeux).

use std::path::{Path, PathBuf};

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, PathDecl, any_running,
};
use crate::Result;
use crate::launch::ProcInfo;

#[derive(Default)]
pub struct Minecraft {
    /// Dossier indiqué par l'utilisateur (dossier du launcher ou de ses données).
    pub user_dir: Option<PathBuf>,
}

/// Une installation trouvée.
#[derive(Clone, Debug, PartialEq)]
pub struct Install {
    pub data_dir: PathBuf,
    pub program: PathBuf,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn ini_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key && !v.trim().is_empty()).then(|| v.trim().to_string())
    })
}

/// Dossier des instances (configuration du launcher, sinon `instances`).
pub fn instances_dir(data: &Path) -> PathBuf {
    for cfg in ["multimc.cfg", "prismlauncher.cfg"] {
        if let Ok(text) = std::fs::read_to_string(data.join(cfg))
            && let Some(v) = ini_value(&text, "InstanceDir")
        {
            let p = PathBuf::from(v);
            return if p.is_absolute() { p } else { data.join(p) };
        }
    }
    data.join("instances")
}

fn in_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(exe(name)))
            .find(|p| p.is_file())
    })
}

/// Reconnaît le dossier indiqué : dossier du launcher (portable) ou de données.
pub fn from_user_dir(dir: &Path) -> Option<Install> {
    if !dir.is_dir() {
        return None;
    }
    for name in ["prismlauncher", "MultiMC"] {
        let program = dir.join(exe(name));
        if program.is_file() {
            return Some(Install {
                data_dir: dir.to_path_buf(),
                program,
            });
        }
    }
    // Dossier de données seul : programme cherché à part.
    instances_dir(dir).is_dir().then(|| Install {
        data_dir: dir.to_path_buf(),
        program: in_path("prismlauncher")
            .or_else(|| in_path("multimc"))
            .unwrap_or_else(|| PathBuf::from(exe("prismlauncher"))),
    })
}

fn usual() -> Vec<Install> {
    let mut found = Vec::new();
    let mut push = |data: Option<PathBuf>, program: Option<PathBuf>| {
        if let (Some(data_dir), Some(program)) = (data, program)
            && instances_dir(&data_dir).is_dir()
        {
            found.push(Install { data_dir, program });
        }
    };
    #[cfg(windows)]
    push(
        dirs::data_dir().map(|d| d.join("PrismLauncher")),
        dirs::data_local_dir()
            .map(|d| d.join(r"Programs\PrismLauncher\prismlauncher.exe"))
            .filter(|p| p.is_file()),
    );
    #[cfg(not(windows))]
    {
        let home = dirs::home_dir();
        push(
            dirs::data_dir().map(|d| d.join("PrismLauncher")),
            in_path("prismlauncher"),
        );
        push(
            home.as_ref()
                .map(|h| h.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher")),
            Some(PathBuf::from("flatpak")),
        );
        push(
            home.as_ref().map(|h| h.join(".local/share/multimc")),
            in_path("multimc").or_else(|| in_path("MultiMC")),
        );
    }
    found
}

impl Minecraft {
    fn install(&self) -> Option<Install> {
        self.user_dir
            .as_deref()
            .and_then(from_user_dir)
            .or_else(|| usual().into_iter().next())
    }
}

/// Instances d'un dossier de données : (dossier de l'instance, nom, icône).
pub fn instances(data: &Path) -> Vec<(String, String, Option<PathBuf>)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(instances_dir(data)) else {
        return out;
    };
    for e in rd.flatten() {
        let folder = e.file_name().to_string_lossy().to_string();
        // Dossiers techniques (_MMC_TEMP, _LAUNCHER_TEMP…).
        if folder.starts_with('_') || folder.starts_with('.') {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(e.path().join("instance.cfg")) else {
            continue;
        };
        let name = ini_value(&text, "name").unwrap_or_else(|| folder.clone());
        let icon = ini_value(&text, "iconKey").and_then(|key| {
            if key.contains('/') || key.contains('\\') || key.contains("..") {
                return None;
            }
            ["png", "jpg", "ico"]
                .iter()
                .map(|ext| data.join("icons").join(format!("{key}.{ext}")))
                .find(|p| p.is_file())
        });
        out.push((folder, name, icon));
    }
    out.sort_by_key(|(_, n, _)| n.to_lowercase());
    out
}

impl Integration for Minecraft {
    fn key(&self) -> &'static str {
        "minecraft"
    }
    fn name(&self) -> &'static str {
        "MultiMC / Prism"
    }
    fn detect(&self) -> Option<PathBuf> {
        self.install().map(|i| i.data_dir)
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let Some(inst) = self.install() else {
            return Ok(Vec::new());
        };
        let dir = instances_dir(&inst.data_dir);
        Ok(instances(&inst.data_dir)
            .into_iter()
            .map(|(folder, name, _)| FoundGame {
                install_dir: Some(dir.join(&folder)),
                external_id: folder,
                name,
            })
            .collect())
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let Some(inst) = self.install() else {
            return LaunchTarget::Uri(String::new());
        };
        let mut args = Vec::new();
        let mut program = inst.program.clone();
        if program.as_os_str() == "flatpak" {
            args.extend([
                "run".to_string(),
                "org.prismlauncher.PrismLauncher".to_string(),
            ]);
        } else {
            args.extend([
                "-d".to_string(),
                inst.data_dir.to_string_lossy().into_owned(),
            ]);
        }
        if !program.is_absolute() && program.as_os_str() != "flatpak" {
            program = PathBuf::from(exe("prismlauncher"));
        }
        args.extend(["-l".to_string(), external_id.to_string()]);
        LaunchTarget::Program {
            program,
            args,
            raw: false,
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(
            procs,
            &[
                "multimc.exe",
                "multimc",
                "prismlauncher.exe",
                "prismlauncher",
            ],
        )
    }
    fn close(&self) -> Option<LaunchTarget> {
        // Noms sans « .exe » : reconnus sous Windows comme sous Linux.
        Some(LaunchTarget::CloseProcesses(vec![
            "multimc".into(),
            "prismlauncher".into(),
        ]))
    }
    fn path_setting(&self) -> Option<PathDecl> {
        Some(PathDecl {
            title: "Emplacement de MultiMC ou de Prism Launcher",
            hint: "Le dossier qui contient MultiMC.exe (ou prismlauncher), ou son dossier de données. Les instances sont trouvées toutes seules.",
        })
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some(inst) = self.install()
            && let Some((_, _, Some(icon))) = instances(&inst.data_dir)
                .into_iter()
                .find(|(f, _, _)| f == external_id)
        {
            out.icon.push(ImageRef::File(icon));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_multimc() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("MultiMC");
        std::fs::create_dir_all(root.join("instances/1.20.1 Fabric")).unwrap();
        std::fs::create_dir_all(root.join("instances/_MMC_TEMP")).unwrap();
        std::fs::create_dir_all(root.join("icons")).unwrap();
        std::fs::write(root.join(exe("MultiMC")), b"x").unwrap();
        std::fs::write(
            root.join("instances/1.20.1 Fabric/instance.cfg"),
            "InstanceType=OneSix\nname=Survie entre amis\niconKey=pomme\n",
        )
        .unwrap();
        std::fs::write(root.join("icons/pomme.png"), b"x").unwrap();
        let mc = Minecraft {
            user_dir: Some(root.clone()),
        };
        let games = mc.scan(&Options::new()).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Survie entre amis");
        assert_eq!(games[0].external_id, "1.20.1 Fabric");
        assert_eq!(mc.images("1.20.1 Fabric").icon.len(), 1);
        match mc.launch("1.20.1 Fabric") {
            LaunchTarget::Program { program, args, .. } => {
                assert_eq!(program, root.join(exe("MultiMC")));
                assert_eq!(args[2..], ["-l".to_string(), "1.20.1 Fabric".to_string()]);
            }
            other => panic!("{other:?}"),
        }
        // Dossier d'instances déplacé dans la configuration.
        std::fs::write(root.join("multimc.cfg"), "InstanceDir=mes-instances\n").unwrap();
        assert_eq!(instances_dir(&root), root.join("mes-instances"));
        // Sans emplacement valable : rien.
        assert!(from_user_dir(Path::new("/nexiste/pas")).is_none());
    }
}
