//! Bibliothèque de démonstration (`launchme --demo`) : sert à vérifier
//! l'interface sans toucher aux vraies données.

use launchme_core::Result;
use launchme_core::db::{Library, now};
use launchme_core::model::{NewItem, Space};

pub fn library() -> Result<Library> {
    let mut lib = Library::open_in_memory()?;
    let steam = lib.ensure_integration_source("steam", "steam")?;
    let epic = lib.ensure_integration_source("epic", "epic games")?;
    let _ = (steam, epic);
    lib.move_source(epic, 1)?;

    let games = [
        ("Hollow Knight", 61),
        ("Hades II", 42),
        ("Celeste", 18),
        ("Outer Wilds", 24),
        ("Factorio", 230),
        ("Baldur's Gate 3", 140),
        ("Stardew Valley", 88),
        ("Disco Elysium", 31),
        ("Minecraft", 300),
        ("Portal 2", 12),
        ("Tunic", 14),
        ("Balatro", 52),
    ];
    let t = now();
    for (i, (name, hours)) in games.iter().enumerate() {
        let id = lib.add_manual_item(
            Space::Games,
            &NewItem {
                name: (*name).into(),
                ..Default::default()
            },
        )?;
        // Quelques sessions réparties sur les deux dernières semaines.
        let per = hours * 3600 / 4;
        for k in 0..4i64 {
            let start = t - ((i as i64 * 3 + k * 4) % 14) * 86_400 - 7200;
            let end = (start + per.min(5 * 3600)).min(t - 60);
            lib.record_session(id, start, end, 0)?;
        }
    }
    for name in ["Visual Studio Code", "Blender", "OBS Studio", "GIMP"] {
        lib.add_manual_item(
            Space::Apps,
            &NewItem {
                name: name.into(),
                ..Default::default()
            },
        )?;
    }
    Ok(lib)
}
