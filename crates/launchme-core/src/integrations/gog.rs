//! GOG (Windows) : jeux déclarés dans le registre par GOG Galaxy et les
//! installateurs GOG (`HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<id>`).
//! Les jeux GOG se lancent directement (sans DRM) ; Galaxy reste facultatif.

use std::collections::HashMap;
use std::path::PathBuf;

use super::{
    FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running, split_args,
};
use crate::Result;
use crate::launch::ProcInfo;

/// Jeu GOG lu dans le registre.
#[derive(Clone, Debug, PartialEq)]
pub struct GogGame {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    pub dir: Option<PathBuf>,
    pub args: Vec<String>,
}

/// Jeu GOG d'après les valeurs d'une clé (`None` : extension ou incomplet).
pub fn from_values(key: &str, v: &HashMap<String, String>) -> Option<GogGame> {
    let get = |k: &str| v.get(k).filter(|s| !s.is_empty());
    // Une extension dépend d'un autre jeu.
    if get("dependson").is_some() {
        return None;
    }
    let id = get("gameid").cloned().unwrap_or_else(|| key.to_string());
    if !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(GogGame {
        id,
        name: get("gamename")?.clone(),
        exe: PathBuf::from(get("exe")?),
        dir: get("path").map(PathBuf::from),
        args: get("launchparam")
            .map(|p| split_args(p))
            .unwrap_or_default(),
    })
}

fn games() -> Vec<GogGame> {
    #[cfg(windows)]
    {
        let mut out: Vec<GogGame> = Vec::new();
        for base in [
            r"SOFTWARE\WOW6432Node\GOG.com\Games",
            r"SOFTWARE\GOG.com\Games",
        ] {
            for (key, values) in super::registry::subkeys(base) {
                if let Some(g) = from_values(&key, &values)
                    && !out.iter().any(|x| x.id == g.id)
                {
                    out.push(g);
                }
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub struct Gog;

impl Integration for Gog {
    fn key(&self) -> &'static str {
        "gog"
    }
    fn name(&self) -> &'static str {
        "GOG"
    }
    fn detect(&self) -> Option<PathBuf> {
        if !cfg!(windows) {
            return None;
        }
        let galaxy = std::env::var("ProgramFiles(x86)")
            .map(|p| PathBuf::from(p).join("GOG Galaxy"))
            .ok()
            .filter(|p| p.is_dir());
        galaxy.or_else(|| {
            games()
                .first()
                .and_then(|g| g.dir.clone().or_else(|| g.exe.parent().map(Into::into)))
        })
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out: Vec<FoundGame> = games()
            .into_iter()
            .filter(|g| g.exe.is_file())
            .map(|g| FoundGame {
                external_id: g.id,
                name: g.name,
                install_dir: g.dir.or_else(|| g.exe.parent().map(Into::into)),
            })
            .collect();
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        match games().into_iter().find(|g| g.id == external_id) {
            Some(g) => LaunchTarget::Program {
                program: g.exe,
                args: g.args,
                raw: false,
            },
            None => LaunchTarget::Uri(format!(
                "goggalaxy://openGameView/{}",
                external_id
                    .chars()
                    .filter(char::is_ascii_digit)
                    .collect::<String>()
            )),
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["galaxyclient.exe"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec![
            "GalaxyClient.exe".into(),
        ]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        if let Some(g) = games().into_iter().find(|g| g.id == external_id) {
            out.icon.push(ImageRef::File(g.exe));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jeux_gog() {
        let v = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let g = from_values(
            "1207658924",
            &v(&[
                ("gamename", "Witcher 3"),
                ("exe", r"C:\GOG\Witcher 3\bin\x64\witcher3.exe"),
                ("path", r"C:\GOG\Witcher 3"),
                ("launchparam", "-skipIntro \"a b\""),
            ]),
        )
        .unwrap();
        assert_eq!(g.args, vec!["-skipIntro".to_string(), "a b".to_string()]);
        // Extension : écartée.
        assert!(
            from_values(
                "1",
                &v(&[("gamename", "DLC"), ("exe", "x"), ("dependson", "12")])
            )
            .is_none()
        );
    }
}
