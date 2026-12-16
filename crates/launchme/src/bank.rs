//! Banque d'icônes et palette des sources personnalisées.
//! Icônes Lucide (ISC), traits blancs, recolorées par l'interface.

use slint::{Color, Image};

macro_rules! bank {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../assets/icons/bank/", $name, ".svg")).as_slice())),*]
    };
}

/// (nom enregistré dans la base, SVG)
pub const ICONS: &[(&str, &[u8])] = bank!(
    "gamepad-2",
    "joystick",
    "swords",
    "ghost",
    "trophy",
    "crown",
    "star",
    "heart",
    "zap",
    "rocket",
    "puzzle",
    "dices",
    "music",
    "film",
    "code",
    "palette",
    "folder",
    "hard-drive",
    "cpu",
    "globe",
    "package",
    "library",
    "clock",
);

/// Couleurs proposées (format enregistré dans la base).
pub const PALETTE: &[&str] = &[
    "#e6e6ea", "#a78bfa", "#7dd3fc", "#86efac", "#fde047", "#fdba74", "#f9a8d4", "#fca5a5",
    "#8b8b96",
];

pub fn icon(name: &str) -> Option<Image> {
    ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, svg)| Image::load_from_svg_data(svg).ok())
}

pub fn icon_index(name: Option<&str>) -> usize {
    name.and_then(|n| ICONS.iter().position(|(i, _)| *i == n))
        .unwrap_or(0)
}

/// Position d'une couleur dans la palette (None si elle n'y est pas).
pub fn color_position(hex: &str) -> Option<usize> {
    PALETTE.iter().position(|c| c.eq_ignore_ascii_case(hex))
}

pub fn color_index(hex: Option<&str>) -> usize {
    hex.and_then(|h| PALETTE.iter().position(|c| c.eq_ignore_ascii_case(h)))
        .unwrap_or(1)
}

/// Code « #rrggbb » d'une couleur.
pub fn to_hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

pub fn to_hex_shared(c: Color) -> slint::SharedString {
    to_hex(c).into()
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hexadecimal() {
        let c = parse_hex("#7DD3FC").unwrap();
        assert_eq!(to_hex(c), "#7dd3fc");
        assert!(parse_hex("#12345").is_none());
        assert!(parse_hex("zzzzzz").is_none());
    }

    #[test]
    fn toutes_les_icones_se_chargent() {
        for (name, _) in ICONS {
            assert!(icon(name).is_some(), "icône illisible : {name}");
        }
        assert_eq!(color_index(Some("#A78BFA")), 1);
        assert_eq!(icon_index(Some("rocket")), 9);
    }
}
