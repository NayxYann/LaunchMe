//! Barre de gauche : vues de la bibliothèque (« tous », « récents »,
//! « favoris ») et ordre des sections. Tout est rangé dans les réglages :
//!
//! - `nav.order` : clés des vues dans l'ordre, séparées par des virgules ;
//! - `nav.<clé>.hidden`, `nav.<clé>.name`, `nav.<clé>.color`, `nav.<clé>.icon` ;
//! - `nav.sources_first` : la section « sources » passe au-dessus.

use launchme_core::db::Library;

use crate::i18n::tr;
use crate::settings::{flag, set_flag};

/// Vue de la bibliothèque, réglages appliqués.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub key: &'static str,
    /// Filtre de la bibliothèque (-1 tous, -2 récents, -4 favoris).
    pub filter: i64,
    pub name: String,
    /// Nom d'une icône de la banque.
    pub icon: String,
    /// Couleur choisie (sinon : gris, accent quand la vue est ouverte).
    pub color: Option<String>,
    pub hidden: bool,
}

/// (clé, filtre, nom par défaut, icône par défaut, couleur par défaut)
const DEFAULTS: &[(&str, i64, &str, &str, Option<&str>)] = &[
    ("tous", -1, "tous", "library", None),
    ("recents", -2, "récents", "clock", None),
    ("favoris", -4, "favoris", "star", Some("#fde047")),
];

/// Ordre enregistré, nettoyé : clés inconnues ignorées, doublons retirés,
/// vues absentes ajoutées à la fin (une vue ajoutée plus tard apparaît).
pub fn parse_order(saved: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for part in saved.split(',').map(str::trim) {
        if let Some((key, ..)) = DEFAULTS.iter().find(|(k, ..)| *k == part)
            && !out.contains(key)
        {
            out.push(key);
        }
    }
    for (key, ..) in DEFAULTS {
        if !out.contains(key) {
            out.push(key);
        }
    }
    out
}

fn text(lib: &Library, key: &str) -> Option<String> {
    lib.setting(key)
        .ok()
        .flatten()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn set_text(lib: &Library, key: &str, value: &str) {
    if let Err(e) = lib.set_setting(key, value) {
        log::warn!("réglage {key} non enregistré : {e}");
    }
}

fn order(lib: &Library) -> Vec<&'static str> {
    parse_order(&text(lib, "nav.order").unwrap_or_default())
}

/// Toutes les vues, dans l'ordre choisi (masquées comprises).
pub fn views(lib: &Library) -> Vec<View> {
    order(lib)
        .into_iter()
        .filter_map(|key| DEFAULTS.iter().find(|(k, ..)| *k == key))
        .map(|&(key, filter, name, icon, color)| View {
            key,
            filter,
            name: text(lib, &format!("nav.{key}.name")).unwrap_or_else(|| tr(name)),
            icon: text(lib, &format!("nav.{key}.icon")).unwrap_or_else(|| icon.to_string()),
            color: text(lib, &format!("nav.{key}.color")).or(color.map(str::to_string)),
            hidden: flag(lib, &format!("nav.{key}.hidden"), false),
        })
        .collect()
}

/// Vue ouverte au démarrage (et en changeant d'espace) : la plus haute des
/// vues affichées ; « tous » si toutes sont masquées.
pub fn first_filter(lib: &Library) -> i64 {
    views(lib)
        .into_iter()
        .find(|v| !v.hidden)
        .map_or(-1, |v| v.filter)
}

pub fn view(lib: &Library, key: &str) -> Option<View> {
    views(lib).into_iter().find(|v| v.key == key)
}

/// Déplace une vue à la position `to` parmi les vues affichées.
pub fn move_view(lib: &Library, key: &str, to: usize) {
    let all = views(lib);
    let mut shown: Vec<&'static str> = all.iter().filter(|v| !v.hidden).map(|v| v.key).collect();
    let Some(from) = shown.iter().position(|k| *k == key) else {
        return;
    };
    let k = shown.remove(from);
    shown.insert(to.min(shown.len()), k);
    // Les vues masquées gardent leur place relative, à la fin.
    shown.extend(all.iter().filter(|v| v.hidden).map(|v| v.key));
    set_text(lib, "nav.order", &shown.join(","));
}

pub fn set_hidden(lib: &Library, key: &str, hidden: bool) {
    set_flag(lib, &format!("nav.{key}.hidden"), hidden);
}

/// Nom, couleur et icône d'une vue. Le nom par défaut n'est pas enregistré
/// (il reste traduit si la langue change) ; `None` remet la couleur d'origine.
pub fn save_style(lib: &Library, key: &str, name: &str, color: Option<&str>, icon: &str) {
    let Some(&(_, _, default_name, default_icon, _)) = DEFAULTS.iter().find(|(k, ..)| *k == key)
    else {
        return;
    };
    let name = name.trim();
    let name = if name == tr(default_name) || name == default_name {
        ""
    } else {
        name
    };
    set_text(lib, &format!("nav.{key}.name"), name);
    set_text(lib, &format!("nav.{key}.color"), color.unwrap_or(""));
    set_text(
        lib,
        &format!("nav.{key}.icon"),
        if icon == default_icon { "" } else { icon },
    );
}

pub fn sources_first(lib: &Library) -> bool {
    flag(lib, "nav.sources_first", false)
}

pub fn set_sources_first(lib: &Library, value: bool) {
    set_flag(lib, "nav.sources_first", value);
}

/// Remet la barre de gauche comme au premier jour (les sources gardent leur ordre).
pub fn reset(lib: &Library) {
    set_text(lib, "nav.order", "");
    set_sources_first(lib, false);
    for (key, ..) in DEFAULTS {
        set_hidden(lib, key, false);
        for part in ["name", "color", "icon"] {
            set_text(lib, &format!("nav.{key}.{part}"), "");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordre_nettoye() {
        assert_eq!(parse_order(""), ["tous", "recents", "favoris"]);
        assert_eq!(
            parse_order("favoris, inconnu,tous,favoris"),
            ["favoris", "tous", "recents"]
        );
    }

    #[test]
    fn vues_reglables() {
        let lib = Library::open_in_memory().unwrap();
        assert_eq!(first_filter(&lib), -1);
        move_view(&lib, "favoris", 0);
        assert_eq!(first_filter(&lib), -4);
        let keys: Vec<_> = views(&lib).iter().map(|v| v.key).collect();
        assert_eq!(keys, ["favoris", "tous", "recents"]);

        set_hidden(&lib, "recents", true);
        move_view(&lib, "tous", 0);
        let keys: Vec<_> = views(&lib).iter().map(|v| v.key).collect();
        assert_eq!(keys, ["tous", "favoris", "recents"]);
        assert!(view(&lib, "recents").unwrap().hidden);

        save_style(&lib, "favoris", "Mes chouchous", Some("#a78bfa"), "heart");
        let f = view(&lib, "favoris").unwrap();
        assert_eq!(
            (f.name.as_str(), f.color.as_deref(), f.icon.as_str()),
            ("Mes chouchous", Some("#a78bfa"), "heart")
        );
        // Nom par défaut et couleur d'origine : rien de figé.
        save_style(&lib, "favoris", "favoris", None, "star");
        let f = view(&lib, "favoris").unwrap();
        assert_eq!(f.color.as_deref(), Some("#fde047"));
        assert_eq!(text(&lib, "nav.favoris.name"), None);

        set_sources_first(&lib, true);
        assert!(sources_first(&lib));
        reset(&lib);
        assert!(!sources_first(&lib));
        assert!(!view(&lib, "recents").unwrap().hidden);
        assert_eq!(views(&lib)[0].key, "tous");
    }
}
