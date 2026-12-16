//! Modèle de données : un seul type d'élément pour les jeux et les logiciels.

use std::path::PathBuf;

/// Espace auquel appartient un élément ou une source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Space {
    Games,
    Apps,
}

impl Space {
    pub fn as_str(self) -> &'static str {
        match self {
            Space::Games => "games",
            Space::Apps => "apps",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "games" => Some(Space::Games),
            "apps" => Some(Space::Apps),
            _ => None,
        }
    }
}

/// Nature d'une source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// Intégration d'un launcher (Steam, Epic…) : source fixe.
    Integration,
    /// « Ajoutés à la main » : une par espace.
    Manual,
    /// Source créée par l'utilisateur (avec ou sans dossier surveillé).
    Custom,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceKind::Integration => "integration",
            SourceKind::Manual => "manual",
            SourceKind::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "integration" => Some(SourceKind::Integration),
            "manual" => Some(SourceKind::Manual),
            "custom" => Some(SourceKind::Custom),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub id: i64,
    pub kind: SourceKind,
    /// Identifiant stable : `steam`, `manual-games`, `custom-…`.
    pub key: String,
    pub name: String,
    pub space: Space,
    pub color: Option<String>,
    /// Nom d'une icône de la banque intégrée, ou chemin d'une icône importée.
    pub icon: Option<String>,
    /// Dossier surveillé d'une source personnalisée.
    pub folder: Option<PathBuf>,
    /// Ordre d'affichage (barre de gauche et cartes des intégrations).
    pub position: i64,
    pub enabled: bool,
}

impl Source {
    /// Une source est « fixe » si ses éléments ne peuvent pas être déplacés
    /// vers une source personnalisée (launchers, dossiers surveillés).
    pub fn is_fixed(&self) -> bool {
        match self.kind {
            SourceKind::Integration => true,
            SourceKind::Manual => false,
            SourceKind::Custom => self.folder.is_some(),
        }
    }
}

/// Façon d'afficher un élément dans les grilles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayStyle {
    Cover,
    Icon,
}

impl DisplayStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            DisplayStyle::Cover => "cover",
            DisplayStyle::Icon => "icon",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s == "icon" {
            DisplayStyle::Icon
        } else {
            DisplayStyle::Cover
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub source_id: i64,
    pub space: Space,
    pub name: String,
    /// Identifiant chez l'intégration (appid Steam…). Clé stable avec la source.
    pub external_id: Option<String>,
    pub exe: Option<PathBuf>,
    pub args: String,
    pub workdir: Option<PathBuf>,
    pub display: DisplayStyle,
    pub playtime_secs: i64,
    pub sessions: i64,
    /// Dernière utilisation, en secondes depuis l'époque Unix.
    pub last_played: Option<i64>,
    /// Élément disparu de sa source : conservé, marqué introuvable.
    pub missing: bool,
    /// Masqué par l'utilisateur (visible seulement dans « masqués »).
    pub hidden: bool,
    /// Mis en favori (source « favoris » de la barre de gauche).
    pub favorite: bool,
}

/// Données d'un élément ajouté à la main.
#[derive(Clone, Debug, Default)]
pub struct NewItem {
    pub name: String,
    pub exe: Option<PathBuf>,
    pub args: String,
    pub workdir: Option<PathBuf>,
}

/// Initiales affichées sur une jaquette générée (« Hades II » → « H2 »,
/// « Hollow Knight » → « HK »).
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c == ':' || c == '-')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = String::new();
    match words.as_slice() {
        [] => {}
        [one] => out.extend(one.chars().filter(|c| c.is_alphanumeric()).take(2)),
        [first, rest @ ..] => {
            out.extend(first.chars().find(|c| c.is_alphanumeric()));
            let second = rest.iter().find_map(|w| {
                roman_or_digit(w).or_else(|| w.chars().find(|c| c.is_alphanumeric()))
            });
            out.extend(second);
        }
    }
    out.to_uppercase()
}

fn roman_or_digit(word: &str) -> Option<char> {
    match word {
        "II" => Some('2'),
        "III" => Some('3'),
        "IV" => Some('4'),
        "V" => Some('5'),
        _ => word.chars().next().filter(|c| c.is_ascii_digit()),
    }
}

/// Durée lisible : « 42 h 18 », « 12 min », « — ».
pub fn format_playtime(secs: i64) -> String {
    if secs <= 0 {
        return "—".into();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    match (h, m) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initiales() {
        assert_eq!(initials("Hades II"), "H2");
        assert_eq!(initials("Hollow Knight"), "HK");
        assert_eq!(initials("Celeste"), "CE");
        assert_eq!(initials("Portal 2"), "P2");
        assert_eq!(initials("Baldur's Gate 3"), "BG");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn duree() {
        assert_eq!(format_playtime(0), "—");
        assert_eq!(format_playtime(12 * 60), "12 min");
        assert_eq!(format_playtime(3600 * 42 + 18 * 60), "42 h 18");
        assert_eq!(format_playtime(3600 * 61), "61 h");
    }

    #[test]
    fn source_fixe() {
        let mut s = Source {
            id: 1,
            kind: SourceKind::Custom,
            key: "custom-1".into(),
            name: "Émulateurs".into(),
            space: Space::Games,
            color: None,
            icon: None,
            folder: None,
            position: 0,
            enabled: true,
        };
        assert!(!s.is_fixed());
        s.folder = Some("D:/Jeux".into());
        assert!(s.is_fixed());
        s.kind = SourceKind::Integration;
        assert!(s.is_fixed());
    }
}
