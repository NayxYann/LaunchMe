//! Bibliothèque SQLite : sources, éléments, sessions.
//!
//! Le schéma est versionné avec `PRAGMA user_version`. Avant une migration,
//! une copie de la base est gardée à côté (`launchme.db.bak-vN`).

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::Result;
use crate::model::{DisplayStyle, Item, NewItem, Source, SourceKind, Space};

/// Version actuelle du schéma.
pub const SCHEMA_VERSION: i32 = 5;

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE sources (
        id        INTEGER PRIMARY KEY,
        kind      TEXT NOT NULL,
        key       TEXT NOT NULL UNIQUE,
        name      TEXT NOT NULL,
        space     TEXT NOT NULL,
        color     TEXT,
        icon      TEXT,
        folder    TEXT,
        position  INTEGER NOT NULL,
        enabled   INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE items (
        id            INTEGER PRIMARY KEY,
        source_id     INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
        space         TEXT NOT NULL,
        name          TEXT NOT NULL,
        external_id   TEXT,
        exe           TEXT,
        args          TEXT NOT NULL DEFAULT '',
        workdir       TEXT,
        display       TEXT NOT NULL DEFAULT 'cover',
        playtime_secs INTEGER NOT NULL DEFAULT 0,
        sessions      INTEGER NOT NULL DEFAULT 0,
        last_played   INTEGER,
        missing       INTEGER NOT NULL DEFAULT 0,
        added_at      INTEGER NOT NULL,
        UNIQUE (source_id, external_id)
    );
    CREATE TABLE sessions (
        id       INTEGER PRIMARY KEY,
        item_id  INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        started  INTEGER NOT NULL,
        ended    INTEGER NOT NULL
    );
    CREATE INDEX sessions_item ON sessions(item_id, started);
    INSERT INTO sources (kind, key, name, space, position)
        VALUES ('manual', 'manual-games', 'ajoutés à la main', 'games', 1000),
               ('manual', 'manual-apps',  'ajoutés à la main', 'apps',  1000);
    "#,
    // v2 : réglages (affichage choisi, taille de la fenêtre…)
    r#"
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // v3 : images des éléments (jaquette, icône, fond)
    r#"
    CREATE TABLE images (
        item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
        kind    TEXT NOT NULL,
        file    TEXT NOT NULL,
        -- 1 : choisie par l'utilisateur, jamais remplacée automatiquement.
        manual  INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (item_id, kind)
    );
    "#,
    // v4 : éléments masqués
    r#"
    ALTER TABLE items ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
    "#,
    // v5 : favoris
    r#"
    ALTER TABLE items ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;
    "#,
];

/// Image enregistrée d'un élément.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredImage {
    pub item_id: i64,
    pub kind: String,
    pub file: PathBuf,
    pub manual: bool,
}

/// Données d'une source personnalisée.
#[derive(Clone, Debug, Default)]
pub struct SourceDraft {
    pub name: String,
    /// Couleur `#rrggbb`.
    pub color: Option<String>,
    /// Nom d'une icône de la banque intégrée.
    pub icon: Option<String>,
    pub folder: Option<PathBuf>,
}

/// Résultat d'une synchronisation de dossier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub added: usize,
    pub missing: usize,
}

pub struct Library {
    conn: Connection,
}

impl Library {
    /// Ouvre (ou crée) la bibliothèque et applique les migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let existed = path.exists();
        let conn = Connection::open(path)?;
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if existed && version < SCHEMA_VERSION && version > 0 {
            let backup = backup_path(path, version);
            std::fs::copy(path, &backup)?;
            log::info!("copie de sauvegarde avant migration : {}", backup.display());
        }
        Self::init(conn)
    }

    /// Sauvegarde quotidienne : copie cohérente de la base dans `dir`
    /// (`launchme-AAAA-MM-JJ.db`), au plus une par jour, `keep` copies gardées.
    /// Renvoie le chemin créé, ou `None` si la copie du jour existe déjà.
    pub fn daily_backup(&self, dir: &Path, today: &str, keep: usize) -> Result<Option<PathBuf>> {
        std::fs::create_dir_all(dir)?;
        let target = dir.join(format!("launchme-{today}.db"));
        if target.exists() {
            return Ok(None);
        }
        // VACUUM INTO : copie compacte et cohérente, même base ouverte.
        self.conn
            .execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
        let mut copies: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("launchme-") && n.ends_with(".db"))
            })
            .collect();
        copies.sort();
        while copies.len() > keep {
            let old = copies.remove(0);
            let _ = std::fs::remove_file(old);
        }
        Ok(Some(target))
    }

    /// Bibliothèque en mémoire (tests).
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version.max(0) as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i32)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<i32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    // ---------- sources ----------

    /// Sources d'un espace, dans l'ordre d'affichage.
    pub fn sources(&self, space: Space) -> Result<Vec<Source>> {
        let mut st = self.conn.prepare(
            "SELECT id, kind, key, name, space, color, icon, folder, position, enabled
             FROM sources WHERE space = ?1 ORDER BY position, id",
        )?;
        let rows = st.query_map(params![space.as_str()], |r| {
            Ok(Source {
                id: r.get(0)?,
                kind: SourceKind::parse(&r.get::<_, String>(1)?).unwrap_or(SourceKind::Custom),
                key: r.get(2)?,
                name: r.get(3)?,
                space: Space::parse(&r.get::<_, String>(4)?).unwrap_or(Space::Games),
                color: r.get(5)?,
                icon: r.get(6)?,
                folder: r.get::<_, Option<String>>(7)?.map(PathBuf::from),
                position: r.get(8)?,
                enabled: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Source « ajoutés à la main » d'un espace.
    pub fn manual_source_id(&self, space: Space) -> Result<i64> {
        let key = format!("manual-{}", space.as_str());
        Ok(self
            .conn
            .query_row("SELECT id FROM sources WHERE key = ?1", params![key], |r| {
                r.get(0)
            })?)
    }

    /// Ajoute une source d'intégration si elle n'existe pas encore ; renvoie son id.
    pub fn ensure_integration_source(&self, key: &str, name: &str) -> Result<i64> {
        if let Some(id) = self
            .conn
            .query_row("SELECT id FROM sources WHERE key = ?1", params![key], |r| {
                r.get(0)
            })
            .optional()?
        {
            return Ok(id);
        }
        let pos = self.next_position(Space::Games)?;
        self.conn.execute(
            "INSERT INTO sources (kind, key, name, space, position) VALUES ('integration', ?1, ?2, 'games', ?3)",
            params![key, name, pos],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Crée une source personnalisée ; renvoie son id.
    pub fn create_custom_source(&self, space: Space, draft: &SourceDraft) -> Result<i64> {
        let pos = self.next_position(space)?;
        let key = format!("custom-{}-{}", now(), pos);
        self.conn.execute(
            "INSERT INTO sources (kind, key, name, space, color, icon, folder, position)
             VALUES ('custom', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                key,
                draft.name,
                space.as_str(),
                draft.color,
                draft.icon,
                draft
                    .folder
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                pos
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Modifie une source : tout pour une source perso ; nom, couleur et icône
    /// pour « sans source » ; nom et couleur pour une intégration (son logo reste).
    pub fn update_source(&self, id: i64, draft: &SourceDraft) -> Result<()> {
        self.conn.execute(
            "UPDATE sources SET name = ?1, color = ?2,
                icon = CASE WHEN kind = 'integration' THEN NULL ELSE ?3 END,
                folder = CASE WHEN kind = 'custom' THEN ?4 ELSE NULL END
             WHERE id = ?5",
            params![
                draft.name,
                draft.color,
                draft.icon,
                draft
                    .folder
                    .as_ref()
                    .map(|f| f.to_string_lossy().into_owned()),
                id
            ],
        )?;
        Ok(())
    }

    /// Supprime une source personnalisée. Les éléments ajoutés à la main qu'elle
    /// contenait retournent dans « ajoutés à la main » ; ceux trouvés dans son
    /// dossier surveillé partent avec elle.
    pub fn delete_custom_source(&mut self, id: i64) -> Result<()> {
        let space: Option<String> = self
            .conn
            .query_row(
                "SELECT space FROM sources WHERE id = ?1 AND kind = 'custom'",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(space) = space.and_then(|s| Space::parse(&s)) else {
            return Ok(());
        };
        let manual = self.manual_source_id(space)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE items SET source_id = ?1 WHERE source_id = ?2 AND external_id IS NULL",
            params![manual, id],
        )?;
        tx.execute("DELETE FROM sources WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    /// Range un élément dans une autre source du même espace.
    pub fn move_item(&self, item_id: i64, source_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET source_id = ?1
             WHERE id = ?2 AND space = (SELECT space FROM sources WHERE id = ?1)",
            params![source_id, item_id],
        )?;
        Ok(())
    }

    /// Met une source en accord avec ce qu'on a trouvé dans son dossier :
    /// nouveaux éléments ajoutés, disparus marqués introuvables (jamais supprimés).
    /// Le nom choisi par l'utilisateur n'est jamais écrasé.
    pub fn sync_folder(
        &self,
        source_id: i64,
        space: Space,
        found: &[crate::watched::Found],
    ) -> Result<SyncReport> {
        self.in_transaction(|| self.sync_folder_inner(source_id, space, found))
    }

    fn sync_folder_inner(
        &self,
        source_id: i64,
        space: Space,
        found: &[crate::watched::Found],
    ) -> Result<SyncReport> {
        let known: Vec<String> = {
            let mut st = self.conn.prepare(
                "SELECT external_id FROM items WHERE source_id = ?1 AND external_id IS NOT NULL",
            )?;
            st.query_map(params![source_id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let mut report = SyncReport::default();
        for f in found {
            if !known.contains(&f.key) {
                report.added += 1;
            }
            self.conn.execute(
                "INSERT INTO items (source_id, space, name, external_id, exe, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (source_id, external_id) DO UPDATE SET exe = excluded.exe, missing = 0",
                params![source_id, space.as_str(), f.name, f.key, f.exe.to_string_lossy().into_owned(), now()],
            )?;
        }
        for key in known.iter().filter(|k| !found.iter().any(|f| &f.key == *k)) {
            report.missing += self.conn.execute(
                "UPDATE items SET missing = 1 WHERE source_id = ?1 AND external_id = ?2 AND missing = 0",
                params![source_id, key],
            )?;
        }
        Ok(report)
    }

    fn next_position(&self, space: Space) -> Result<i64> {
        let max: Option<i64> = self.conn.query_row(
            "SELECT MAX(position) FROM sources WHERE space = ?1 AND kind != 'manual'",
            params![space.as_str()],
            |r| r.get(0),
        )?;
        Ok(max.map_or(0, |m| m + 10))
    }

    /// Déplace une source à l'index `to` de la liste de son espace
    /// (glisser-déposer dans la barre de gauche ou les cartes d'intégrations).
    pub fn move_source(&mut self, source_id: i64, to: usize) -> Result<()> {
        let space: String = self.conn.query_row(
            "SELECT space FROM sources WHERE id = ?1",
            params![source_id],
            |r| r.get(0),
        )?;
        let space = Space::parse(&space).unwrap_or(Space::Games);
        let mut ids: Vec<i64> = self.sources(space)?.into_iter().map(|s| s.id).collect();
        let from = ids.iter().position(|&id| id == source_id).unwrap_or(0);
        let id = ids.remove(from);
        ids.insert(to.min(ids.len()), id);
        let tx = self.conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE sources SET position = ?1 WHERE id = ?2",
                params![(i as i64) * 10, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Place une source à l'endroit d'une autre. La barre n'affiche pas toutes
    /// les sources (intégrations absentes de ce système) : on vise donc une
    /// source affichée, pas un rang dans la liste complète.
    pub fn move_source_to(&mut self, source_id: i64, target_id: i64) -> Result<()> {
        if source_id == target_id {
            return Ok(());
        }
        let space: String = self.conn.query_row(
            "SELECT space FROM sources WHERE id = ?1",
            params![source_id],
            |r| r.get(0),
        )?;
        let space = Space::parse(&space).unwrap_or(Space::Games);
        let ids: Vec<i64> = self.sources(space)?.into_iter().map(|s| s.id).collect();
        let Some(to) = ids.iter().position(|&id| id == target_id) else {
            return Ok(());
        };
        self.move_source(source_id, to)
    }

    // ---------- éléments ----------

    /// Éléments d'un espace (introuvables compris), triés par nom.
    pub fn items(&self, space: Space) -> Result<Vec<Item>> {
        let mut st = self.conn.prepare(
            "SELECT i.id, i.source_id, i.space, i.name, i.external_id, i.exe, i.args, i.workdir,
                    i.display, i.playtime_secs, i.sessions, i.last_played, i.missing, i.hidden,
                    i.favorite
             FROM items i JOIN sources s ON s.id = i.source_id
             WHERE i.space = ?1 AND s.enabled = 1
             ORDER BY i.name COLLATE NOCASE",
        )?;
        let rows = st.query_map(params![space.as_str()], |r| {
            Ok(Item {
                id: r.get(0)?,
                source_id: r.get(1)?,
                space: Space::parse(&r.get::<_, String>(2)?).unwrap_or(Space::Games),
                name: r.get(3)?,
                external_id: r.get(4)?,
                exe: r.get::<_, Option<String>>(5)?.map(PathBuf::from),
                args: r.get(6)?,
                workdir: r.get::<_, Option<String>>(7)?.map(PathBuf::from),
                display: DisplayStyle::parse(&r.get::<_, String>(8)?),
                playtime_secs: r.get(9)?,
                sessions: r.get(10)?,
                last_played: r.get(11)?,
                missing: r.get(12)?,
                hidden: r.get(13)?,
                favorite: r.get(14)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Un élément par son identifiant.
    pub fn item(&self, id: i64) -> Result<Option<Item>> {
        let space: Option<String> = self
            .conn
            .query_row("SELECT space FROM items WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(space) = space.and_then(|s| Space::parse(&s)) else {
            return Ok(None);
        };
        Ok(self.items(space)?.into_iter().find(|i| i.id == id))
    }

    /// Modifie le nom, le programme, les arguments et le dossier d'un élément.
    pub fn update_item(&self, id: i64, item: &NewItem) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET name = ?1, exe = ?2, args = ?3, workdir = ?4, missing = 0 WHERE id = ?5",
            params![
                item.name,
                item.exe.as_ref().map(|p| p.to_string_lossy().into_owned()),
                item.args,
                item.workdir.as_ref().map(|p| p.to_string_lossy().into_owned()),
                id,
            ],
        )?;
        Ok(())
    }

    /// Retire un élément de LaunchMe (à la demande de l'utilisateur) :
    /// son historique de sessions part avec lui. Rien n'est désinstallé.
    pub fn remove_item(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM items WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---------- réglages ----------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Oublie un réglage : il reprend sa valeur par défaut.
    pub fn delete_setting(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Ajoute un élément « à la main » dans un espace.
    pub fn add_manual_item(&self, space: Space, item: &NewItem) -> Result<i64> {
        let source = self.manual_source_id(space)?;
        let display = match space {
            Space::Games => DisplayStyle::Cover,
            Space::Apps => DisplayStyle::Icon,
        };
        self.conn.execute(
            "INSERT INTO items (source_id, space, name, exe, args, workdir, display, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                source,
                space.as_str(),
                item.name,
                item.exe.as_ref().map(|p| p.to_string_lossy().into_owned()),
                item.args,
                item.workdir
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                display.as_str(),
                now(),
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Ajoute ou met à jour un élément trouvé par une intégration. La clé stable
    /// est `(source, identifiant externe)` : le temps de jeu, les images et les
    /// réglages sont conservés d'une actualisation à l'autre. Un élément
    /// retrouvé n'est plus marqué introuvable.
    pub fn upsert_found_item(
        &self,
        source_id: i64,
        space: Space,
        external_id: &str,
        name: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO items (source_id, space, name, external_id, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (source_id, external_id) DO UPDATE SET name = excluded.name, missing = 0",
            params![source_id, space.as_str(), name, external_id, now()],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM items WHERE source_id = ?1 AND external_id = ?2",
            params![source_id, external_id],
            |r| r.get(0),
        )?)
    }

    /// Enregistre une session terminée. Les sessions plus courtes que
    /// `min_secs` sont ignorées (lancement raté, mise à jour…).
    /// Renvoie `true` si la session a été comptée.
    pub fn record_session(
        &self,
        item_id: i64,
        started: i64,
        ended: i64,
        min_secs: i64,
    ) -> Result<bool> {
        let duration = ended - started;
        if duration < min_secs.max(0) {
            return Ok(false);
        }
        self.conn.execute(
            "INSERT INTO sessions (item_id, started, ended) VALUES (?1, ?2, ?3)",
            params![item_id, started, ended],
        )?;
        self.conn.execute(
            "UPDATE items SET playtime_secs = playtime_secs + ?1, sessions = sessions + 1,
                              last_played = MAX(COALESCE(last_played, 0), ?2)
             WHERE id = ?3",
            params![duration, ended, item_id],
        )?;
        Ok(true)
    }

    /// Temps joué par jour sur les `days` derniers jours (le plus ancien d'abord),
    /// pour le graphique d'activité. `today_start` : minuit local du jour courant.
    pub fn daily_activity(&self, item_id: i64, today_start: i64, days: usize) -> Result<Vec<i64>> {
        let mut out = vec![0i64; days];
        let first = today_start - (days as i64 - 1) * 86_400;
        let mut st = self
            .conn
            .prepare("SELECT started, ended FROM sessions WHERE item_id = ?1 AND ended > ?2")?;
        let rows = st.query_map(params![item_id, first], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (s, e) = row?;
            let day = ((s.max(first) - first) / 86_400) as usize;
            if day < days {
                out[day] += e - s.max(first);
            }
        }
        Ok(out)
    }

    /// Marque introuvable (ou retrouvé) un élément : jamais de suppression automatique.
    pub fn set_missing(&self, item_id: i64, missing: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET missing = ?1 WHERE id = ?2",
            params![missing, item_id],
        )?;
        Ok(())
    }

    /// Masque ou réaffiche un élément.
    /// Ajoute ou retire un élément des favoris.
    pub fn set_favorite(&self, id: i64, favorite: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET favorite = ?1 WHERE id = ?2",
            params![favorite, id],
        )?;
        Ok(())
    }

    pub fn set_hidden(&self, id: i64, hidden: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET hidden = ?1 WHERE id = ?2",
            params![hidden, id],
        )?;
        Ok(())
    }

    /// Change un élément d'espace (jeu ↔ logiciel). Un élément ajouté à la main
    /// passe dans « ajoutés à la main » de l'autre espace ; les autres gardent
    /// leur source (elle apparaît alors aussi dans l'autre espace).
    pub fn set_item_space(&self, id: i64, space: Space) -> Result<()> {
        let manual_target = self.manual_source_id(space)?;
        self.conn.execute(
            "UPDATE items SET space = ?1,
                source_id = CASE WHEN source_id IN (SELECT id FROM sources WHERE kind = 'manual')
                                 THEN ?2 ELSE source_id END
             WHERE id = ?3",
            params![space.as_str(), manual_target, id],
        )?;
        Ok(())
    }

    /// Ajoute les jeux possédés mais non installés d'une intégration (grisés).
    /// Ceux déjà connus ne sont pas touchés. Renvoie le nombre d'ajouts.
    pub fn add_owned(
        &self,
        source_id: i64,
        owned: &[crate::integrations::FoundGame],
    ) -> Result<usize> {
        self.in_transaction(|| self.add_owned_inner(source_id, owned))
    }

    fn add_owned_inner(
        &self,
        source_id: i64,
        owned: &[crate::integrations::FoundGame],
    ) -> Result<usize> {
        let mut n = 0;
        for g in owned {
            n += self.conn.execute(
                "INSERT INTO items (source_id, space, name, external_id, missing, added_at)
                 VALUES (?1, 'games', ?2, ?3, 1, ?4)
                 ON CONFLICT (source_id, external_id) DO NOTHING",
                params![source_id, g.name, g.external_id, now()],
            )?;
        }
        Ok(n)
    }

    /// Renomme un élément (jeux des intégrations : seul le nom se modifie).
    /// Arguments de lancement d'un élément (aussi pour un jeu de launcher).
    pub fn set_item_args(&self, id: i64, args: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET args = ?1 WHERE id = ?2",
            params![args, id],
        )?;
        Ok(())
    }

    pub fn rename_item(&self, id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET name = ?1 WHERE id = ?2",
            params![name, id],
        )?;
        Ok(())
    }

    /// Une source par son identifiant (quel que soit son espace).
    pub fn source(&self, id: i64) -> Result<Option<Source>> {
        Ok(self.all_sources()?.into_iter().find(|s| s.id == id))
    }

    /// Sources des deux espaces.
    pub fn all_sources(&self) -> Result<Vec<Source>> {
        let mut v = self.sources(Space::Games)?;
        v.extend(self.sources(Space::Apps)?);
        Ok(v)
    }

    /// Source d'une intégration (ou toute source) par sa clé.
    pub fn source_by_key(&self, key: &str) -> Result<Option<Source>> {
        for space in [Space::Games, Space::Apps] {
            if let Some(s) = self.sources(space)?.into_iter().find(|s| s.key == key) {
                return Ok(Some(s));
            }
        }
        Ok(None)
    }

    /// Active ou désactive une source (ses éléments sont masqués, pas supprimés).
    pub fn set_source_enabled(&self, id: i64, enabled: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE sources SET enabled = ?1 WHERE id = ?2",
            params![enabled, id],
        )?;
        Ok(())
    }

    /// Synchronise les jeux trouvés par une intégration : nouveaux ajoutés,
    /// dossier mis à jour, disparus marqués introuvables (jamais supprimés :
    /// temps de jeu et images sont gardés). Le nom choisi par l'utilisateur
    /// n'est pas écrasé.
    pub fn sync_integration(
        &self,
        source_id: i64,
        found: &[crate::integrations::FoundGame],
    ) -> Result<SyncReport> {
        self.in_transaction(|| self.sync_integration_inner(source_id, found))
    }

    /// Exécute `f` dans une transaction : des centaines d'écritures d'un coup
    /// au lieu d'une écriture disque par jeu (premier chargement bien plus rapide).
    fn in_transaction<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        match f() {
            Ok(v) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn sync_integration_inner(
        &self,
        source_id: i64,
        found: &[crate::integrations::FoundGame],
    ) -> Result<SyncReport> {
        let known: Vec<String> = {
            let mut st = self.conn.prepare(
                "SELECT external_id FROM items WHERE source_id = ?1 AND external_id IS NOT NULL",
            )?;
            st.query_map(params![source_id], |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let mut report = SyncReport::default();
        for g in found {
            if !known.contains(&g.external_id) {
                report.added += 1;
            }
            self.conn.execute(
                "INSERT INTO items (source_id, space, name, external_id, workdir, added_at)
                 VALUES (?1, 'games', ?2, ?3, ?4, ?5)
                 ON CONFLICT (source_id, external_id) DO UPDATE SET workdir = excluded.workdir, missing = 0",
                params![
                    source_id,
                    g.name,
                    g.external_id,
                    g.install_dir.as_ref().map(|d| d.to_string_lossy().into_owned()),
                    now()
                ],
            )?;
        }
        for key in known
            .iter()
            .filter(|k| !found.iter().any(|g| &g.external_id == *k))
        {
            report.missing += self.conn.execute(
                "UPDATE items SET missing = 1 WHERE source_id = ?1 AND external_id = ?2 AND missing = 0",
                params![source_id, key],
            )?;
        }
        Ok(report)
    }

    /// Enregistre l'image d'un élément (remplace la précédente).
    pub fn set_image(&self, item_id: i64, kind: &str, file: &Path, manual: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO images (item_id, kind, file, manual) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (item_id, kind) DO UPDATE SET file = excluded.file, manual = excluded.manual",
            params![item_id, kind, file.to_string_lossy().into_owned(), manual],
        )?;
        Ok(())
    }

    /// Retire l'image d'un élément (retour à l'automatique).
    pub fn clear_image(&self, item_id: i64, kind: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM images WHERE item_id = ?1 AND kind = ?2",
            params![item_id, kind],
        )?;
        Ok(())
    }

    /// Toutes les images enregistrées.
    pub fn images(&self) -> Result<Vec<StoredImage>> {
        let mut st = self
            .conn
            .prepare("SELECT item_id, kind, file, manual FROM images")?;
        let rows = st.query_map([], |r| {
            Ok(StoredImage {
                item_id: r.get(0)?,
                kind: r.get(1)?,
                file: PathBuf::from(r.get::<_, String>(2)?),
                manual: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Nombre d'éléments d'un espace (sources désactivées exclues).
    pub fn count(&self, space: Space) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM items i JOIN sources s ON s.id = i.source_id
             WHERE i.space = ?1 AND s.enabled = 1 AND i.hidden = 0",
            params![space.as_str()],
            |r| r.get(0),
        )?)
    }
}

fn backup_path(path: &Path, version: i32) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".bak-v{version}"));
    path.with_file_name(name)
}

/// Secondes depuis l'époque Unix.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> Library {
        Library::open_in_memory().unwrap()
    }

    #[test]
    fn schema_et_sources_manuelles() {
        let l = lib();
        assert_eq!(l.schema_version().unwrap(), SCHEMA_VERSION);
        let games = l.sources(Space::Games).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].kind, SourceKind::Manual);
        assert_eq!(l.sources(Space::Apps).unwrap().len(), 1);
    }

    #[test]
    fn ajout_et_espaces_separes() {
        let l = lib();
        let item = NewItem {
            name: "Celeste".into(),
            exe: Some("C:/Jeux/Celeste.exe".into()),
            ..Default::default()
        };
        l.add_manual_item(Space::Games, &item).unwrap();
        l.add_manual_item(
            Space::Apps,
            &NewItem {
                name: "VS Code".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let games = l.items(Space::Games).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].display, DisplayStyle::Cover);
        let apps = l.items(Space::Apps).unwrap();
        assert_eq!(apps[0].display, DisplayStyle::Icon);
    }

    #[test]
    fn sessions_courtes_ignorees() {
        let l = lib();
        let id = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Tunic".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(!l.record_session(id, 1000, 1030, 60).unwrap());
        assert!(l.record_session(id, 2000, 5600, 60).unwrap());
        let it = &l.items(Space::Games).unwrap()[0];
        assert_eq!(it.playtime_secs, 3600);
        assert_eq!(it.sessions, 1);
        assert_eq!(it.last_played, Some(5600));
    }

    #[test]
    fn activite_par_jour() {
        let l = lib();
        let id = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Hades II".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let today = 100 * 86_400;
        l.record_session(id, today + 3600, today + 7200, 0).unwrap();
        l.record_session(id, today - 86_400, today - 86_400 + 600, 0)
            .unwrap();
        let days = l.daily_activity(id, today, 14).unwrap();
        assert_eq!(days.len(), 14);
        assert_eq!(days[13], 3600);
        assert_eq!(days[12], 600);
    }

    #[test]
    fn deplacer_une_source_sur_une_autre() {
        // « epic » est cachée (absente du système) : la barre affiche
        // steam, gog, manual-games ; on vise une source, pas un rang.
        let mut l = lib();
        let steam = l.ensure_integration_source("steam", "steam").unwrap();
        l.ensure_integration_source("epic", "epic games").unwrap();
        let gog = l.ensure_integration_source("gog", "gog").unwrap();
        let keys = |l: &Library| {
            l.sources(Space::Games)
                .unwrap()
                .into_iter()
                .map(|s| s.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&l), ["steam", "epic", "gog", "manual-games"]);
        // steam glissée d'un cran vers le bas, sur gog : elle passe après gog.
        l.move_source_to(steam, gog).unwrap();
        assert_eq!(keys(&l), ["epic", "gog", "steam", "manual-games"]);
        // gog remontée sur… elle-même : rien ne change.
        l.move_source_to(gog, gog).unwrap();
        assert_eq!(keys(&l), ["epic", "gog", "steam", "manual-games"]);
        // steam remontée sur gog : elle repasse devant.
        l.move_source_to(steam, gog).unwrap();
        assert_eq!(keys(&l), ["epic", "steam", "gog", "manual-games"]);
    }

    #[test]
    fn reordonner_les_sources() {
        let mut l = lib();
        let steam = l.ensure_integration_source("steam", "steam").unwrap();
        let epic = l.ensure_integration_source("epic", "epic games").unwrap();
        let keys = |l: &Library| {
            l.sources(Space::Games)
                .unwrap()
                .into_iter()
                .map(|s| s.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&l), ["steam", "epic", "manual-games"]);
        l.move_source(epic, 0).unwrap();
        assert_eq!(keys(&l), ["epic", "steam", "manual-games"]);
        l.move_source(epic, 99).unwrap();
        assert_eq!(keys(&l), ["steam", "manual-games", "epic"]);
        assert_eq!(
            l.ensure_integration_source("steam", "steam").unwrap(),
            steam
        );
    }

    #[test]
    fn element_d_integration_stable() {
        let l = lib();
        let steam = l.ensure_integration_source("steam", "steam").unwrap();
        let id = l
            .upsert_found_item(steam, Space::Games, "1145350", "Hades II")
            .unwrap();
        l.record_session(id, 0, 7200, 0).unwrap();
        l.set_missing(id, true).unwrap();
        // Actualisation suivante : même identifiant, nom corrigé, temps de jeu conservé.
        let again = l
            .upsert_found_item(steam, Space::Games, "1145350", "Hades II (2025)")
            .unwrap();
        assert_eq!(again, id);
        let it = &l.items(Space::Games).unwrap()[0];
        assert_eq!(it.name, "Hades II (2025)");
        assert_eq!(it.playtime_secs, 7200);
        assert!(!it.missing);
    }

    #[test]
    fn modifier_et_retirer() {
        let l = lib();
        let id = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Celest".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        l.record_session(id, 0, 600, 0).unwrap();
        l.update_item(
            id,
            &NewItem {
                name: "Celeste".into(),
                args: "-fs".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let it = l.item(id).unwrap().unwrap();
        assert_eq!(
            (it.name.as_str(), it.args.as_str(), it.playtime_secs),
            ("Celeste", "-fs", 600)
        );
        l.remove_item(id).unwrap();
        assert!(l.item(id).unwrap().is_none());
        assert_eq!(l.count(Space::Games).unwrap(), 0);
    }

    #[test]
    fn reglages() {
        let l = lib();
        assert_eq!(l.setting("view").unwrap(), None);
        l.set_setting("view", "2").unwrap();
        l.set_setting("view", "1").unwrap();
        assert_eq!(l.setting("view").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn migration_avec_sauvegarde() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launchme.db");
        {
            // Base au schéma v1, comme laissée par la 0.1.
            let c = Connection::open(&path).unwrap();
            c.execute_batch(MIGRATIONS[0]).unwrap();
            c.pragma_update(None, "user_version", 1).unwrap();
        }
        let l = Library::open(&path).unwrap();
        assert_eq!(l.schema_version().unwrap(), SCHEMA_VERSION);
        assert!(dir.path().join("launchme.db.bak-v1").exists());
    }

    #[test]
    fn sources_personnalisees() {
        let mut l = lib();
        let draft = SourceDraft {
            name: "Émulateurs".into(),
            color: Some("#a78bfa".into()),
            icon: Some("cartouche".into()),
            folder: None,
        };
        let id = l.create_custom_source(Space::Games, &draft).unwrap();
        let item = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Dolphin".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        l.move_item(item, id).unwrap();
        assert_eq!(l.item(item).unwrap().unwrap().source_id, id);
        // Pas de déplacement vers un autre espace.
        let apps = l.manual_source_id(Space::Apps).unwrap();
        l.move_item(item, apps).unwrap();
        assert_eq!(l.item(item).unwrap().unwrap().source_id, id);
        // Supprimer la source : l'élément revient dans « ajoutés à la main ».
        l.delete_custom_source(id).unwrap();
        let back = l.item(item).unwrap().unwrap();
        assert_eq!(back.source_id, l.manual_source_id(Space::Games).unwrap());
        assert_eq!(l.sources(Space::Games).unwrap().len(), 1);
    }

    #[test]
    fn synchronisation_d_un_dossier() {
        use crate::watched::Found;
        let l = lib();
        let draft = SourceDraft {
            name: "Jeux DRM-free".into(),
            folder: Some("/jeux".into()),
            ..Default::default()
        };
        let id = l.create_custom_source(Space::Games, &draft).unwrap();
        let f = |k: &str| Found {
            key: k.into(),
            name: k.into(),
            exe: format!("/jeux/{k}/{k}.exe").into(),
        };
        assert_eq!(
            l.sync_folder(id, Space::Games, &[f("A"), f("B")]).unwrap(),
            SyncReport {
                added: 2,
                missing: 0
            }
        );
        // L'utilisateur renomme A ; B disparaît ; C apparaît.
        let a = l
            .items(Space::Games)
            .unwrap()
            .into_iter()
            .find(|i| i.name == "A")
            .unwrap()
            .id;
        l.update_item(
            a,
            &NewItem {
                name: "Mon A".into(),
                exe: Some("/jeux/A/A.exe".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            l.sync_folder(id, Space::Games, &[f("A"), f("C")]).unwrap(),
            SyncReport {
                added: 1,
                missing: 1
            }
        );
        let items = l.items(Space::Games).unwrap();
        assert!(items.iter().any(|i| i.name == "Mon A" && !i.missing));
        assert!(items.iter().any(|i| i.name == "B" && i.missing));
        // B revient : il n'est plus introuvable.
        l.sync_folder(id, Space::Games, &[f("A"), f("B"), f("C")])
            .unwrap();
        assert!(l.items(Space::Games).unwrap().iter().all(|i| !i.missing));
    }

    #[test]
    fn introuvable_mais_conserve() {
        let l = lib();
        let id = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Dolphin".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        l.set_missing(id, true).unwrap();
        let it = &l.items(Space::Games).unwrap()[0];
        assert!(it.missing);
    }

    #[test]
    fn fichier_et_reouverture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("launchme.db");
        {
            let l = Library::open(&path).unwrap();
            l.add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Factorio".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let l = Library::open(&path).unwrap();
        assert_eq!(l.count(Space::Games).unwrap(), 1);
    }

    #[test]
    fn sauvegardes_quotidiennes() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(&dir.path().join("launchme.db")).unwrap();
        let backups = dir.path().join("sauvegardes");
        for day in 1..=7 {
            let d = format!("2026-12-{day:02}");
            assert!(lib.daily_backup(&backups, &d, 5).unwrap().is_some());
            assert!(lib.daily_backup(&backups, &d, 5).unwrap().is_none());
        }
        let mut names: Vec<_> = std::fs::read_dir(&backups)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), 5);
        assert_eq!(names[0], "launchme-2026-12-03.db");
        // La copie est une base valide.
        let copy = Library::open(&backups.join("launchme-2026-12-07.db")).unwrap();
        assert!(copy.sources(crate::model::Space::Games).is_ok());
    }

    #[test]
    fn integration_et_images() {
        use crate::integrations::FoundGame;
        let l = Library::open_in_memory().unwrap();
        let steam = l.ensure_integration_source("steam", "Steam").unwrap();
        let g = |id: &str, name: &str| FoundGame {
            external_id: id.into(),
            name: name.into(),
            install_dir: Some(PathBuf::from(format!("/jeux/{name}"))),
        };
        let r = l
            .sync_integration(steam, &[g("1", "Celeste"), g("2", "Hades")])
            .unwrap();
        assert_eq!(r.added, 2);
        assert_eq!(l.count(Space::Games).unwrap(), 2);
        let hades = l
            .items(Space::Games)
            .unwrap()
            .into_iter()
            .find(|i| i.name == "Hades")
            .unwrap();
        assert_eq!(hades.workdir.as_deref(), Some(Path::new("/jeux/Hades")));
        l.set_image(hades.id, "cover", Path::new("/img/a.jpg"), false)
            .unwrap();
        l.set_image(hades.id, "cover", Path::new("/img/b.jpg"), true)
            .unwrap();
        let imgs = l.images().unwrap();
        assert_eq!(imgs.len(), 1);
        assert!(imgs[0].manual && imgs[0].file == Path::new("/img/b.jpg"));
        // Désinstallé : grisé, temps et image gardés.
        let r = l.sync_integration(steam, &[g("1", "Celeste")]).unwrap();
        assert_eq!((r.added, r.missing), (0, 1));
        assert!(l.item(hades.id).unwrap().unwrap().missing);
        assert_eq!(l.images().unwrap().len(), 1);
        // Source désactivée : éléments non comptés.
        l.set_source_enabled(steam, false).unwrap();
        assert_eq!(l.count(Space::Games).unwrap(), 0);
        assert!(!l.source_by_key("steam").unwrap().unwrap().enabled);
        // Possédé non installé : ajouté grisé, une seule fois.
        l.set_source_enabled(steam, true).unwrap();
        assert_eq!(
            l.add_owned(steam, &[g("9", "Portal"), g("1", "Celeste")])
                .unwrap(),
            1
        );
        let portal = l
            .items(Space::Games)
            .unwrap()
            .into_iter()
            .find(|i| i.name == "Portal")
            .unwrap();
        assert!(portal.missing);
        // Masqué : hors des listes et du compte.
        let before = l.count(Space::Games).unwrap();
        l.set_hidden(portal.id, true).unwrap();
        assert_eq!(l.count(Space::Games).unwrap(), before - 1);
        assert!(l.item(portal.id).unwrap().unwrap().hidden);
        l.set_favorite(portal.id, true).unwrap();
        assert!(l.item(portal.id).unwrap().unwrap().favorite);
        l.set_favorite(portal.id, false).unwrap();
        assert!(!l.item(portal.id).unwrap().unwrap().favorite);
        // Jeu Steam rangé dans les logiciels : garde sa source.
        l.set_item_space(portal.id, Space::Apps).unwrap();
        let moved = l.item(portal.id).unwrap().unwrap();
        assert_eq!((moved.space, moved.source_id), (Space::Apps, steam));
        // Élément ajouté à la main : passe dans « ajoutés à la main » des logiciels.
        let m = l
            .add_manual_item(
                Space::Games,
                &NewItem {
                    name: "Outil".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        l.set_item_space(m, Space::Apps).unwrap();
        assert_eq!(
            l.item(m).unwrap().unwrap().source_id,
            l.manual_source_id(Space::Apps).unwrap()
        );
        l.set_source_enabled(steam, false).unwrap();
        // Retirer l'élément retire ses images.
        l.remove_item(hades.id).unwrap();
        assert!(l.images().unwrap().is_empty());
    }

    #[test]
    fn apparence_des_sources() {
        let l = lib();
        let steam = l.ensure_integration_source("steam", "Steam").unwrap();
        let draft = SourceDraft {
            name: "Mon Steam".into(),
            color: Some("#7dd3fc".into()),
            icon: Some("heart".into()),
            folder: Some(PathBuf::from("/ailleurs")),
        };
        l.update_source(steam, &draft).unwrap();
        let s = l.source(steam).unwrap().unwrap();
        // Intégration : nom et couleur, ni icône ni dossier.
        assert_eq!(s.name, "Mon Steam");
        assert_eq!(s.color.as_deref(), Some("#7dd3fc"));
        assert_eq!((s.icon, s.folder), (None, None));
        // Le nom choisi survit à une nouvelle lecture du launcher.
        assert_eq!(
            l.ensure_integration_source("steam", "Steam").unwrap(),
            steam
        );
        assert_eq!(l.source(steam).unwrap().unwrap().name, "Mon Steam");

        let manual = l
            .all_sources()
            .unwrap()
            .into_iter()
            .find(|s| s.key == "manual-games")
            .unwrap();
        l.update_source(manual.id, &draft).unwrap();
        let m = l.source(manual.id).unwrap().unwrap();
        assert_eq!(m.icon.as_deref(), Some("heart"));
        assert_eq!(m.folder, None);
    }
}
