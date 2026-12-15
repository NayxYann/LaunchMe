// LaunchMe — lanceur de jeux et de logiciels.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod demo;
mod updater;

use std::cell::RefCell;
use std::rc::Rc;

use launchme_core::db::Library;
use launchme_core::model::{Item, Source, SourceKind, Space, format_playtime, initials};
use launchme_core::{VERSION, paths};
use slint::{Color, ModelRc, VecModel};

slint::include_modules!();

/// État partagé côté Rust.
struct App {
    library: Library,
    space: Space,
    search: String,
    /// -1 : tous ; -2 : récents ; sinon id de la source.
    filter: i64,
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let demo = std::env::args().any(|a| a == "--demo");
    let library = if demo {
        demo::library().expect("bibliothèque de démonstration")
    } else {
        match Library::open(&paths::database_path()) {
            Ok(l) => l,
            Err(e) => {
                log::error!("ouverture de la bibliothèque impossible : {e}");
                Library::open_in_memory().expect("bibliothèque en mémoire")
            }
        }
    };

    let ui = AppWindow::new().expect("création de la fenêtre");
    // Les traductions embarquées ne sont disponibles qu'une fois la fenêtre créée.
    select_language();
    ui.set_version(VERSION.into());
    ui.set_status_message(tr(if demo { "mode démonstration" } else { "prêt" }).into());

    let app = Rc::new(RefCell::new(App {
        library,
        space: Space::Games,
        search: String::new(),
        filter: -1,
    }));
    refresh(&ui, &app.borrow());

    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_space_changed(move |games| {
            let ui = ui_weak.unwrap();
            {
                let mut a = app.borrow_mut();
                a.space = if games { Space::Games } else { Space::Apps };
                a.filter = -1;
            }
            ui.set_selected(0);
            ui.set_active_source(-1);
            refresh(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_search_changed(move |text| {
            app.borrow_mut().search = text.to_string();
            let ui = ui_weak.unwrap();
            ui.set_selected(0);
            refresh(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_source_clicked(move |id| {
            app.borrow_mut().filter = id as i64;
            let ui = ui_weak.unwrap();
            ui.set_selected(0);
            refresh(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_selection_changed(move |id| {
            let ui = ui_weak.unwrap();
            let (values, total) = activity_for(&app.borrow().library, id as i64);
            ui.set_activity(ModelRc::new(VecModel::from(values)));
            ui.set_activity_total(total.into());
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_launch(move |id| {
            // Le lancement et le suivi arrivent en v0.2.
            log::info!("lancement demandé pour l'élément {id}");
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_message(tr("le lancement arrive dans la v0.2").into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_add_item(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_message(tr("l’ajout manuel arrive dans la v0.2").into());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_new_source(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_message(
                    tr("les sources personnalisées arrivent dans la v0.3").into(),
                );
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_open_settings(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_status_message(tr("les paramètres arrivent dans la v0.4").into());
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_refresh(move || {
            if let Some(ui) = ui_weak.upgrade() {
                refresh(&ui, &app.borrow());
                ui.set_status_message(tr("bibliothèque relue").into());
            }
        });
    }
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    updater::install(&ui);

    ui.run().expect("boucle d'événements");
}

/// Choisit la langue de l'interface d'après celle du système (français par défaut).
fn select_language() {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if !locale.starts_with("fr")
        && let Err(e) = slint::select_bundled_translation("en")
    {
        log::warn!("traduction anglaise indisponible : {e}");
    }
}

/// Traduction d'un texte côté Rust (même catalogue que l'interface).
pub fn tr(text: &str) -> String {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if locale.starts_with("fr") {
        return text.to_string();
    }
    match text {
        "mode démonstration" => "demo mode",
        "prêt" => "ready",
        "le lancement arrive dans la v0.2" => "launching comes in v0.2",
        "l’ajout manuel arrive dans la v0.2" => "adding items comes in v0.2",
        "les sources personnalisées arrivent dans la v0.3" => "custom sources come in v0.3",
        "les paramètres arrivent dans la v0.4" => "settings come in v0.4",
        "bibliothèque relue" => "library reloaded",
        "hier" => "yesterday",
        "aujourd’hui" => "today",
        "jamais" => "never",
        "en cours" => "running",
        "ajoutés à la main" => "added manually",
        "manuel" => "manual",
        "téléchargement de LaunchMe" => "downloading LaunchMe",
        "échec de la mise à jour" => "update failed",
        other => other,
    }
    .to_string()
}

/// Recharge les listes affichées depuis la bibliothèque.
fn refresh(ui: &AppWindow, app: &App) {
    let items = app.library.items(app.space).unwrap_or_default();
    let sources = app.library.sources(app.space).unwrap_or_default();
    let needle = app.search.to_lowercase();

    let mut shown: Vec<&Item> = items
        .iter()
        .filter(|i| needle.is_empty() || i.name.to_lowercase().contains(&needle))
        .filter(|i| match app.filter {
            -1 => true,
            -2 => i.last_played.is_some(),
            id => i.source_id == id,
        })
        .collect();
    if app.filter == -2 {
        // Récents : les 20 derniers joués, du plus récent au plus ancien.
        shown.sort_by_key(|i| std::cmp::Reverse(i.last_played));
        shown.truncate(20);
    }

    let views: Vec<ItemView> = shown.iter().map(|i| item_view(i, &sources)).collect();
    let source_views: Vec<SourceView> = sources
        .iter()
        .map(|s| SourceView {
            id: s.id as i32,
            name: if s.kind == SourceKind::Manual {
                tr("ajoutés à la main")
            } else {
                s.name.clone()
            }
            .into(),
            count: items.iter().filter(|i| i.source_id == s.id).count() as i32,
            tint: source_tint(s),
            icon: source_icon(&s.key).unwrap_or_default(),
            has_icon: source_icon(&s.key).is_some(),
        })
        .collect();

    // Activité du jeu sélectionné.
    let selected = (ui.get_selected().max(0) as usize).min(shown.len().saturating_sub(1));
    let (activity, total) = shown
        .get(selected)
        .map(|i| activity_for(&app.library, i.id))
        .unwrap_or_else(|| (vec![0.0; 14], String::new()));

    ui.set_items(ModelRc::new(VecModel::from(views)));
    ui.set_sources(ModelRc::new(VecModel::from(source_views)));
    ui.set_activity(ModelRc::new(VecModel::from(activity)));
    ui.set_activity_total(total.into());
    ui.set_games_count(app.library.count(Space::Games).unwrap_or(0) as i32);
    ui.set_apps_count(app.library.count(Space::Apps).unwrap_or(0) as i32);
}

fn activity_for(library: &Library, item_id: i64) -> (Vec<f32>, String) {
    let now = launchme_core::db::now();
    let today = now - now.rem_euclid(86_400);
    let days = library
        .daily_activity(item_id, today, 14)
        .unwrap_or_else(|_| vec![0; 14]);
    let max = days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let total: i64 = days.iter().sum();
    (
        days.iter().map(|d| *d as f32 / max).collect(),
        format_playtime(total),
    )
}

fn item_view(item: &Item, sources: &[Source]) -> ItemView {
    let source = sources.iter().find(|s| s.id == item.source_id);
    ItemView {
        id: item.id as i32,
        name: item.name.clone().into(),
        initials: initials(&item.name).into(),
        source: source
            .map(|s| {
                if s.kind == SourceKind::Manual {
                    tr("manuel")
                } else {
                    s.name.clone()
                }
            })
            .unwrap_or_default()
            .into(),
        playtime: format_playtime(item.playtime_secs).into(),
        last: last_played(item.last_played).into(),
        sessions: item.sessions as i32,
        tint: tint_for(&item.name),
        source_icon: source.and_then(|s| source_icon(&s.key)).unwrap_or_default(),
        has_source_icon: source.is_some_and(|s| source_icon(&s.key).is_some()),
        locked: source.is_some_and(Source::is_fixed),
        missing: item.missing,
    }
}

fn last_played(ts: Option<i64>) -> String {
    let Some(ts) = ts else { return tr("jamais") };
    let now = launchme_core::db::now();
    let days = (now - now.rem_euclid(86_400) - (ts - ts.rem_euclid(86_400))) / 86_400;
    match days {
        d if d <= 0 => tr("aujourd’hui"),
        1 => tr("hier"),
        d => format!("{d} j"),
    }
}

/// Logo blanc d'une source d'intégration (dossier `assets/icons/sources`).
fn source_icon(key: &str) -> Option<slint::Image> {
    macro_rules! svg {
        ($f:literal) => {
            include_bytes!(concat!("../../../assets/icons/sources/", $f, ".svg")).as_slice()
        };
    }
    let data: &[u8] = match key {
        "steam" => svg!("steam"),
        "epic" => svg!("epic-games"),
        "gog" => svg!("gog"),
        "battlenet" => svg!("battlenet"),
        "ea" => svg!("ea"),
        "ubisoft" => svg!("ubisoft"),
        "xbox" => svg!("xbox"),
        "riot" => svg!("riot-games"),
        "rockstar" => svg!("rockstar"),
        "itch" => svg!("itch-io"),
        "heroic" => svg!("heroic"),
        "lutris" => svg!("lutris"),
        "minecraft" => svg!("minecraft"),
        _ => return None,
    };
    slint::Image::load_from_svg_data(data).ok()
}

/// Couleur sourde et stable tirée du nom, pour les jaquettes générées.
fn tint_for(name: &str) -> Color {
    const PALETTE: [(u8, u8, u8); 12] = [
        (0x2f, 0x4f, 0x5c),
        (0x5c, 0x2f, 0x3e),
        (0x4b, 0x3a, 0x6b),
        (0x5c, 0x4a, 0x2f),
        (0x4f, 0x4a, 0x2a),
        (0x3a, 0x2f, 0x2a),
        (0x2f, 0x5c, 0x48),
        (0x5c, 0x3a, 0x2f),
        (0x35, 0x5c, 0x2f),
        (0x2f, 0x3f, 0x5c),
        (0x5c, 0x2f, 0x4f),
        (0x2f, 0x2f, 0x5c),
    ];
    let h = name
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = PALETTE[(h as usize) % PALETTE.len()];
    Color::from_rgb_u8(r, g, b)
}

fn source_tint(source: &Source) -> Color {
    match source.kind {
        SourceKind::Manual => Color::from_rgb_u8(0xa7, 0x8b, 0xfa),
        _ => source
            .color
            .as_deref()
            .and_then(parse_hex)
            .unwrap_or(Color::from_rgb_u8(0xd4, 0xd4, 0xda)),
    }
}

fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
