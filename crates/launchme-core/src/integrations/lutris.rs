//! Lutris (Linux) : lit sa base `pga.db` (lecture seule), y compris en Flatpak.
//!
//! - Jeux installés : table `games` (`installed = 1`) ; les jeux Steam de Lutris
//!   sont écartés (l'intégration Steam s'en charge).
//! - Lancement : `lutris lutris:rungameid/<id>` (ou via Flatpak).
//! - Jaquettes : `coverart/<slug>.jpg` ; icônes : `icons/hicolor/128x128/apps/lutris_<slug>.png`.

use std::path::PathBuf;

use rusqlite::{Connection, OpenFlags};

use super::{FoundGame, ImageRef, ImageSources, Integration, LaunchTarget, Options, any_running};
use crate::Result;
use crate::launch::ProcInfo;

#[derive(Default)]
pub struct Lutris {
    /// Dossier de données imposé (tests) : celui qui contient `pga.db`.
    pub data: Option<PathBuf>,
}

impl Lutris {
    /// (dossier de données, installé en Flatpak ?)
    fn data_dirs(&self) -> Vec<(PathBuf, bool)> {
        if let Some(d) = &self.data {
            return vec![(d.clone(), false)];
        }
        let mut out = Vec::new();
        if let Some(d) = dirs::data_dir() {
            out.push((d.join("lutris"), false));
        }
        if let Some(h) = dirs::home_dir() {
            out.push((h.join(".var/app/net.lutris.Lutris/data/lutris"), true));
        }
        out.into_iter()
            .filter(|(d, _)| d.join("pga.db").is_file())
            .collect()
    }
}

/// Jeu de la base : (id, nom, slug, dossier).
pub type LutrisGame = (i64, String, String, Option<PathBuf>);

/// Jeux installés d'une base `pga.db`.
pub fn read_games(db: &std::path::Path) -> Result<Vec<LutrisGame>> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut st = conn.prepare(
        "SELECT id, name, COALESCE(slug, ''), directory FROM games
         WHERE installed = 1 AND COALESCE(runner, '') <> 'steam' ORDER BY name COLLATE NOCASE",
    )?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?
                .filter(|d| !d.is_empty())
                .map(PathBuf::from),
        ))
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

impl Integration for Lutris {
    fn key(&self) -> &'static str {
        "lutris"
    }
    fn name(&self) -> &'static str {
        "Lutris"
    }
    fn detect(&self) -> Option<PathBuf> {
        self.data_dirs().into_iter().next().map(|(d, _)| d)
    }
    fn scan(&self, _opts: &Options) -> Result<Vec<FoundGame>> {
        let mut out = Vec::new();
        for (dir, _) in self.data_dirs() {
            for (id, name, _, install) in read_games(&dir.join("pga.db"))? {
                out.push(FoundGame {
                    external_id: id.to_string(),
                    name,
                    install_dir: install,
                });
            }
        }
        Ok(out)
    }
    fn launch(&self, external_id: &str) -> LaunchTarget {
        let id: String = external_id.chars().filter(char::is_ascii_digit).collect();
        let flatpak = self.data_dirs().first().is_some_and(|(_, f)| *f);
        let uri = format!("lutris:rungameid/{id}");
        if flatpak {
            LaunchTarget::Program {
                program: PathBuf::from("flatpak"),
                args: vec!["run".into(), "net.lutris.Lutris".into(), uri],
                raw: false,
            }
        } else {
            LaunchTarget::Program {
                program: PathBuf::from("lutris"),
                args: vec![uri],
                raw: false,
            }
        }
    }
    fn launcher_running(&self, procs: &[ProcInfo]) -> bool {
        any_running(procs, &["lutris"])
    }
    fn close(&self) -> Option<LaunchTarget> {
        Some(LaunchTarget::CloseProcesses(vec!["lutris".into()]))
    }
    fn images(&self, external_id: &str) -> ImageSources {
        let mut out = ImageSources::default();
        for (dir, _) in self.data_dirs() {
            let Ok(games) = read_games(&dir.join("pga.db")) else {
                continue;
            };
            let Some((_, _, slug, _)) = games.into_iter().find(|g| g.0.to_string() == external_id)
            else {
                continue;
            };
            if slug.is_empty() || slug.contains('/') || slug.contains("..") {
                continue;
            }
            let cover = dir.join("coverart").join(format!("{slug}.jpg"));
            if cover.is_file() {
                out.cover.push(ImageRef::File(cover));
            }
            let icon_base = dir.parent().map(|p| p.join("icons/hicolor/128x128/apps"));
            if let Some(icon) = icon_base.map(|b| b.join(format!("lutris_{slug}.png")))
                && icon.is_file()
            {
                out.icon.push(ImageRef::File(icon));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_lutris() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("lutris");
        std::fs::create_dir_all(data.join("coverart")).unwrap();
        let conn = Connection::open(data.join("pga.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, directory TEXT, installed INTEGER);
             INSERT INTO games VALUES (1, 'Celeste', 'celeste', 'linux', '/jeux/celeste', 1);
             INSERT INTO games VALUES (2, 'Portal', 'portal', 'steam', '', 1);
             INSERT INTO games VALUES (3, 'Ancien', 'ancien', 'wine', '', 0);",
        )
        .unwrap();
        drop(conn);
        std::fs::write(data.join("coverart/celeste.jpg"), b"x").unwrap();
        let l = Lutris { data: Some(data) };
        let games = l.scan(&Options::new()).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Celeste");
        assert_eq!(l.images("1").cover.len(), 1);
        match l.launch("1; rm") {
            LaunchTarget::Program { args, .. } => {
                assert_eq!(args, vec!["lutris:rungameid/1".to_string()])
            }
            other => panic!("{other:?}"),
        }
    }
}
