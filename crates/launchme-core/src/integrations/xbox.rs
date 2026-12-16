//! Xbox / Microsoft Store (Windows) : jeux PC Xbox et Game Pass.
//!
//! Les jeux sont des paquets d'application Windows. PowerShell
//! (`Get-AppxPackage`) donne leur dossier ; **un jeu y a un fichier
//! `MicrosoftGame.config`** (nom, exécutable, logo, identifiant de la boutique),
//! ce qui écarte les applications. Lancement : `shell:AppsFolder\<famille>!<appli>`,
//! comme le menu Démarrer. Jaquettes : catalogue public de la boutique Microsoft.

use std::path::{Path, PathBuf};

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, join_win, xml_attr,
    xml_text,
};
use crate::Result;
use crate::launch::ProcInfo;

/// Jeu décrit par le `MicrosoftGame.config` d'un dossier.
#[derive(Clone, Debug, PartialEq)]
pub struct XboxGame {
    pub family: String,
    pub app: String,
    pub name: String,
    pub dir: PathBuf,
    pub logo: Option<PathBuf>,
    pub store_id: Option<String>,
}

pub fn game_in(dir: &Path, family: &str) -> Option<XboxGame> {
    let config = std::fs::read_to_string(dir.join("MicrosoftGame.config")).ok()?;
    let name = xml_attr(&config, "ShellVisuals", "DefaultDisplayName")
        .filter(|n| !n.starts_with("ms-resource:"))
        .or_else(|| xml_attr(&config, "Identity", "Name"))?;
    let app = xml_attr(&config, "Executable", "Id").unwrap_or_else(|| "Game".into());
    let logo = ["Square150x150Logo", "StoreLogo", "Square44x44Logo"]
        .iter()
        .filter_map(|k| xml_attr(&config, "ShellVisuals", k))
        .map(|rel| join_win(dir, &rel))
        .find(|p| p.is_file());
    Some(XboxGame {
        family: family.to_string(),
        app,
        name,
        dir: dir.to_path_buf(),
        logo,
        store_id: xml_text(&config, "StoreId")
            .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric())),
    })
}

/// Identifiant externe : `famille!appli`.
fn external_id(g: &XboxGame) -> String {
    format!("{}!{}", g.family, g.app)
}

fn installed() -> Vec<XboxGame> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "Get-AppxPackage | Where-Object { -not $_.IsFramework -and $_.InstallLocation -and \\
                      (Test-Path (Join-Path $_.InstallLocation 'MicrosoftGame.config')) } | \\
                      ForEach-Object { $_.PackageFamilyName + '|' + $_.InstallLocation }";
        let Ok(out) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return Vec::new();
        };
        let mut games: Vec<XboxGame> = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let Some((family, dir)) = line.trim().split_once('|') else {
                continue;
            };
            if let Some(g) = game_in(Path::new(dir), family)
                && !games.iter().any(|x| x.family == g.family)
            {
                games.push(g);
            }
        }
        games
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Adresse « Démarrer » d'un jeu ; seuls des caractères de nom de paquet sont gardés.
pub fn shell_target(external_id: &str) -> String {
    let clean: String = external_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._-!".contains(*c))
        .collect();
    format!(r"shell:AppsFolder\{clean}")
}

pub struct Xbox;

impl Integration for Xbox {
    fn key(&self) -> &'static str {
        "xbox"
    }
    fn name(&self) -> &'static str {
        "Xbox"
    }
    fn detect(&self) -> Option<PathBuf> {
        // Présent sur tout Windows 10/11 ; « détecté » s'il y a des jeux.
        installed().first().map(|g| g.dir.clone())
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = installed()
            .into_iter()
            .map(|g| FoundGame {
                external_id: external_id(&g),
                name: g.name,
                install_dir: Some(g.dir),
            })
            .collect();
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        LaunchTarget::Program {
            program: PathBuf::from("explorer.exe"),
            args: vec![shell_target(external_id)],
            raw: false,
        }
    }
    fn launcher_running(&self, _procs: &[ProcInfo]) -> bool {
        false
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some(g) = installed()
            .into_iter()
            .find(|g| self::external_id(g) == external_id)
        {
            if let Some(logo) = g.logo {
                out.icon.push(ImageRef::File(logo));
            }
            if let Some(id) = g.store_id {
                let s = crate::images::msstore_images(&id);
                out.cover.extend(s.cover);
                out.background.extend(s.background);
                out.icon.extend(s.icon);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jeu_xbox() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("fh5");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("StoreLogo.png"), b"png").unwrap();
        std::fs::write(
            dir.join("MicrosoftGame.config"),
            r#"<?xml version="1.0"?><Game configVersion="1">
            <Identity Name="Microsoft.624F8B84B80" Publisher="CN=x" Version="1.0.0.0"/>
            <ExecutableList><Executable Name="ForzaHorizon5.exe" Id="ForzaHorizon5" TargetDeviceFamily="PC"/></ExecutableList>
            <StoreId>9NKX70BBCDRN</StoreId>
            <ShellVisuals DefaultDisplayName="Forza Horizon 5" PublisherDisplayName="Xbox" StoreLogo="StoreLogo.png"/>
            </Game>"#,
        )
        .unwrap();
        let g = game_in(&dir, "Microsoft.624F8B84B80_8wekyb3d8bbwe").unwrap();
        assert_eq!(g.name, "Forza Horizon 5");
        assert_eq!(g.store_id.as_deref(), Some("9NKX70BBCDRN"));
        assert!(g.logo.is_some());
        assert_eq!(
            shell_target(&external_id(&g)),
            r"shell:AppsFolder\Microsoft.624F8B84B80_8wekyb3d8bbwe!ForzaHorizon5"
        );
        assert_eq!(shell_target("a&b c!d"), r"shell:AppsFolder\abc!d");
    }
}
