//! Réglages de LaunchMe, rangés dans la table `settings` de la base.
//!
//! Chaque réglage a une clé texte et une valeur texte ; les valeurs absentes
//! prennent la valeur par défaut. L'enregistrement est immédiat.

use launchme_core::db::Library;

/// Comportement de la fenêtre au démarrage avec le système.
pub const START_MODES: [&str; 3] = ["normal", "minimized", "tray"];
/// Clic sur ✕.
pub const CLOSE_ACTIONS: [&str; 2] = ["quit", "tray"];
/// Fenêtre de LaunchMe au lancement d'un jeu.
pub const LAUNCH_WINDOW: [&str; 3] = ["stay", "minimize", "tray"];
/// Seuils des sessions courtes, en secondes.
pub const SESSION_MIN: [i64; 5] = [0, 30, 60, 120, 300];
/// Langues proposées.
pub const LANGUAGES: [&str; 3] = ["auto", "fr", "en"];
/// Tris de la bibliothèque.
pub const SORTS: [&str; 4] = ["name", "playtime", "last", "added"];
/// Délais avant la fermeture d'un launcher, en secondes.
pub const CLOSE_DELAYS: [i64; 6] = [0, 5, 10, 20, 30, 60];
/// Durées de « session courte » qui laissent le launcher ouvert, en secondes.
pub const SHORT_SESSIONS: [i64; 4] = [30, 60, 120, 300];
/// Styles de jaquettes SteamGridDB proposés ("" : tous).
pub const SGDB_STYLES: [&str; 6] = [
    "",
    "alternate",
    "blurred",
    "white_logo",
    "material",
    "no_logo",
];
/// Couleurs d'accent proposées.
/// Couleur d'accent affichée (proposée ou libre).
pub fn accent_hex(s: &Settings) -> &str {
    ACCENTS
        .get(s.accent)
        .copied()
        .or(s.accent_custom.as_deref())
        .unwrap_or(ACCENTS[0])
}

/// Onglets des paramètres qui ont des réglages (réinitialisation).
pub const RESET_SECTIONS: [i32; 6] = [0, 1, 7, 9, 2, 3];

/// Réglages d'un onglet des paramètres, pour « réinitialiser l'onglet ».
/// Le démarrage avec le système (réglage du système, pas de LaunchMe) n'y est
/// pas : on ne le change jamais sans un clic explicite sur son interrupteur.
pub fn section_keys(section: i32) -> &'static [&'static str] {
    match section {
        0 => &[
            "start.mode",
            "start.refresh",
            "close.action",
            "language",
            "update.check",
            "update.prerelease",
        ],
        1 => &["launch.window", "end.front", "session.min", "single.click"],
        7 => &[
            "close.delay",
            "close.keep-if-open",
            "close.keep-short",
            "close.short",
        ],
        9 => &[
            "images.auto",
            "images.by-name",
            "sgdb.enabled",
            "sgdb.covers",
            "sgdb.backgrounds",
            "sgdb.logos",
            "sgdb.icons",
            "sgdb.priority",
            "sgdb.style",
            "sgdb.nsfw",
            "sgdb.humor",
        ],
        2 => &[
            "ui.accent",
            "ui.theme",
            "ui.selection",
            "ui.activity",
            "ui.reduce-motion",
        ],
        3 => &["data.backups"],
        _ => &[],
    }
}

/// Réglages hors des onglets, remis aussi par « tout réinitialiser ».
pub const OTHER_KEYS: [&str; 3] = ["sort", "ui.uninstalled", "ui.sidebar_compact"];

pub const ACCENTS: [&str; 6] = [
    "#a78bfa", "#60a5fa", "#4ade80", "#fbbf24", "#f472b6", "#f87171",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub start_mode: usize,
    pub start_refresh: bool,
    pub close_action: usize,
    pub language: usize,
    pub update_check: bool,
    /// None : selon la version installée.
    pub update_prerelease: Option<bool>,
    pub launch_window: usize,
    pub end_front: bool,
    pub session_min: usize,
    pub single_click: bool,
    /// Index dans ACCENTS, ou ACCENTS.len() pour la couleur libre.
    pub accent: usize,
    /// Couleur libre « #rrggbb » (quand `accent == ACCENTS.len()`).
    pub accent_custom: Option<String>,
    /// Thème : 0 comme le système, 1 clair, 2 sombre.
    pub theme: usize,
    pub show_selection: bool,
    pub show_activity: bool,
    pub reduce_motion: bool,
    pub backups: bool,
    pub sort: usize,
    pub close_delay: usize,
    pub close_keep_if_open: bool,
    pub close_keep_short: bool,
    pub close_short: usize,
    pub images_auto: bool,
    pub images_by_name: bool,
    pub show_uninstalled: bool,
    pub sgdb_enabled: bool,
    pub sgdb_covers: bool,
    pub sgdb_backgrounds: bool,
    pub sgdb_logos: bool,
    pub sgdb_icons: bool,
    pub sgdb_priority: bool,
    pub sgdb_style: usize,
    pub sgdb_nsfw: bool,
    pub sgdb_humor: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_mode: 0,
            start_refresh: true,
            close_action: 0,
            language: 0,
            update_check: true,
            update_prerelease: None,
            launch_window: 1,
            end_front: true,
            session_min: 2,
            single_click: false,
            accent: 0,
            accent_custom: None,
            theme: 0,
            show_selection: true,
            show_activity: true,
            reduce_motion: false,
            backups: true,
            sort: 0,
            close_delay: 2,
            close_keep_if_open: true,
            close_keep_short: true,
            close_short: 1,
            images_auto: true,
            images_by_name: true,
            show_uninstalled: true,
            sgdb_enabled: true,
            sgdb_covers: true,
            sgdb_backgrounds: true,
            sgdb_logos: true,
            sgdb_icons: true,
            sgdb_priority: false,
            sgdb_style: 0,
            sgdb_nsfw: false,
            sgdb_humor: true,
        }
    }
}

fn index_of(list: &[&str], value: &str) -> Option<usize> {
    list.iter().position(|v| *v == value)
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Lit les réglages ; une valeur inconnue garde la valeur par défaut.
    pub fn load(lib: &Library) -> Self {
        let mut s = Self::default();
        let get = |k: &str| lib.setting(k).ok().flatten();
        let choice =
            |k: &str, list: &[&str], d: usize| get(k).and_then(|v| index_of(list, &v)).unwrap_or(d);
        let flag = |k: &str, d: bool| get(k).and_then(|v| parse_bool(&v)).unwrap_or(d);
        s.start_mode = choice("start.mode", &START_MODES, s.start_mode);
        s.start_refresh = flag("start.refresh", s.start_refresh);
        s.close_action = choice("close.action", &CLOSE_ACTIONS, s.close_action);
        s.language = choice("language", &LANGUAGES, s.language);
        s.update_check = flag("update.check", s.update_check);
        s.update_prerelease = get("update.prerelease").and_then(|v| parse_bool(&v));
        s.launch_window = choice("launch.window", &LAUNCH_WINDOW, s.launch_window);
        s.end_front = flag("end.front", s.end_front);
        s.session_min = get("session.min")
            .and_then(|v| v.parse::<i64>().ok())
            .and_then(|v| SESSION_MIN.iter().position(|m| *m == v))
            .unwrap_or(s.session_min);
        s.single_click = flag("single.click", s.single_click);
        s.accent = choice("ui.accent", &ACCENTS, s.accent);
        if let Some(hex) = get("ui.accent").filter(|h| !ACCENTS.contains(&h.as_str()))
            && crate::bank::parse_hex(&hex).is_some()
        {
            s.accent = ACCENTS.len();
            s.accent_custom = Some(hex);
        }
        s.theme = get("ui.theme")
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|v| *v < 3)
            .unwrap_or(s.theme);
        s.show_selection = flag("ui.selection", s.show_selection);
        s.show_activity = flag("ui.activity", s.show_activity);
        s.reduce_motion = flag("ui.reduce-motion", s.reduce_motion);
        s.backups = flag("data.backups", s.backups);
        s.sort = choice("sort", &SORTS, s.sort);
        let secs = |k: &str, list: &[i64], d: usize| {
            get(k)
                .and_then(|v| v.parse::<i64>().ok())
                .and_then(|v| list.iter().position(|m| *m == v))
                .unwrap_or(d)
        };
        s.close_delay = secs("close.delay", &CLOSE_DELAYS, s.close_delay);
        s.close_keep_if_open = flag("close.keep-if-open", s.close_keep_if_open);
        s.close_keep_short = flag("close.keep-short", s.close_keep_short);
        s.close_short = secs("close.short", &SHORT_SESSIONS, s.close_short);
        s.images_auto = flag("images.auto", s.images_auto);
        s.images_by_name = flag("images.by-name", s.images_by_name);
        s.show_uninstalled = flag("ui.uninstalled", s.show_uninstalled);
        s.sgdb_enabled = flag("sgdb.enabled", s.sgdb_enabled);
        s.sgdb_covers = flag("sgdb.covers", s.sgdb_covers);
        s.sgdb_backgrounds = flag("sgdb.backgrounds", s.sgdb_backgrounds);
        s.sgdb_logos = flag("sgdb.logos", s.sgdb_logos);
        s.sgdb_icons = flag("sgdb.icons", s.sgdb_icons);
        s.sgdb_priority = flag("sgdb.priority", s.sgdb_priority);
        s.sgdb_style = choice("sgdb.style", &SGDB_STYLES, s.sgdb_style);
        s.sgdb_nsfw = flag("sgdb.nsfw", s.sgdb_nsfw);
        s.sgdb_humor = flag("sgdb.humor", s.sgdb_humor);
        s
    }

    /// Modifie un réglage à partir de son nom et d'une valeur (index ou 0/1)
    /// venus de l'interface, puis l'enregistre. Renvoie `false` si la clé est inconnue.
    pub fn set(&mut self, lib: &Library, key: &str, value: i32) -> bool {
        let v = value.max(0) as usize;
        let b = value != 0;
        let stored: String = match key {
            "start.mode" if v < START_MODES.len() => {
                self.start_mode = v;
                START_MODES[v].into()
            }
            "start.refresh" => {
                self.start_refresh = b;
                bool_str(b)
            }
            "close.action" if v < CLOSE_ACTIONS.len() => {
                self.close_action = v;
                CLOSE_ACTIONS[v].into()
            }
            "language" if v < LANGUAGES.len() => {
                self.language = v;
                LANGUAGES[v].into()
            }
            "update.check" => {
                self.update_check = b;
                bool_str(b)
            }
            "update.prerelease" => {
                self.update_prerelease = Some(b);
                bool_str(b)
            }
            "launch.window" if v < LAUNCH_WINDOW.len() => {
                self.launch_window = v;
                LAUNCH_WINDOW[v].into()
            }
            "end.front" => {
                self.end_front = b;
                bool_str(b)
            }
            "session.min" if v < SESSION_MIN.len() => {
                self.session_min = v;
                SESSION_MIN[v].to_string()
            }
            "single.click" => {
                self.single_click = b;
                bool_str(b)
            }
            "ui.accent" if v < ACCENTS.len() => {
                self.accent = v;
                self.accent_custom = None;
                ACCENTS[v].into()
            }
            "ui.theme" if v < 3 => {
                self.theme = v;
                v.to_string()
            }
            "ui.selection" => {
                self.show_selection = b;
                bool_str(b)
            }
            "ui.activity" => {
                self.show_activity = b;
                bool_str(b)
            }
            "ui.reduce-motion" => {
                self.reduce_motion = b;
                bool_str(b)
            }
            "data.backups" => {
                self.backups = b;
                bool_str(b)
            }
            "sort" if v < SORTS.len() => {
                self.sort = v;
                SORTS[v].into()
            }
            "close.delay" if v < CLOSE_DELAYS.len() => {
                self.close_delay = v;
                CLOSE_DELAYS[v].to_string()
            }
            "close.keep-if-open" => {
                self.close_keep_if_open = b;
                bool_str(b)
            }
            "close.keep-short" => {
                self.close_keep_short = b;
                bool_str(b)
            }
            "close.short" if v < SHORT_SESSIONS.len() => {
                self.close_short = v;
                SHORT_SESSIONS[v].to_string()
            }
            "images.auto" => {
                self.images_auto = b;
                bool_str(b)
            }
            "sgdb.enabled" | "sgdb.covers" | "sgdb.backgrounds" | "sgdb.logos" | "sgdb.icons"
            | "sgdb.priority" | "sgdb.nsfw" | "sgdb.humor" => {
                let field = match key {
                    "sgdb.enabled" => &mut self.sgdb_enabled,
                    "sgdb.covers" => &mut self.sgdb_covers,
                    "sgdb.backgrounds" => &mut self.sgdb_backgrounds,
                    "sgdb.logos" => &mut self.sgdb_logos,
                    "sgdb.icons" => &mut self.sgdb_icons,
                    "sgdb.priority" => &mut self.sgdb_priority,
                    "sgdb.nsfw" => &mut self.sgdb_nsfw,
                    _ => &mut self.sgdb_humor,
                };
                *field = b;
                bool_str(b)
            }
            "sgdb.style" if v < SGDB_STYLES.len() => {
                self.sgdb_style = v;
                SGDB_STYLES[v].into()
            }
            "ui.uninstalled" => {
                self.show_uninstalled = b;
                bool_str(b)
            }
            "images.by-name" => {
                self.images_by_name = b;
                bool_str(b)
            }
            _ => return false,
        };
        if let Err(e) = lib.set_setting(key, &stored) {
            log::warn!("réglage {key} non enregistré : {e}");
        }
        true
    }

    /// Filtres SteamGridDB.
    pub fn sgdb_filters(&self) -> launchme_core::sgdb::Filters {
        launchme_core::sgdb::Filters {
            cover_style: SGDB_STYLES[self.sgdb_style].to_string(),
            nsfw: self.sgdb_nsfw,
            humor: self.sgdb_humor,
        }
    }

    /// Seuil des sessions courtes, en secondes.
    pub fn session_min_secs(&self) -> i64 {
        SESSION_MIN[self.session_min]
    }

    /// Code de langue choisi (`None` : langue du système).
    pub fn language_code(&self) -> Option<&'static str> {
        match self.language {
            1 => Some("fr"),
            2 => Some("en"),
            _ => None,
        }
    }
}

fn bool_str(b: bool) -> String {
    if b { "1" } else { "0" }.into()
}

/// Réglage oui/non libre (intégrations : `integration.steam.enabled`…).
pub fn flag(lib: &Library, key: &str, default: bool) -> bool {
    lib.setting(key)
        .ok()
        .flatten()
        .and_then(|v| parse_bool(&v))
        .unwrap_or(default)
}

pub fn set_flag(lib: &Library, key: &str, value: bool) {
    if let Err(e) = lib.set_setting(key, &bool_str(value)) {
        log::warn!("réglage {key} non enregistré : {e}");
    }
}

/// Date du jour (UTC) au format AAAA-MM-JJ, sans dépendance de calendrier.
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_date(secs.div_euclid(86_400))
}

/// Jours depuis le 1970-01-01 → date (algorithme de Howard Hinnant).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn chaque_reglage_reinitialisable_est_connu() {
        // Une faute de frappe dans section_keys ne réinitialiserait rien.
        let lib = launchme_core::db::Library::open_in_memory().unwrap();
        let mut s = super::Settings::default();
        for sec in super::RESET_SECTIONS {
            let keys = super::section_keys(sec);
            assert!(!keys.is_empty(), "onglet {sec} sans réglage");
            for k in keys {
                assert!(s.set(&lib, k, 0), "réglage inconnu : {k}");
            }
        }
    }

    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(20_438), "2025-12-16");
        assert_eq!(civil_date(11_016), "2000-02-29");
    }

    #[test]
    fn reglages_enregistres() {
        let lib = Library::open_in_memory().unwrap();
        let mut s = Settings::load(&lib);
        assert_eq!(s, Settings::default());
        assert!(s.set(&lib, "close.action", 1));
        assert!(s.set(&lib, "session.min", 4));
        assert!(s.set(&lib, "ui.selection", 0));
        assert!(s.set(&lib, "update.prerelease", 1));
        assert!(!s.set(&lib, "inconnu", 1));
        assert!(!s.set(&lib, "sort", 99));
        let relu = Settings::load(&lib);
        assert_eq!(relu, s);
        assert_eq!(relu.session_min_secs(), 300);
        assert_eq!(relu.update_prerelease, Some(true));
    }
}
