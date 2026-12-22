// LaunchMe — lanceur de jeux et de logiciels.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod bank;
mod demo;
mod i18n;
mod launchers;
mod nav;
mod runner;
mod settings;
mod system;
mod tray;
mod uninstall;
mod updater;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use launchme_core::db::Library;
use launchme_core::exeinfo;
use launchme_core::model::{Item, NewItem, Source, SourceKind, Space, format_playtime, initials};
use launchme_core::{VERSION, paths};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};
use slint::{Color, Model, ModelRc, VecModel};

pub use i18n::tr;

slint::include_modules!();

/// État partagé côté Rust.
pub struct App {
    library: Library,
    space: Space,
    search: String,
    /// -1 : tous ; -2 : récents ; -3 : masqués ; -4 : favoris ; sinon id de la source.
    filter: i64,
    /// Élément en cours de modification dans la fenêtre d'ajout (None : ajout).
    editing: Option<i64>,
    /// Source personnalisée ouverte dans sa fenêtre (None : création).
    editing_source: Option<i64>,
    /// Vue de la bibliothèque ouverte dans la fenêtre de personnalisation.
    editing_view: Option<&'static str>,
    /// Résumé de la dernière analyse des dossiers, affiché avec « bibliothèque relue ».
    scan_note: Option<String>,
    running: Option<runner::Running>,
    settings: settings::Settings,
    /// Résultat de la dernière recherche de mise à jour (paramètres).
    update_status: String,
    demo: bool,
    /// Fermeture d'un launcher en attente (compte à rebours).
    closing: Option<runner::Closing>,
    /// État des intégrations à la dernière recherche (clé → état).
    integration_states: std::collections::HashMap<String, launchers::State>,
    /// Erreur d'enregistrement d'une clé personnelle, par intégration.
    secret_errors: std::collections::HashMap<String, String>,
    /// Page d'intégration ouverte dans les paramètres.
    integration_page: Option<String>,
    /// Éléments dont les images sont chargées (premier, dernier exclu) :
    /// ceux à l'écran et un peu autour. Les autres n'occupent pas de mémoire.
    image_window: (usize, usize),
    /// Clé SteamGridDB enregistrée (lu une fois : le trousseau peut être lent).
    sgdb_key_set: Option<bool>,
    /// Résultat de la vérification de la clé SteamGridDB.
    sgdb_status: String,
}

/// Nom de la clé SteamGridDB dans le trousseau.
pub const SGDB_SECRET: &str = "steamgriddb.api";

/// Progression : recherche des launchers (fait, total, nom) et des images (fait, total).
type Progress = (Option<(usize, usize, &'static str)>, Option<(usize, usize)>);

thread_local! {
    static PROGRESS: RefCell<Progress> =
        const { RefCell::new((None, None)) };
    /// Actualisation demandée (regroupée).
    static REFRESH_TIMER: slint::Timer = slint::Timer::default();
}

/// Demande une actualisation : plusieurs demandes rapprochées n'en font qu'une.
pub fn request_refresh() {
    REFRESH_TIMER.with(|t| {
        if !t.running() {
            t.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(250),
                || with_ui(|ui, app| refresh(ui, &app.borrow())),
            );
        }
    });
}

/// Progression de la recherche des launchers (`None` : terminée).
pub fn set_scan_progress(p: Option<(usize, usize, &'static str)>) {
    PROGRESS.with(|s| s.borrow_mut().0 = p);
    show_progress();
}

/// Progression de la recherche d'images (terminée quand `done == total`).
pub fn set_image_progress(done: usize, total: usize) {
    PROGRESS.with(|s| s.borrow_mut().1 = (done < total).then_some((done, total)));
    show_progress();
}

fn show_progress() {
    let (scan, imgs) = PROGRESS.with(|s| *s.borrow());
    with_ui(|ui, _| {
        let (text, value) = match (scan, imgs) {
            (Some((d, t, name)), _) => (
                format!("{} {d}/{t} · {name}", tr("lecture des launchers")),
                d as f32 / t.max(1) as f32,
            ),
            (None, Some((d, t))) => (
                format!("{} {d}/{t}", tr("recherche des images")),
                d as f32 / t.max(1) as f32,
            ),
            (None, None) => (String::new(), 1.0),
        };
        ui.set_loading(scan.is_some() || imgs.is_some());
        ui.set_loading_text(text.into());
        ui.set_loading_progress(value);
        ui.set_welcome_scanning(scan.is_some());
    });
}

/// Éléments chargés autour de ceux qui sont visibles.
const IMAGE_MARGIN: usize = 24;

/// État de l'application et fenêtre, accessibles depuis le fil de l'interface.
type Shared = (Rc<RefCell<App>>, slint::Weak<AppWindow>);

thread_local! {
    /// Accès à l'état depuis les retours des fils d'arrière-plan
    /// (`invoke_from_event_loop` exige des fermetures `Send`).
    static APP: RefCell<Option<Shared>> = const { RefCell::new(None) };
    /// Icône de la zone de notification (absente si le système n'en a pas).
    static TRAY: RefCell<Option<tray::Handle>> = const { RefCell::new(None) };
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let demo = std::env::args().any(|a| a == "--demo");
    let autostarted = std::env::args().any(|a| a == system::AUTOSTART_ARG);

    // Instance unique : un second lancement montre la fenêtre déjà ouverte.
    if !demo && system::signal_existing() {
        log::info!("LaunchMe est déjà ouvert : fenêtre affichée");
        return;
    }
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

    let settings = settings::Settings::load(&library);
    launchers::load_paths(&library);
    let ui = AppWindow::new().expect("création de la fenêtre");
    // Les traductions embarquées ne sont disponibles qu'une fois la fenêtre créée.
    i18n::apply_language(settings.language_code());
    apply_settings(&ui, &settings);
    if !demo && settings.backups {
        backup(&library);
    }
    ui.set_version(VERSION.into());
    ui.set_status_message(tr(if demo { "mode démonstration" } else { "prêt" }).into());

    // Réglages retenus : affichage et taille de la fenêtre.
    if let Some(v) = library
        .setting("view")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i32>().ok())
    {
        ui.set_view(v.clamp(0, 2));
    }
    let saved_size = (
        library
            .setting("window.width")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok()),
        library
            .setting("window.height")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f32>().ok()),
    );
    if let (Some(w), Some(h)) = saved_size {
        ui.window()
            .set_size(slint::LogicalSize::new(w.max(1100.0), h.max(700.0)));
    }

    let first_view = nav::first_filter(&library);
    let app = Rc::new(RefCell::new(App {
        library,
        space: Space::Games,
        search: String::new(),
        filter: first_view,
        editing: None,
        editing_source: None,
        editing_view: None,
        scan_note: None,
        running: None,
        settings,
        update_status: String::new(),
        demo,
        closing: None,
        integration_states: Default::default(),
        secret_errors: Default::default(),
        integration_page: None,
        image_window: (0, 48),
        sgdb_key_set: None,
        sgdb_status: String::new(),
    }));
    APP.with(|a| *a.borrow_mut() = Some((app.clone(), ui.as_weak())));
    ui.set_active_source(first_view as i32);
    refresh(&ui, &app.borrow());
    // Dossiers surveillés relus au démarrage (en arrière-plan).
    if app.borrow().settings.start_refresh {
        scan_folders(&ui, &app);
    } else {
        art::auto_fetch(&app);
    }
    if !demo {
        system::become_primary(|| {
            let _ = slint::invoke_from_event_loop(|| with_ui(|ui, _| show_window(ui)));
        });
    }

    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_space_changed(move |games| {
            let ui = ui_weak.unwrap();
            {
                let mut a = app.borrow_mut();
                a.space = if games { Space::Games } else { Space::Apps };
                a.filter = nav::first_filter(&a.library);
            }
            ui.set_selected(0);
            ui.set_active_source(app.borrow().filter as i32);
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
            // Pendant une partie, le bandeau reste sur le jeu lancé.
            if app.borrow().running.is_some() {
                return;
            }
            let (values, total) = activity_for(&app.borrow().library, id as i64);
            ui.set_activity(ModelRc::new(VecModel::from(values)));
            ui.set_activity_total(total.into());
            show_background(&ui, Some(id as i64));
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_visible_range(move |first, last| {
            let ui = ui_weak.unwrap();
            let (first, last) = (first.max(0) as usize, last.max(0) as usize);
            let (w0, w1) = app.borrow().image_window;
            // Fenêtre encore valable (avec un peu de marge) : rien à faire.
            let margin = IMAGE_MARGIN / 3;
            if first >= w0 + margin.min(w0) && last + margin <= w1 {
                return;
            }
            let window = (first.saturating_sub(IMAGE_MARGIN), last + IMAGE_MARGIN);
            app.borrow_mut().image_window = window;
            apply_image_window(&ui, window);
        });
    }
    {
        let app = app.clone();
        ui.on_view_changed(move |v| {
            let _ = app.borrow().library.set_setting("view", &v.to_string());
        });
    }

    // ---- lancement et suivi ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_launch(move |id| {
            let ui = ui_weak.unwrap();
            if let Err(message) = runner::launch(&ui, &app, id as i64) {
                log::warn!("{message}");
                ui.set_status_message(message.clone().into());
                // Programme disparu : on propose tout de suite de le corriger.
                if message == tr("programme introuvable") {
                    open_editor(&ui, &app, id as i64);
                    ui.set_dialog_error(
                        tr("Le programme est introuvable : il a peut-être été déplacé ou désinstallé.").into(),
                    );
                }
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_tracking_started(move || runner::on_started(&ui_weak.unwrap()));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_tracking_ended(move || runner::on_ended(&ui_weak.unwrap(), &app));
    }
    {
        let app = app.clone();
        ui.on_stop_tracking(move || runner::stop(&app));
    }

    // ---- ajout / modification ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_add_item(move || {
            let ui = ui_weak.unwrap();
            open_new(&ui, &app, None);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_edit_item(move |id| open_editor(&ui_weak.unwrap(), &app, id as i64));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_dialog_browse_exe(move || {
            let ui = ui_weak.unwrap();
            let mut dialog = rfd::FileDialog::new().set_title(tr("Choisir un programme"));
            if cfg!(windows) {
                dialog = dialog
                    .add_filter(tr("Programmes"), &["exe", "bat", "cmd"])
                    .add_filter(tr("Tous les fichiers"), &["*"]);
            }
            if let Some(path) = dialog.pick_file() {
                fill_from_path(&ui, &path);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_dialog_browse_dir(move || {
            let ui = ui_weak.unwrap();
            if let Some(dir) = rfd::FileDialog::new()
                .set_title(tr("Choisir le dossier de travail"))
                .pick_folder()
            {
                ui.set_dialog_workdir(dir.to_string_lossy().into_owned().into());
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_dialog_save(move || save_dialog(&ui_weak.unwrap(), &app));
    }

    // ---- menu d'un jeu ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_open_folder(move |id| {
            let ui = ui_weak.unwrap();
            let item = app.borrow().library.item(id as i64).ok().flatten();
            let dir = item.and_then(|i| {
                i.workdir
                    .filter(|d| d.is_dir())
                    .or_else(|| i.exe.and_then(|e| e.parent().map(Path::to_path_buf)))
            });
            match dir.filter(|d| d.is_dir()) {
                Some(d) => {
                    if let Err(e) = open::that(&d) {
                        ui.set_status_message(
                            format!("{} : {e}", tr("dossier impossible à ouvrir")).into(),
                        );
                    }
                }
                None => ui.set_status_message(tr("dossier introuvable").into()),
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_remove_item(move |id| {
            let ui = ui_weak.unwrap();
            let name = app
                .borrow()
                .library
                .item(id as i64)
                .ok()
                .flatten()
                .map(|i| i.name);
            if app
                .borrow()
                .running
                .as_ref()
                .is_some_and(|r| r.item_id == id as i64)
            {
                ui.set_status_message(tr("impossible de retirer un jeu en cours").into());
                return;
            }
            if app.borrow().library.remove_item(id as i64).is_ok() {
                launchme_core::images::remove_item_files(&paths::images_dir(), id as i64);
                ui.set_selected(0);
                refresh(&ui, &app.borrow());
                ui.set_status_message(
                    format!("{} {}", name.unwrap_or_default(), tr("retiré de LaunchMe")).into(),
                );
            }
        });
    }

    // ---- sources personnalisées ----
    ui.set_source_palette(ModelRc::new(VecModel::from(
        bank::PALETTE
            .iter()
            .filter_map(|h| parse_hex(h))
            .collect::<Vec<_>>(),
    )));
    ui.set_source_icons(ModelRc::new(VecModel::from(
        bank::ICONS
            .iter()
            .map(|(n, _)| BankIcon {
                name: (*n).into(),
                icon: bank::icon(n).unwrap_or_default(),
            })
            .collect::<Vec<_>>(),
    )));
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_new_source(move || {
            let ui = ui_weak.unwrap();
            app.borrow_mut().editing_source = None;
            app.borrow_mut().editing_view = None;
            ui.set_source_dialog_mode(0);
            ui.set_source_dialog_has_fixed_icon(false);
            ui.set_source_dialog_editing(false);
            ui.set_source_dialog_games(app.borrow().space == Space::Games);
            ui.set_source_dialog_name("".into());
            ui.set_source_dialog_folder("".into());
            ui.set_source_dialog_color(1);
            ui.set_source_dialog_icon(0);
            ui.set_source_dialog_error("".into());
            ui.set_source_dialog_open(true);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_edit_source(move |id| {
            let ui = ui_weak.unwrap();
            let Some(src) = app.borrow().library.source(id as i64).ok().flatten() else {
                return;
            };
            app.borrow_mut().editing_source = Some(src.id);
            app.borrow_mut().editing_view = None;
            ui.set_source_dialog_editing(true);
            ui.set_source_dialog_mode(match src.kind {
                SourceKind::Custom => 0,
                SourceKind::Manual => 1,
                _ => 2,
            });
            // Intégration : son logo reste, seule la couleur se choisit.
            let logo = (src.kind == SourceKind::Integration)
                .then(|| source_icon(&src.key))
                .flatten();
            ui.set_source_dialog_has_fixed_icon(logo.is_some());
            ui.set_source_dialog_fixed_icon(logo.unwrap_or_default());
            ui.set_source_dialog_games(src.space == Space::Games);
            ui.set_source_dialog_name(source_name(&src).into());
            ui.set_source_dialog_folder(
                src.folder
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_source_dialog_color(dialog_color(&src.kind, src.color.as_deref()));
            if let Some(c) = src.color.as_deref().and_then(bank::parse_hex) {
                ui.set_source_dialog_custom_color(c);
            }
            let default_icon = if src.kind == SourceKind::Manual {
                "package"
            } else {
                "gamepad-2"
            };
            ui.set_source_dialog_icon(bank::icon_index(Some(
                src.icon.as_deref().unwrap_or(default_icon),
            )) as i32);
            ui.set_source_dialog_error("".into());
            ui.set_source_dialog_open(true);
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_source_browse_folder(move || {
            let ui = ui_weak.unwrap();
            if let Some(dir) = rfd::FileDialog::new()
                .set_title(tr("Choisir le dossier à surveiller"))
                .pick_folder()
            {
                ui.set_source_dialog_folder(dir.to_string_lossy().into_owned().into());
                if ui.get_source_dialog_name().trim().is_empty() {
                    let name = dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.set_source_dialog_name(name.into());
                }
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_source_save(move || {
            let ui = ui_weak.unwrap();
            let name = ui.get_source_dialog_name().trim().to_string();
            let folder = ui.get_source_dialog_folder().trim().to_string();
            // -2 : couleur libre ; -1 : couleur d'origine.
            let color = match ui.get_source_dialog_color() {
                -2 => Some(bank::to_hex(ui.get_source_dialog_custom_color())),
                i if i >= 0 => bank::PALETTE.get(i as usize).map(|c| (*c).to_string()),
                _ => None,
            };
            let icon = bank::ICONS
                .get(ui.get_source_dialog_icon() as usize)
                .map(|(n, _)| (*n).to_string());
            // Vue de la bibliothèque (tous, récents, favoris).
            if let Some(key) = app.borrow_mut().editing_view.take() {
                nav::save_style(
                    &app.borrow().library,
                    key,
                    &name,
                    color.as_deref(),
                    icon.as_deref().unwrap_or(""),
                );
                ui.set_source_dialog_open(false);
                refresh(&ui, &app.borrow());
                return;
            }
            if name.is_empty() {
                ui.set_source_dialog_error(tr("Donne un nom à cette source.").into());
                return;
            }
            if !folder.is_empty() && !Path::new(&folder).is_dir() {
                ui.set_source_dialog_error(tr("Ce dossier n’existe pas.").into());
                return;
            }
            let draft = launchme_core::db::SourceDraft {
                name: name.clone(),
                color,
                icon,
                folder: (!folder.is_empty()).then(|| PathBuf::from(&folder)),
            };
            let space = if ui.get_source_dialog_games() {
                Space::Games
            } else {
                Space::Apps
            };
            let editing = app.borrow().editing_source;
            let result = match editing {
                Some(id) => app.borrow().library.update_source(id, &draft),
                None => app
                    .borrow()
                    .library
                    .create_custom_source(space, &draft)
                    .map(|_| ()),
            };
            if let Err(e) = result {
                ui.set_source_dialog_error(
                    format!("{} : {e}", tr("enregistrement impossible")).into(),
                );
                return;
            }
            ui.set_source_dialog_open(false);
            if editing.is_none() && space != app.borrow().space {
                app.borrow_mut().space = space;
                ui.set_games_space(space == Space::Games);
            }
            refresh(&ui, &app.borrow());
            ui.set_status_message(
                format!("{} « {name} » {}", tr("source"), tr("enregistrée")).into(),
            );
            if draft.folder.is_some() {
                scan_folders(&ui, &app);
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_delete_source(move |_| {
            let ui = ui_weak.unwrap();
            let Some(id) = app.borrow_mut().editing_source.take() else {
                return;
            };
            if app.borrow_mut().library.delete_custom_source(id).is_ok() {
                if ui.get_active_source() == id as i32 {
                    {
                        let f = nav::first_filter(&app.borrow().library);
                        app.borrow_mut().filter = f;
                    }
                    ui.set_active_source(app.borrow().filter as i32);
                }
                refresh(&ui, &app.borrow());
                ui.set_status_message(tr("source supprimée").into());
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_reorder_source(move |id, to| {
            let ui = ui_weak.unwrap();
            // « to » est un rang dans la liste affichée : on vise la source qui
            // s'y trouve (des sources peuvent être cachées sur ce système).
            let Some(target) = ui.get_sources().row_data(to.max(0) as usize) else {
                return;
            };
            if app
                .borrow_mut()
                .library
                .move_source_to(id as i64, target.id as i64)
                .is_ok()
            {
                refresh(&ui, &app.borrow());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_open_settings(move || {
            let ui = ui_weak.unwrap();
            fill_settings(&ui, &app.borrow());
            // Toujours rouvert sur « général » (sauf lien direct, ex. « à propos »).
            if !ui.get_settings_direct() {
                ui.set_settings_section(0);
            }
            ui.set_settings_direct(false);
            ui.set_settings_open(true);
            read_sgdb_key(&app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_setting_changed(move |key, value| {
            let ui = ui_weak.unwrap();
            change_setting(&ui, &app, key.as_str(), value);
        });
    }
    {
        // Couleur d'accent libre : appliquée et enregistrée à chaque changement.
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_accent_custom(move |c| {
            let ui = ui_weak.unwrap();
            let hex = bank::to_hex(c);
            {
                let mut a = app.borrow_mut();
                a.settings.accent = settings::ACCENTS.len();
                a.settings.accent_custom = Some(hex.clone());
                if let Err(e) = a.library.set_setting("ui.accent", &hex) {
                    log::warn!("couleur d'accent non enregistrée : {e}");
                }
            }
            apply_settings(&ui, &app.borrow().settings);
            fill_settings(&ui, &app.borrow());
        });
    }
    {
        let util = ui.global::<ColorUtil>();
        util.on_to_hex(bank::to_hex_shared);
        util.on_parse(|s| bank::parse_hex(s.trim()).unwrap_or(Color::from_argb_u8(0, 0, 0, 0)));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_sort_changed(move |value| {
            let ui = ui_weak.unwrap();
            change_setting(&ui, &app, "sort", value);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_check_updates(move || {
            let ui = ui_weak.unwrap();
            let pre = app.borrow().settings.update_prerelease;
            updater::check(&ui, pre);
        });
    }
    ui.on_open_data_dir(|| {
        let _ = open::that(paths::data_dir());
    });
    ui.on_open_backups(|| {
        let dir = paths::backups_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = open::that(dir);
    });
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_backup_now(move || {
            let ui = ui_weak.unwrap();
            if app.borrow().demo {
                return;
            }
            let today = settings::today();
            // Une copie manuelle remplace celle du jour.
            let _ = std::fs::remove_file(paths::backups_dir().join(format!("launchme-{today}.db")));
            backup(&app.borrow().library);
            fill_settings(&ui, &app.borrow());
            ui.set_status_message(tr("bibliothèque sauvegardée").into());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_reset_settings(move |section| {
            let ui = ui_weak.unwrap();
            reset_settings(&ui, &app, section);
        });
    }
    {
        // Désinstaller (paramètres › à propos), après confirmation.
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_uninstall(move |full| {
            let ui = ui_weak.unwrap();
            if app.borrow().demo {
                ui.set_status_message(tr("mode démonstration : rien n’est désinstallé").into());
                return;
            }
            let mut secrets: Vec<String> = launchers::all()
                .iter()
                .map(|i| launchers::secret_name(i.key()))
                .collect();
            secrets.push(SGDB_SECRET.to_string());
            match uninstall::start(full, &secrets) {
                Ok(()) => {
                    log::info!("désinstallation lancée (tout supprimer : {full})");
                    let _ = slint::quit_event_loop();
                }
                Err(e) => {
                    log::warn!("désinstallation impossible : {e}");
                    ui.set_status_message(
                        format!("{} ({e})", tr("désinstallation impossible")).into(),
                    );
                }
            }
        });
    }
    ui.on_open_link(|which| {
        let base = "https://github.com/NayxYann/LaunchMe";
        let url = match which.as_str() {
            "releases" => format!("{base}/releases"),
            "issues" => format!("{base}/issues"),
            _ => base.to_string(),
        };
        let _ = open::that(url);
    });

    // ---- barre de gauche : vues et sections ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_reorder_view(move |key, to| {
            let ui = ui_weak.unwrap();
            nav::move_view(&app.borrow().library, &key, to.max(0) as usize);
            refresh(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_swap_sections(move || {
            let ui = ui_weak.unwrap();
            let lib = &app.borrow().library;
            nav::set_sources_first(lib, !nav::sources_first(lib));
            ui.set_sources_first(nav::sources_first(lib));
            fill_settings(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_hide_view(move |key| {
            let ui = ui_weak.unwrap();
            nav::set_hidden(&app.borrow().library, &key, true);
            refresh(&ui, &app.borrow());
            fill_settings(&ui, &app.borrow());
            ui.set_status_message(
                tr("vue masquée : Paramètres › Apparence pour la réafficher").into(),
            );
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_customize_view(move |key| {
            let ui = ui_weak.unwrap();
            let Some(view) = nav::view(&app.borrow().library, &key) else {
                return;
            };
            {
                let mut a = app.borrow_mut();
                a.editing_view = Some(view.key);
                a.editing_source = None;
            }
            ui.set_source_dialog_mode(3);
            ui.set_source_dialog_editing(true);
            ui.set_source_dialog_has_fixed_icon(false);
            ui.set_source_dialog_name(view.name.into());
            ui.set_source_dialog_folder("".into());
            ui.set_source_dialog_color(dialog_color(&SourceKind::Manual, view.color.as_deref()));
            if let Some(c) = view.color.as_deref().and_then(bank::parse_hex) {
                ui.set_source_dialog_custom_color(c);
            }
            ui.set_source_dialog_icon(bank::icon_index(Some(&view.icon)) as i32);
            ui.set_source_dialog_error("".into());
            ui.set_source_dialog_open(true);
        });
    }

    // ---- favoris, masqués, non installés, bandeau ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_favorite_item(move |id, favorite| {
            let ui = ui_weak.unwrap();
            if app
                .borrow()
                .library
                .set_favorite(id as i64, favorite)
                .is_ok()
            {
                refresh(&ui, &app.borrow());
                ui.set_status_message(
                    tr(if favorite {
                        "ajouté aux favoris"
                    } else {
                        "retiré des favoris"
                    })
                    .into(),
                );
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_hide_item(move |id, hide| {
            let ui = ui_weak.unwrap();
            if app.borrow().library.set_hidden(id as i64, hide).is_ok() {
                // Plus rien à montrer dans « masqués » : retour à « tous ».
                refresh(&ui, &app.borrow());
                if app.borrow().filter == -3 && ui.get_hidden_count() == 0 {
                    {
                        let f = nav::first_filter(&app.borrow().library);
                        app.borrow_mut().filter = f;
                    }
                    ui.set_active_source(app.borrow().filter as i32);
                    refresh(&ui, &app.borrow());
                }
                ui.set_status_message(
                    tr(if hide {
                        "masqué : retrouve-le dans « masqués »"
                    } else {
                        "de nouveau affiché"
                    })
                    .into(),
                );
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_toggle_uninstalled(move |on| {
            let ui = ui_weak.unwrap();
            change_setting(&ui, &app, "ui.uninstalled", on as i32);
            refresh(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_toggle_selection(move |on| {
            change_setting(&ui_weak.unwrap(), &app, "ui.selection", on as i32);
        });
    }
    // ---- clé personnelle d'une intégration (trousseau) ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_secret_save(move |key, value| {
            let ui = ui_weak.unwrap();
            let value = value.trim().to_string();
            if value.is_empty() {
                return;
            }
            match launchme_core::secrets::set(&launchers::secret_name(&key), &value) {
                Ok(()) => {
                    app.borrow_mut().secret_errors.remove(key.as_str());
                    ui.set_status_message(
                        tr("clé enregistrée dans le trousseau du système").into(),
                    );
                    scan_folders(&ui, &app);
                }
                Err(e) => {
                    app.borrow_mut().secret_errors.insert(
                        key.to_string(),
                        format!("{} : {e}", tr("trousseau indisponible")),
                    );
                }
            }
            fill_settings(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_secret_clear(move |key| {
            let ui = ui_weak.unwrap();
            launchme_core::secrets::delete(&launchers::secret_name(&key));
            fill_settings(&ui, &app.borrow());
            ui.set_status_message(tr("clé supprimée").into());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_integration_path_browse(move |key| {
            let ui = ui_weak.unwrap();
            let Some(dir) = rfd::FileDialog::new()
                .set_title(tr("Choisir l’emplacement du launcher"))
                .pick_folder()
            else {
                return;
            };
            launchers::set_user_path(&app.borrow().library, &key, Some(&dir));
            fill_settings(&ui, &app.borrow());
            fill_welcome(&ui, &app.borrow());
            scan_folders(&ui, &app);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_integration_path_clear(move |key| {
            let ui = ui_weak.unwrap();
            launchers::set_user_path(&app.borrow().library, &key, None);
            fill_settings(&ui, &app.borrow());
            fill_welcome(&ui, &app.borrow());
            scan_folders(&ui, &app);
        });
    }
    ui.on_secret_create(|key| {
        if let Some(d) = launchers::find(&key).and_then(|i| i.secret()) {
            let _ = open::that_detached(d.create_url);
        }
    });

    // ---- SteamGridDB ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_sgdb_key_save(move |value| {
            let ui = ui_weak.unwrap();
            let key = value.trim().to_string();
            if key.is_empty() {
                return;
            }
            app.borrow_mut().sgdb_status = tr("vérification de la clé…");
            fill_settings(&ui, &app.borrow());
            // Vérification en ligne, puis enregistrement dans le trousseau.
            let ui_weak = ui.as_weak();
            std::thread::spawn(move || {
                let result = launchme_core::sgdb::check_key(&key)
                    .map_err(|e| e.to_string())
                    .and_then(|_| launchme_core::secrets::set(SGDB_SECRET, &key));
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    with_ui(|_, app| {
                        let ok = result.is_ok();
                        {
                            let mut a = app.borrow_mut();
                            a.sgdb_key_set = Some(ok);
                            a.sgdb_status = match &result {
                                Ok(()) => tr("clé vérifiée et enregistrée"),
                                Err(e) => format!("{} : {e}", tr("clé non enregistrée")),
                            };
                        }
                        fill_settings(&ui, &app.borrow());
                        if ok {
                            art::auto_fetch(app);
                        }
                    });
                });
            });
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_sgdb_key_clear(move || {
            let ui = ui_weak.unwrap();
            launchme_core::secrets::delete(SGDB_SECRET);
            {
                let mut a = app.borrow_mut();
                a.sgdb_key_set = Some(false);
                a.sgdb_status.clear();
            }
            fill_settings(&ui, &app.borrow());
        });
    }
    ui.on_sgdb_key_create(|| {
        let _ = open::that_detached(launchme_core::sgdb::KEY_PAGE);
    });
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_sgdb_use(move |key, on| {
            let ui = ui_weak.unwrap();
            settings::set_flag(&app.borrow().library, &format!("sgdb.exclude.{key}"), !on);
            fill_settings(&ui, &app.borrow());
        });
    }

    // ---- accueil ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_open_welcome(move || {
            let ui = ui_weak.unwrap();
            open_welcome(&ui, &app);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_welcome_finish(move || {
            let ui = ui_weak.unwrap();
            // L'état de chaque intégration est enregistré tel qu'affiché dans
            // l'accueil : sans cela, une intégration jamais touchée passerait
            // « activée » dès l'accueil terminé (valeur par défaut des anciennes
            // installations).
            {
                let lib = &app.borrow().library;
                launchers::save_all_enabled(lib);
                let _ = lib.set_setting("welcome.done", "1");
            }
            ui.set_welcome_open(false);
            refresh(&ui, &app.borrow());
            ui.set_status_message(tr("c’est parti ! bonne partie").into());
        });
    }

    // ---- intégrations ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        let open_page = move |key: slint::SharedString| {
            let ui = ui_weak.unwrap();
            open_integration_page(&ui, &mut app.borrow_mut(), &key);
            fill_settings(&ui, &app.borrow());
        };
        let open_page2 = open_page.clone();
        ui.on_open_integration(open_page);
        ui.on_settings_open_integration(open_page2);
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_integration_toggle(move |key, on| {
            let ui = ui_weak.unwrap();
            launchers::set_enabled(&app.borrow().library, &key, on);
            if on {
                // Réactivée : on relit tout de suite ses jeux.
                scan_folders(&ui, &app);
            }
            // Vue de cette intégration ouverte : on revient à la première vue.
            // (Calculé avant : un `if let` sur `app.borrow()` garderait
            // l'emprunt pendant tout le bloc, et `borrow_mut` planterait.)
            let showing = !on && {
                let a = app.borrow();
                matches!(a.library.source_by_key(&key), Ok(Some(src)) if a.filter == src.id)
            };
            if showing {
                let f = nav::first_filter(&app.borrow().library);
                app.borrow_mut().filter = f;
                ui.set_active_source(f as i32);
            }
            refresh(&ui, &app.borrow());
            fill_settings(&ui, &app.borrow());
            if ui.get_welcome_open() {
                fill_welcome(&ui, &app.borrow());
            }
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_integration_autoclose(move |key, on| {
            let ui = ui_weak.unwrap();
            launchers::set_autoclose(&app.borrow().library, &key, on);
            fill_settings(&ui, &app.borrow());
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_integration_option(move |key, opt, on| {
            let ui = ui_weak.unwrap();
            launchers::set_option(&app.borrow().library, &key, &opt, on);
            fill_settings(&ui, &app.borrow());
            scan_folders(&ui, &app);
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_cancel_closing(move || runner::cancel_closing(&ui_weak.unwrap(), &app));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_close_launcher_now(move || runner::close_now(&ui_weak.unwrap(), &app));
    }

    // ---- images : fenêtre « apparence » et recadrage ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_open_appearance(move |id| art::open(&ui_weak.unwrap(), &app, id as i64));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_art_tab_changed(move |t| art::set_tab(&ui_weak.unwrap(), &app, t));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_choose(move |i| art::choose(&ui_weak.unwrap(), i));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_google(move || art::google(&ui_weak.unwrap()));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_file(move || art::from_file(&ui_weak.unwrap()));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_paste(move || art::paste(&ui_weak.unwrap()));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_open_url(move |u| art::from_url(&ui_weak.unwrap(), &u));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_art_reset(move || art::reset_auto(&ui_weak.unwrap(), &app));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_art_reset_all(move || art::reset_all(&ui_weak.unwrap(), &app));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_art_none(move || art::set_none(&ui_weak.unwrap(), &app));
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_art_close(move || art::close(&ui_weak.unwrap()));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_crop_apply(move || art::apply_crop(&ui_weak.unwrap(), &app));
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_clear_images(move || {
            let ui = ui_weak.unwrap();
            let n = art::clear_auto(&app);
            refresh(&ui, &app.borrow());
            fill_settings(&ui, &app.borrow());
            art::auto_fetch(&app);
            ui.set_status_message(
                format!("{n} {}", tr("images effacées, recherche en cours")).into(),
            );
        });
    }

    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_reset_all_images(move || {
            let ui = ui_weak.unwrap();
            let n = art::clear_all(&app);
            refresh(&ui, &app.borrow());
            fill_settings(&ui, &app.borrow());
            if app.borrow().settings.images_auto {
                art::auto_fetch(&app);
                ui.set_status_message(
                    format!(
                        "{n} {}",
                        tr("images oubliées, recherche automatique en cours")
                    )
                    .into(),
                );
            } else {
                ui.set_status_message(
                    tr("images automatiques désactivées (Paramètres › Images)").into(),
                );
            }
        });
    }

    // ---- actualisation (F5) : l'icône tourne au moins 0,7 s pour qu'on la voie ----
    let refresh_timer = Rc::new(slint::Timer::default());
    {
        let (ui_weak, app, timer) = (ui.as_weak(), app.clone(), refresh_timer.clone());
        ui.on_refresh(move || {
            let ui = ui_weak.unwrap();
            if ui.get_refreshing() {
                return;
            }
            ui.set_refreshing(true);
            ui.set_status_message(tr("actualisation…").into());
            scan_folders(&ui, &app);
            // F5 cherche aussi une nouvelle version de LaunchMe.
            if !app.borrow().demo {
                let pre = app.borrow().settings.update_prerelease;
                updater::check(&ui, pre);
            }
            let (ui_weak, app) = (ui.as_weak(), app.clone());
            timer.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(700),
                move || {
                    let ui = ui_weak.unwrap();
                    refresh(&ui, &app.borrow());
                    let n = app.borrow().library.count(app.borrow().space).unwrap_or(0);
                    ui.set_refreshing(false);
                    ui.set_status_message({
                        let note = app.borrow_mut().scan_note.take();
                        let mut m =
                            format!("{} · {}", tr("bibliothèque relue"), i18n::count_items(n));
                        if let Some(note) = note {
                            m = format!("{m} · {note}");
                        }
                        m.into()
                    });
                },
            );
        });
    }

    // ---- glisser-déposer d'un programme sur la fenêtre ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.window().on_winit_window_event(move |_, event| {
            if let winit::event::WindowEvent::DroppedFile(path) = event {
                let ui = ui_weak.unwrap();
                if art::is_open() {
                    art::dropped(&ui, path);
                    return EventResult::PreventDefault;
                }
                if path.is_file() {
                    if !ui.get_dialog_open() {
                        open_new(&ui, &app, Some(path));
                    } else {
                        fill_from_path(&ui, path);
                    }
                } else {
                    ui.set_status_message(tr("glisse un programme, pas un dossier").into());
                }
                return EventResult::PreventDefault;
            }
            EventResult::Propagate
        });
    }

    // ---- fermeture : quitter, ou se cacher dans la zone de notification ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.window().on_close_requested(move || {
            let ui = ui_weak.unwrap();
            save_window_size(&ui, &app.borrow());
            if app.borrow().settings.close_action == 1 && tray_available() {
                return slint::CloseRequestResponse::HideWindow;
            }
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::HideWindow
        });
    }
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.on_restart({
            let (ui_weak, app) = (ui_weak.clone(), app.clone());
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    save_window_size(&ui, &app.borrow());
                }
                RESTART.store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = slint::quit_event_loop();
            }
        });
        ui.on_quit(move || {
            if let Some(ui) = ui_weak.upgrade() {
                save_window_size(&ui, &app.borrow());
            }
            let _ = slint::quit_event_loop();
        });
    }

    updater::install(&ui);
    {
        let pre = app.borrow().settings.update_prerelease;
        if app.borrow().settings.update_check {
            updater::check_at_startup(&ui, pre);
        }
    }

    // Démarrage avec le système : fenêtre normale, réduite ou cachée.
    let start_mode = if autostarted {
        app.borrow().settings.start_mode
    } else {
        0
    };
    let compact = settings::flag(&app.borrow().library, "ui.sidebar_compact", false);
    ui.set_sidebar_compact(compact);
    // L'état mémorisé s'affiche tel quel ; l'animation ne sert qu'aux clics.
    {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(400), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_sidebar_animated(true);
            }
        });
    }
    // Mode démo : faux jeu en cours (LAUNCHME_DEMO_RUNNING=1), pour vérifier
    // le cadre « en cours » sans lancer de jeu.
    if demo && std::env::var_os("LAUNCHME_DEMO_RUNNING").is_some() {
        ui.set_running_name("Overwatch".into());
        ui.set_running_initials("OW".into());
        ui.set_running_source("Steam".into());
        ui.set_running_tint(slint::Color::from_rgb_u8(0x5b, 0x4a, 0x8a));
        ui.set_running_elapsed("00:00:48".into());
        ui.set_running(true);
    }
    {
        let app = app.clone();
        ui.on_sidebar_compact_changed(move |v| {
            settings::set_flag(&app.borrow().library, "ui.sidebar_compact", v)
        });
    }
    ui.show().expect("affichage de la fenêtre");
    center_window(&ui);
    if start_mode == 1 {
        ui.window().set_minimized(true);
    }
    // L'icône de notification se crée une fois la boucle d'événements lancée
    // (exigence de Windows) ; la fenêtre ne se cache qu'ensuite, si l'icône existe.
    {
        let ui_weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(0), move || {
            start_tray();
            if let Some(ui) = ui_weak.upgrade()
                && start_mode == 2
            {
                if tray_available() {
                    hide_window(&ui);
                } else {
                    ui.window().set_minimized(true);
                }
            }
        });
    }

    // Premier démarrage : accueil plein écran.
    if !demo
        && app
            .borrow()
            .library
            .setting("welcome.done")
            .ok()
            .flatten()
            .is_none()
    {
        open_welcome(&ui, &app);
    }

    slint::run_event_loop_until_quit().expect("boucle d'événements");
    if !demo {
        system::release_instance();
    }
    // Redémarrage complet demandé (Maj+F5) : une nouvelle instance, fenêtre
    // affichée. Dans une AppImage, on relance l'AppImage elle-même.
    if RESTART.load(std::sync::atomic::Ordering::Relaxed) {
        let exe = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok());
        if let Some(exe) = exe {
            let mut cmd = std::process::Command::new(exe);
            if demo {
                cmd.arg("--demo");
            }
            if let Err(e) = cmd.spawn() {
                log::warn!("redémarrage impossible : {e}");
            }
        }
    }
}

/// Redémarrage complet demandé (Maj+F5, Maj+clic sur ↻).
static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Fenêtre déjà centrée une fois (sinon, au premier affichage depuis la zone
/// de notification, elle s'ouvrirait en haut à gauche).
static CENTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Exécute `f` avec la fenêtre et l'état, depuis le fil de l'interface.
fn with_ui(f: impl FnOnce(&AppWindow, &Rc<RefCell<App>>)) {
    let shared = APP.with(|a| a.borrow().clone());
    if let Some((app, ui_weak)) = shared
        && let Some(ui) = ui_weak.upgrade()
    {
        f(&ui, &app);
    }
}

fn save_window_size(ui: &AppWindow, app: &App) {
    if !ui.window().is_visible() || ui.window().is_minimized() {
        return;
    }
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    let _ = app
        .library
        .set_setting("window.width", &size.width.round().to_string());
    let _ = app
        .library
        .set_setting("window.height", &size.height.round().to_string());
}

/// Place la fenêtre au milieu de l'écran où elle s'ouvre. Faite dès que la
/// fenêtre existe, puis une seconde fois au premier tour de la boucle
/// d'événements (certains bureaux ne donnent la taille réelle qu'à ce moment).
fn center_window(ui: &AppWindow) {
    fn center(w: &winit::window::Window) {
        let Some(monitor) = w
            .current_monitor()
            .or_else(|| w.primary_monitor())
            .or_else(|| w.available_monitors().next())
        else {
            log::warn!("centrage de la fenêtre : aucun écran connu");
            return;
        };
        let (m_pos, m_size, size) = (monitor.position(), monitor.size(), w.outer_size());
        let x = m_pos.x + (m_size.width.saturating_sub(size.width) / 2) as i32;
        let y = m_pos.y + (m_size.height.saturating_sub(size.height) / 2) as i32;
        log::debug!(
            "fenêtre centrée en {x},{y} ({}x{} sur {}x{})",
            size.width,
            size.height,
            m_size.width,
            m_size.height
        );
        w.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        CENTERED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // La fenêtre système n'existe qu'une fois la boucle lancée : on réessaie
    // toutes les 20 ms (au plus 1 s), puis une fois de plus quand sa taille est réelle.
    let ui_weak = ui.as_weak();
    let tries = Rc::new(std::cell::Cell::new(0u32));
    let timer = Rc::new(slint::Timer::default());
    let timer_ref = Rc::downgrade(&timer);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(20),
        move || {
            tries.set(tries.get() + 1);
            let done = ui_weak
                .upgrade()
                .and_then(|ui| ui.window().with_winit_window(center))
                .is_some();
            if ((done && tries.get() >= 3) || tries.get() >= 50)
                && let Some(t) = timer_ref.upgrade()
            {
                t.stop();
            }
        },
    );
    // Le minuteur vit jusqu'à la fin du centrage.
    std::mem::forget(timer);
}

thread_local! {
    /// Position de la fenêtre au moment où elle a été cachée.
    static LAST_POS: std::cell::Cell<Option<slint::PhysicalPosition>> = const { std::cell::Cell::new(None) };
}

/// Cache la fenêtre en retenant sa position : au retour (fin de partie, zone
/// de notification), elle reprend sa place et son écran, au lieu de s'ouvrir
/// là où se trouve le curseur.
pub fn hide_window(ui: &AppWindow) {
    if ui.window().is_visible() {
        LAST_POS.with(|p| p.set(Some(ui.window().position())));
    }
    let _ = ui.hide();
}

/// Montre la fenêtre et la passe au premier plan.
pub fn show_window(ui: &AppWindow) {
    let _ = ui.show();
    if let Some(pos) = LAST_POS.with(|p| p.take()) {
        ui.window().set_position(pos);
    } else if !CENTERED.load(std::sync::atomic::Ordering::Relaxed) {
        center_window(ui);
    }
    ui.window().set_minimized(false);
    let _ = ui.window().with_winit_window(|w| w.focus_window());
}

/// Montre la fenêtre et la passe vraiment devant les autres (fin de partie).
/// Windows refuse le premier plan à une application en arrière-plan : on la
/// met un instant « toujours au-dessus », puis on la remet normale, ce que
/// Windows accepte. Elle se retrouve devant le launcher sans y rester bloquée.
pub fn bring_to_front(ui: &AppWindow) {
    show_window(ui);
    let _ = ui.window().with_winit_window(|w| {
        w.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
        w.focus_window();
    });
    let ui_weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(300), move || {
        if let Some(ui) = ui_weak.upgrade() {
            let _ = ui.window().with_winit_window(|w| {
                w.set_window_level(winit::window::WindowLevel::Normal);
                w.focus_window();
            });
        }
    });
}

/// Cache la fenêtre dans la zone de notification (réduit si elle n'existe pas).
pub fn hide_to_tray(ui: &AppWindow) {
    if tray_available() {
        hide_window(ui);
    } else {
        ui.window().set_minimized(true);
    }
}

fn tray_available() -> bool {
    TRAY.with(|t| t.borrow().is_some())
}

fn tray_menu(app: &App) -> tray::MenuSpec {
    let mut recent: Vec<Item> = app
        .library
        .items(Space::Games)
        .unwrap_or_default()
        .into_iter()
        .chain(app.library.items(Space::Apps).unwrap_or_default())
        .filter(|i| i.last_played.is_some() && !i.missing)
        .collect();
    recent.sort_by_key(|i| std::cmp::Reverse(i.last_played));
    recent.truncate(6);
    tray::MenuSpec {
        show: tr("afficher LaunchMe"),
        recent_title: tr("récents"),
        recent: recent.into_iter().map(|i| (i.id, i.name)).collect(),
        quit: tr("quitter LaunchMe"),
    }
}

fn start_tray() {
    with_ui(|_, app| {
        let spec = tray_menu(&app.borrow());
        let handle = tray::start(spec, |event| {
            let _ = slint::invoke_from_event_loop(move || on_tray_event(event));
        });
        TRAY.with(|t| *t.borrow_mut() = handle);
    });
}

/// Met à jour les jeux récents du menu de l'icône.
pub fn update_tray_menu(app: &App) {
    let spec = tray_menu(app);
    TRAY.with(|t| {
        if let Some(h) = t.borrow().as_ref() {
            h.set_menu(spec);
        }
    });
}

fn on_tray_event(event: tray::TrayEvent) {
    with_ui(|ui, app| match event {
        tray::TrayEvent::Toggle => {
            if ui.window().is_visible() && !ui.window().is_minimized() {
                save_window_size(ui, &app.borrow());
                hide_window(ui);
            } else {
                show_window(ui);
            }
        }
        tray::TrayEvent::Show => show_window(ui),
        tray::TrayEvent::Launch(id) => {
            if let Err(message) = runner::launch(ui, app, id) {
                show_window(ui);
                ui.set_status_message(message.into());
            }
        }
        tray::TrayEvent::Quit => {
            save_window_size(ui, &app.borrow());
            let _ = slint::quit_event_loop();
        }
    });
}

/// Copie quotidienne de la base.
fn backup(library: &Library) {
    match library.daily_backup(&paths::backups_dir(), &settings::today(), 5) {
        Ok(Some(p)) => log::info!("sauvegarde : {}", p.display()),
        Ok(None) => {}
        Err(e) => log::warn!("sauvegarde impossible : {e}"),
    }
}

/// Applique les réglages d'apparence et d'affichage à la fenêtre.
fn apply_settings(ui: &AppWindow, s: &settings::Settings) {
    let theme = ui.global::<Theme>();
    if let Some(c) = bank::parse_hex(settings::accent_hex(s)) {
        theme.set_accent_base(c);
    }
    ui.set_theme_mode(s.theme as i32);
    theme.set_dark(ui.get_effective_dark());
    theme.set_reduce_motion(s.reduce_motion);
    ui.set_show_selection(s.show_selection);
    ui.set_show_activity(s.show_activity);
    ui.set_single_click(s.single_click);
    ui.set_sort(s.sort as i32);
}

/// Résumé des copies de sauvegarde : nombre et date de la plus récente.
fn backups_info() -> String {
    let mut names: Vec<String> = std::fs::read_dir(paths::backups_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.starts_with("launchme-") && n.ends_with(".db"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    match names.last() {
        None => tr("aucune copie pour l’instant"),
        Some(last) => format!(
            "{} · {} {}",
            names.len(),
            tr("dernière :"),
            last.trim_start_matches("launchme-").trim_end_matches(".db")
        ),
    }
}

/// Remplit la fenêtre des paramètres.
fn fill_settings(ui: &AppWindow, app: &App) {
    let s = &app.settings;
    ui.set_settings(SettingsView {
        autostart: system::autostart_enabled(),
        start_mode: s.start_mode as i32,
        start_refresh: s.start_refresh,
        close_action: s.close_action as i32,
        tray_available: tray_available(),
        language: s.language as i32,
        update_check: s.update_check,
        update_prerelease: s.update_prerelease.unwrap_or_else(|| VERSION.contains('-')),
        update_status: app.update_status.clone().into(),
        launch_window: s.launch_window as i32,
        end_front: s.end_front,
        session_min: s.session_min as i32,
        single_click: s.single_click,
        accent: s.accent as i32,
        theme: s.theme as i32,
        show_selection: s.show_selection,
        show_activity: s.show_activity,
        reduce_motion: s.reduce_motion,
        backups: s.backups,
        backups_info: backups_info().into(),
        data_dir: paths::data_dir().display().to_string().into(),
        can_uninstall: !app.demo && uninstall::target().is_some(),
        version: VERSION.into(),
        close_delay: s.close_delay as i32,
        close_keep_if_open: s.close_keep_if_open,
        close_keep_short: s.close_keep_short,
        close_short: s.close_short as i32,
        images_auto: s.images_auto,
        images_by_name: s.images_by_name,
        images_info: images_info(&app.library).into(),
        sgdb_enabled: s.sgdb_enabled,
        sgdb_covers: s.sgdb_covers,
        sgdb_backgrounds: s.sgdb_backgrounds,
        sgdb_logos: s.sgdb_logos,
        sgdb_icons: s.sgdb_icons,
        sgdb_priority: s.sgdb_priority,
        sgdb_style: s.sgdb_style as i32,
        sgdb_nsfw: s.sgdb_nsfw,
        sgdb_humor: s.sgdb_humor,
        sgdb_key_set: app.sgdb_key_set.unwrap_or(false),
        sgdb_status: if app.sgdb_status.is_empty() && app.sgdb_key_set == Some(true) {
            tr("clé enregistrée").into()
        } else {
            app.sgdb_status.clone().into()
        },
        nav: ModelRc::new(VecModel::from(
            nav::views(&app.library)
                .into_iter()
                .map(|v| NavToggle {
                    key: v.key.into(),
                    name: v.name.into(),
                    shown: !v.hidden,
                })
                .collect::<Vec<_>>(),
        )),
        sources_first: nav::sources_first(&app.library),
    });
    let sgdb_list: Vec<OptionView> = launchers::all()
        .iter()
        .filter(|i| launchers::enabled(&app.library, i.key()))
        .map(|i| OptionView {
            key: i.key().into(),
            title: format!("{} {}", tr("SteamGridDB pour"), i.name()).into(),
            hint: Default::default(),
            value: !settings::flag(&app.library, &format!("sgdb.exclude.{}", i.key()), false),
        })
        .collect();
    ui.set_settings_sgdb_integrations(ModelRc::new(VecModel::from(sgdb_list)));
    let cards = integration_cards(app);
    let current = ui.get_settings_integration().key.to_string();
    if let Some(c) = cards.iter().find(|c| c.key == current.as_str()) {
        ui.set_settings_integration(c.clone());
        let opts = launchers::find(&current)
            .map(|integ| {
                let values = launchers::options(&app.library, integ.as_ref());
                integ
                    .settings()
                    .into_iter()
                    .map(|d| OptionView {
                        key: d.key.into(),
                        title: tr(d.title).into(),
                        hint: tr(d.hint).into(),
                        value: values.get(d.key).copied().unwrap_or(d.default),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        ui.set_settings_integration_options(ModelRc::new(VecModel::from(opts)));
    }
    ui.set_settings_integrations(ModelRc::new(VecModel::from(cards)));
}

/// Cartes de Paramètres › Intégrations : réalisées d'abord, puis « bientôt ».
fn integration_cards(app: &App) -> Vec<IntegrationCard> {
    let lib = &app.library;
    let mut cards: Vec<IntegrationCard> = launchers::all()
        .iter()
        .map(|integ| {
            let key = integ.key();
            let state = app.integration_states.get(key).cloned().unwrap_or_default();
            let detected = state.detected.is_some();
            let enabled = launchers::enabled(lib, key);
            let count = lib
                .source_by_key(key)
                .ok()
                .flatten()
                .map(|src| {
                    [Space::Games, Space::Apps]
                        .iter()
                        .flat_map(|sp| lib.items(*sp).unwrap_or_default())
                        .filter(|i| i.source_id == src.id && !i.missing)
                        .count()
                })
                .unwrap_or(0);
            let status = if !enabled && detected {
                format!(
                    "{} · {} {}",
                    tr("trouvé"),
                    state.found,
                    tr(if state.found == 1 { "jeu" } else { "jeux" })
                )
            } else if !enabled {
                tr("désactivée")
            } else if let Some(e) = &state.error {
                format!("{} ({e})", tr("lecture impossible"))
            } else if detected {
                format!(
                    "{} · {count} {}",
                    tr("détecté"),
                    tr(if count == 1 { "jeu" } else { "jeux" })
                )
            } else {
                tr("non détecté")
            };
            let secret = integ.secret();
            // Lecture du trousseau seulement pour la page ouverte (peut être lente).
            let secret_set = secret.is_some()
                && app.integration_page.as_deref() == Some(key)
                && launchme_core::secrets::get(&launchers::secret_name(key)).is_some();
            let secret_status = if let Some(e) = app.secret_errors.get(key) {
                e.clone()
            } else if let Some(e) = &state.owned_error {
                format!("{} : {e}", tr("clé enregistrée, mais lecture impossible"))
            } else if secret_set {
                format!(
                    "{} · {} {}",
                    tr("clé enregistrée"),
                    state.owned,
                    tr("jeux possédés lus")
                )
            } else {
                String::new()
            };
            let path_decl = integ.path_setting();
            IntegrationCard {
                has_path: path_decl.is_some(),
                path_title: path_decl
                    .as_ref()
                    .map(|d| tr(d.title))
                    .unwrap_or_default()
                    .into(),
                path_hint: path_decl
                    .as_ref()
                    .map(|d| tr(d.hint))
                    .unwrap_or_default()
                    .into(),
                user_path: launchers::user_path(key)
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
                    .into(),
                has_secret: secret.is_some(),
                secret_title: secret
                    .as_ref()
                    .map(|d| tr(d.title))
                    .unwrap_or_default()
                    .into(),
                secret_hint: secret
                    .as_ref()
                    .map(|d| tr(d.hint))
                    .unwrap_or_default()
                    .into(),
                secret_set,
                secret_status: secret_status.into(),
                key: key.into(),
                name: integ.name().into(),
                icon: source_icon(key).unwrap_or_default(),
                has_icon: source_icon(key).is_some(),
                available: true,
                detected,
                enabled,
                autoclose: launchers::autoclose(lib, key),
                status: status.into(),
                path: state
                    .detected
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
                    .into(),
            }
        })
        .collect();
    for (key, name) in launchme_core::integrations::PLANNED {
        cards.push(IntegrationCard {
            key: (*key).into(),
            name: (*name).into(),
            icon: source_icon(key).unwrap_or_default(),
            has_icon: source_icon(key).is_some(),
            available: false,
            status: tr("bientôt").into(),
            ..Default::default()
        });
    }
    cards
}

/// Ouvre l'accueil et relit les launchers.
/// Clé SteamGridDB : lue une fois, hors du fil de l'interface (le trousseau
/// peut être lent ou demander un déverrouillage).
fn read_sgdb_key(app: &App) {
    if app.sgdb_key_set.is_some() {
        return;
    }
    std::thread::spawn(|| {
        let set = launchme_core::secrets::get(SGDB_SECRET).is_some();
        let _ = slint::invoke_from_event_loop(move || {
            with_ui(|ui, app| {
                app.borrow_mut().sgdb_key_set = Some(set);
                fill_settings(ui, &app.borrow());
            });
        });
    });
}

fn open_welcome(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    ui.set_welcome_step(0);
    fill_settings(ui, &app.borrow());
    read_sgdb_key(&app.borrow());
    fill_welcome(ui, &app.borrow());
    ui.set_welcome_open(true);
    ui.set_welcome_scanning(true);
    // Détection de tous les launchers, sans rien ajouter à la bibliothèque :
    // l'utilisateur choisit ensuite ceux à suivre.
    let jobs = launchers::jobs_all(&app.borrow().library);
    std::thread::spawn(move || {
        let results = launchers::run(jobs, |done, total, name| {
            let _ =
                slint::invoke_from_event_loop(move || set_scan_progress(Some((done, total, name))));
        });
        let states: Vec<(String, launchers::State)> = results
            .into_iter()
            .map(|r| {
                let found = match &r.games {
                    Some(Ok(g)) => g.len(),
                    _ => 0,
                };
                (
                    r.key.to_string(),
                    launchers::State {
                        detected: r.detected,
                        error: match r.games {
                            Some(Err(e)) => Some(e),
                            _ => None,
                        },
                        owned: r.owned.len(),
                        owned_error: r.owned_error,
                        found,
                    },
                )
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            set_scan_progress(None);
            with_ui(|ui, app| {
                app.borrow_mut().integration_states.extend(states);
                fill_welcome(ui, &app.borrow());
            });
        });
    });
}

/// Cartes de l'accueil : launchers réalisés, ceux trouvés sur ce PC d'abord.
fn fill_welcome(ui: &AppWindow, app: &App) {
    let mut cards: Vec<IntegrationCard> = integration_cards(app)
        .into_iter()
        .filter(|c| c.available)
        .map(|mut c| {
            if !c.detected && !c.has_path {
                c.status = tr("non trouvé sur ce PC").into();
            } else if !c.detected && c.has_path {
                c.status = tr("indique son emplacement").into();
            }
            c
        })
        .collect();
    cards.sort_by_key(|c| !c.detected);
    ui.set_welcome_cards(ModelRc::new(VecModel::from(cards)));
}

/// « 12 images · 3 choisies à la main »
fn images_info(lib: &Library) -> String {
    let all = lib.images().unwrap_or_default();
    let manual = all.iter().filter(|i| i.manual).count();
    format!(
        "{} {} · {} {}",
        all.len() - manual,
        tr("automatiques"),
        manual,
        tr("choisies à la main")
    )
}

/// Ouvre les paramètres sur la page d'une intégration.
fn open_integration_page(ui: &AppWindow, app: &mut App, key: &str) {
    app.integration_page = Some(key.to_string());
    ui.set_settings_integration(IntegrationCard {
        key: key.into(),
        ..Default::default()
    });
    fill_settings(ui, app);
    ui.set_settings_section(8);
    ui.set_settings_open(true);
}

/// Résultat d'une recherche de mise à jour, affiché dans les paramètres.
pub fn set_update_status(text: String) {
    with_ui(|ui, app| {
        app.borrow_mut().update_status = text;
        if ui.get_settings_open() {
            fill_settings(ui, &app.borrow());
        }
    });
}

/// Un réglage a changé dans l'interface : enregistrement et effet immédiat.
fn change_setting(ui: &AppWindow, app: &Rc<RefCell<App>>, key: &str, value: i32) {
    // Barre de gauche : réglages rangés par `nav`.
    if let Some(rest) = key.strip_prefix("nav.") {
        {
            let lib = &app.borrow().library;
            match rest {
                "sources_first" => nav::set_sources_first(lib, value != 0),
                "reset" => nav::reset(lib),
                _ => {
                    if let Some(view) = rest.strip_suffix(".shown") {
                        nav::set_hidden(lib, view, value == 0);
                    }
                }
            }
        }
        refresh(ui, &app.borrow());
        fill_settings(ui, &app.borrow());
        return;
    }
    if key == "autostart" {
        if let Err(e) = system::set_autostart(value != 0) {
            log::warn!("démarrage avec le système : {e}");
            ui.set_status_message(format!("{} ({e})", tr("réglage impossible")).into());
        }
    } else {
        let mut a = app.borrow_mut();
        let App {
            library, settings, ..
        } = &mut *a;
        if !settings.set(library, key, value) {
            log::warn!("réglage inconnu : {key}");
            return;
        }
    }
    let settings = app.borrow().settings.clone();
    match key {
        "language" => {
            i18n::apply_language(settings.language_code());
            ui.set_status_message(tr("prêt").into());
            update_tray_menu(&app.borrow());
            refresh(ui, &app.borrow());
        }
        "sort" => {
            ui.set_selected(0);
            refresh(ui, &app.borrow());
        }
        _ => {}
    }
    apply_settings(ui, &settings);
    fill_settings(ui, &app.borrow());
}

/// Remet les réglages d'un onglet des paramètres (ou tous, `section < 0`) à
/// leur valeur par défaut : on oublie les valeurs enregistrées, puis on relit.
/// La bibliothèque, les intégrations, les clés et le démarrage avec le
/// système ne sont pas touchés.
fn reset_settings(ui: &AppWindow, app: &Rc<RefCell<App>>, section: i32) {
    let all = section < 0;
    {
        let lib = &app.borrow().library;
        let sections: Vec<i32> = if all {
            settings::RESET_SECTIONS.to_vec()
        } else {
            vec![section]
        };
        let mut keys: Vec<&str> = sections
            .iter()
            .flat_map(|s| settings::section_keys(*s).iter().copied())
            .collect();
        if all {
            keys.extend(settings::OTHER_KEYS);
        }
        for k in keys {
            if let Err(e) = lib.delete_setting(k) {
                log::warn!("réglage {k} non réinitialisé : {e}");
            }
        }
        // Apparence : la barre de gauche (vues, ordre des sections) aussi.
        if all || section == 2 {
            nav::reset(lib);
        }
    }
    let fresh = settings::Settings::load(&app.borrow().library);
    app.borrow_mut().settings = fresh.clone();
    i18n::apply_language(fresh.language_code());
    update_tray_menu(&app.borrow());
    if all {
        ui.set_sidebar_compact(false);
    }
    apply_settings(ui, &fresh);
    refresh(ui, &app.borrow());
    fill_settings(ui, &app.borrow());
    ui.set_status_message(tr("paramètres réinitialisés").into());
}

/// Relit les dossiers surveillés et les launchers en arrière-plan, puis met
/// la bibliothèque à jour (et cherche les images manquantes).
fn scan_folders(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let jobs: Vec<(i64, Space, PathBuf)> = [Space::Games, Space::Apps]
        .iter()
        .flat_map(|sp| app.borrow().library.sources(*sp).unwrap_or_default())
        .filter_map(|s| s.folder.clone().map(|f| (s.id, s.space, f)))
        .collect();
    let integ_jobs = if app.borrow().demo {
        Vec::new()
    } else {
        launchers::jobs(&app.borrow().library)
    };
    let _ = ui;
    std::thread::spawn(move || {
        let integ_results = launchers::run(integ_jobs, |done, total, name| {
            let _ =
                slint::invoke_from_event_loop(move || set_scan_progress(Some((done, total, name))));
        });
        let results: Vec<_> = jobs
            .into_iter()
            .map(|(id, space, folder)| {
                let found = launchme_core::watched::scan(&folder);
                (id, space, folder, found)
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            set_scan_progress(None);
            with_ui(|ui, app| {
                let (mut added, mut missing, mut unreachable, mut uninstalled) = (0, 0, 0, 0);
                let mut failed = Vec::new();
                for (id, space, folder, found) in results {
                    match found {
                        Ok(found) => {
                            if let Ok(r) = app.borrow().library.sync_folder(id, space, &found) {
                                added += r.added;
                                missing += r.missing;
                            }
                        }
                        Err(e) => {
                            // Disque débranché, dossier renommé… : rien n'est marqué introuvable.
                            log::warn!("dossier surveillé illisible {} : {e}", folder.display());
                            unreachable += 1;
                        }
                    }
                }
                for r in integ_results {
                    let mut state = launchers::State {
                        detected: r.detected.clone(),
                        error: None,
                        owned: r.owned.len(),
                        owned_error: r.owned_error.clone(),
                        found: match &r.games {
                            Some(Ok(g)) => g.len(),
                            _ => 0,
                        },
                    };
                    match r.games {
                        Some(Ok(games)) => {
                            let a = app.borrow();
                            if let Ok(src) = a.library.ensure_integration_source(r.key, r.name)
                                && let Ok(rep) = a.library.sync_integration(src, &games)
                            {
                                added += rep.added;
                                uninstalled += rep.missing;
                                if let Ok(n) = a.library.add_owned(src, &r.owned)
                                    && n > 0
                                {
                                    log::info!(
                                        "{} : {n} jeu(x) possédé(s) non installé(s)",
                                        r.name
                                    );
                                }
                            }
                        }
                        Some(Err(e)) => {
                            log::warn!("{} : {e}", r.name);
                            state.error = Some(e);
                            failed.push(r.name);
                        }
                        None if r.detected.is_some() => failed.push(r.name),
                        None => {}
                    }
                    app.borrow_mut()
                        .integration_states
                        .insert(r.key.to_string(), state);
                }
                refresh(ui, &app.borrow());
                if ui.get_settings_open() {
                    fill_settings(ui, &app.borrow());
                }
                if ui.get_welcome_open() {
                    fill_welcome(ui, &app.borrow());
                    ui.set_welcome_scanning(false);
                }
                art::auto_fetch(app);
                let mut parts = Vec::new();
                if added > 0 {
                    parts.push(format!(
                        "{added} {}",
                        tr(if added == 1 {
                            "nouvel élément détecté"
                        } else {
                            "nouveaux éléments détectés"
                        })
                    ));
                }
                if missing > 0 {
                    parts.push(format!(
                        "{missing} {}",
                        tr(if missing == 1 {
                            "élément introuvable"
                        } else {
                            "éléments introuvables"
                        })
                    ));
                }
                if uninstalled > 0 {
                    parts.push(format!(
                        "{uninstalled} {}",
                        tr(if uninstalled == 1 {
                            "jeu désinstallé"
                        } else {
                            "jeux désinstallés"
                        })
                    ));
                }
                if unreachable > 0 {
                    parts.push(format!("{unreachable} {}", tr("dossier inaccessible")));
                }
                for name in failed {
                    parts.push(format!("{name} : {}", tr("lecture impossible")));
                }
                if !parts.is_empty() {
                    let note = parts.join(" · ");
                    // Pendant F5, le message final de l'actualisation reprend ce résumé.
                    if !ui.get_refreshing() {
                        ui.set_status_message(note.clone().into());
                    }
                    app.borrow_mut().scan_note = Some(note);
                }
            });
        });
    });
}

/// Ouvre la fenêtre d'ajout, éventuellement pré-remplie avec un fichier glissé.
/// Sources où l'on peut ranger un élément : « ajoutés à la main » et les
/// sources personnalisées sans dossier surveillé. `current` : source actuelle.
fn set_targets(ui: &AppWindow, app: &Rc<RefCell<App>>, space: Space, current: Option<i64>) {
    let sources = app.borrow().library.sources(space).unwrap_or_default();
    let targets: Vec<SourceChoice> = sources
        .iter()
        .filter(|s| !s.is_fixed())
        .map(|s| SourceChoice {
            id: s.id as i32,
            name: source_name(s).into(),
        })
        .collect();
    let manual = app.borrow().library.manual_source_id(space).unwrap_or(0);
    let wanted = current.unwrap_or_else(|| {
        // Ajout depuis une source personnalisée affichée : on y range directement.
        let f = app.borrow().filter;
        if targets.iter().any(|t| t.id as i64 == f) {
            f
        } else {
            manual
        }
    });
    ui.set_dialog_target_id(wanted as i32);
    ui.set_dialog_targets(ModelRc::new(VecModel::from(targets)));
}

fn open_new(ui: &AppWindow, app: &Rc<RefCell<App>>, path: Option<&PathBuf>) {
    app.borrow_mut().editing = None;
    let space = app.borrow().space;
    set_targets(ui, app, space, None);
    ui.set_dialog_editing(false);
    ui.set_dialog_name_only(false);
    ui.set_dialog_games(app.borrow().space == Space::Games);
    ui.set_dialog_name("".into());
    ui.set_dialog_exe("".into());
    ui.set_dialog_args("".into());
    ui.set_dialog_workdir("".into());
    ui.set_dialog_error("".into());
    if let Some(p) = path {
        fill_from_path(ui, p);
    }
    ui.set_dialog_open(true);
}

/// Ouvre la fenêtre de modification d'un élément existant.
fn open_editor(ui: &AppWindow, app: &Rc<RefCell<App>>, id: i64) {
    let Some(item) = app.borrow().library.item(id).ok().flatten() else {
        return;
    };
    app.borrow_mut().editing = Some(id);
    ui.set_dialog_editing(true);
    ui.set_dialog_name_only(is_integration_item(&app.borrow().library, &item));
    // Jeu de launcher : arguments seulement si le launcher sait les transmettre.
    let args_ok = app
        .borrow()
        .library
        .source(item.source_id)
        .ok()
        .flatten()
        .and_then(|s| launchers::find(&s.key))
        .is_some_and(|i| i.supports_args());
    ui.set_dialog_args_allowed(args_ok);
    ui.set_dialog_games(item.space == Space::Games);
    ui.set_dialog_name(item.name.into());
    ui.set_dialog_exe(
        item.exe
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into(),
    );
    ui.set_dialog_args(item.args.into());
    ui.set_dialog_workdir(
        item.workdir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into(),
    );
    ui.set_dialog_error("".into());
    ui.set_dialog_open(true);
}

/// Programme choisi ou glissé : chemin + nom proposé (si le nom est encore vide).
fn fill_from_path(ui: &AppWindow, path: &Path) {
    ui.set_dialog_exe(path.to_string_lossy().into_owned().into());
    if ui.get_dialog_name().trim().is_empty() {
        ui.set_dialog_name(exeinfo::display_name(path).into());
    }
    ui.set_dialog_error("".into());
}

/// « jeu / logiciel » changé dans la fenêtre de modification.
fn apply_space_change(ui: &AppWindow, app: &Rc<RefCell<App>>, id: i64) {
    let space = if ui.get_dialog_games() {
        Space::Games
    } else {
        Space::Apps
    };
    let Some(item) = app.borrow().library.item(id).ok().flatten() else {
        return;
    };
    if item.space != space && app.borrow().library.set_item_space(id, space).is_ok() {
        ui.set_status_message(
            format!(
                "{} {}",
                item.name,
                tr(if space == Space::Games {
                    "rangé dans les jeux"
                } else {
                    "rangé dans les logiciels"
                })
            )
            .into(),
        );
    }
}

/// Élément d'une intégration (lancé par son launcher) ?
fn is_integration_item(lib: &Library, item: &Item) -> bool {
    lib.source(item.source_id)
        .ok()
        .flatten()
        .is_some_and(|s| s.kind == SourceKind::Integration)
}

fn save_dialog(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let name = ui.get_dialog_name().trim().to_string();
    if ui.get_dialog_name_only() {
        let Some(id) = app.borrow().editing else {
            return;
        };
        if name.is_empty() {
            ui.set_dialog_error(tr("Donne un nom à cet élément.").into());
            return;
        }
        let args = ui.get_dialog_args().trim().to_string();
        let saved = app.borrow().library.rename_item(id, &name).and_then(|_| {
            if ui.get_dialog_args_allowed() {
                app.borrow().library.set_item_args(id, &args)
            } else {
                Ok(())
            }
        });
        if let Err(e) = saved {
            ui.set_dialog_error(format!("{} : {e}", tr("enregistrement impossible")).into());
            return;
        }
        apply_space_change(ui, app, id);
        ui.set_dialog_open(false);
        refresh(ui, &app.borrow());
        ui.set_status_message(format!("{name} {}", tr("modifié")).into());
        return;
    }
    let exe = PathBuf::from(ui.get_dialog_exe().trim());
    let workdir = ui.get_dialog_workdir().trim().to_string();
    if !exe.is_file() {
        ui.set_dialog_error(
            tr("Choisis un programme qui existe (bouton « parcourir » ou glisser-déposer).").into(),
        );
        return;
    }
    if name.is_empty() {
        ui.set_dialog_error(tr("Donne un nom à cet élément.").into());
        return;
    }
    if !workdir.is_empty() && !Path::new(&workdir).is_dir() {
        ui.set_dialog_error(tr("Le dossier de travail n’existe pas.").into());
        return;
    }
    let new = NewItem {
        name: name.clone(),
        exe: Some(exe),
        args: ui.get_dialog_args().trim().to_string(),
        workdir: (!workdir.is_empty()).then(|| PathBuf::from(workdir)),
    };
    let space = if ui.get_dialog_games() {
        Space::Games
    } else {
        Space::Apps
    };
    let editing = app.borrow().editing;
    let result = match editing {
        Some(id) => app.borrow().library.update_item(id, &new),
        None => app
            .borrow()
            .library
            .add_manual_item(space, &new)
            .map(|_| ()),
    };
    if let Err(e) = result {
        ui.set_dialog_error(format!("{} : {e}", tr("enregistrement impossible")).into());
        return;
    }
    if let Some(id) = editing {
        apply_space_change(ui, app, id);
    }
    ui.set_dialog_open(false);
    // Un nouvel élément d'un autre espace : on bascule pour le montrer.
    if editing.is_none() && space != app.borrow().space {
        app.borrow_mut().space = space;
        ui.set_games_space(space == Space::Games);
    }
    refresh(ui, &app.borrow());
    let message = if editing.is_some() {
        tr("modifié")
    } else {
        tr("ajouté")
    };
    ui.set_status_message(format!("{name} {message}").into());
}

/// Recharge les listes affichées depuis la bibliothèque.
pub fn refresh(ui: &AppWindow, app: &App) {
    art::reload(&app.library);
    art::begin_frame();
    // Toutes les sources actives : un jeu Steam rangé dans les logiciels garde sa source.
    let all_sources: Vec<Source> = [Space::Games, Space::Apps]
        .iter()
        .flat_map(|sp| app.library.sources(*sp).unwrap_or_default())
        .filter(|s| s.enabled)
        // Intégration absente de ce système (Battle.net sous Linux…) : cachée,
        // même si une ancienne version l'avait créée.
        .filter(|s| s.kind != SourceKind::Integration || launchers::available(&s.key))
        .collect();
    let all_items: Vec<Item> = app
        .library
        .items(app.space)
        .unwrap_or_default()
        .into_iter()
        .filter(|i| all_sources.iter().any(|s| s.id == i.source_id))
        .collect();
    let integration_ids: Vec<i64> = all_sources
        .iter()
        .filter(|s| s.kind == SourceKind::Integration)
        .map(|s| s.id)
        .collect();
    let not_installed = |i: &Item| i.missing && integration_ids.contains(&i.source_id);
    let show_uninstalled = app.settings.show_uninstalled;
    let hidden_count = all_items.iter().filter(|i| i.hidden).count();
    // Éléments visibles : ni masqués, ni « non installés » si l'interrupteur les cache.
    let items: Vec<Item> = all_items
        .iter()
        .filter(|i| !i.hidden && (show_uninstalled || !not_installed(i)))
        .cloned()
        .collect();
    // Barre de gauche : sources de l'espace + celles qui y ont des éléments.
    let sources: Vec<Source> = all_sources
        .iter()
        .filter(|s| s.space == app.space || items.iter().any(|i| i.source_id == s.id))
        .cloned()
        .collect();
    let needle = app.search.to_lowercase();
    let running_id = app.running.as_ref().map(|r| r.item_id);

    let pool: &[Item] = if app.filter == -3 { &all_items } else { &items };
    let mut shown: Vec<&Item> = pool
        .iter()
        .filter(|i| needle.is_empty() || i.name.to_lowercase().contains(&needle))
        .filter(|i| match app.filter {
            -1 => true,
            -2 => i.last_played.is_some(),
            -3 => i.hidden,
            -4 => i.favorite,
            id => i.source_id == id,
        })
        .collect();
    if app.filter == -2 {
        // Récents : les 20 derniers joués, du plus récent au plus ancien.
        shown.sort_by_key(|i| std::cmp::Reverse(i.last_played));
        shown.truncate(20);
    } else {
        sort_items(&mut shown, app.settings.sort);
    }

    let (w0, w1) = app.image_window;
    let views: Vec<ItemView> = shown
        .iter()
        .enumerate()
        .map(|(n, i)| {
            let mut v = item_view(i, &all_sources);
            if !(w0..w1).contains(&n) {
                set_images(&mut v, false);
            }
            v.running = running_id == Some(i.id);
            v.installable = not_installed(i);
            v
        })
        .collect();
    let nav_views = nav::views(&app.library);
    let space_count = app.library.count(app.space).unwrap_or(0);
    let favorites = items.iter().filter(|i| i.favorite).count();
    let view_entries: Vec<ViewEntry> = nav_views
        .iter()
        .filter(|v| !v.hidden)
        .map(|v| ViewEntry {
            key: v.key.into(),
            id: v.filter as i32,
            name: v.name.clone().into(),
            count: match v.filter {
                -1 => space_count.to_string().into(),
                -4 => favorites.to_string().into(),
                _ => Default::default(),
            },
            icon: bank::icon(&v.icon).unwrap_or_default(),
            tint: v
                .color
                .as_deref()
                .and_then(parse_hex)
                .unwrap_or(Color::from_rgb_u8(0xd4, 0xd4, 0xda)),
            keep_color: v.color.is_some(),
        })
        .collect();
    ui.set_views(ModelRc::new(VecModel::from(view_entries)));
    ui.set_sources_first(nav::sources_first(&app.library));
    ui.set_hidden_count(hidden_count as i32);
    ui.set_favorites_count(items.iter().filter(|i| i.favorite).count() as i32);
    ui.set_filter_name(
        match app.filter {
            -3 => tr("masqués"),
            id if id < 0 => nav_views
                .iter()
                .find(|v| v.filter == id)
                .map(|v| v.name.clone())
                .unwrap_or_else(|| tr("tous")),
            id => all_sources
                .iter()
                .find(|s| s.id == id)
                .map(source_name)
                .unwrap_or_else(|| tr("tous")),
        }
        .into(),
    );
    ui.set_show_uninstalled(show_uninstalled);
    ui.set_has_uninstalled(all_items.iter().any(|i| !i.hidden && not_installed(i)));
    let source_views: Vec<SourceView> = sources
        .iter()
        .map(|s| SourceView {
            id: s.id as i32,
            name: source_name(s).into(),
            count: items.iter().filter(|i| i.source_id == s.id).count() as i32,
            tint: source_tint(s),
            icon: source_image(s).unwrap_or_default(),
            has_icon: source_image(s).is_some(),
            custom: s.kind == SourceKind::Custom,
            manual: s.kind == SourceKind::Manual,
            // Couleur choisie : gardée ; sinon gris comme les logos des launchers.
            keep_color: s.color.is_some(),
            integration: if s.kind == SourceKind::Integration {
                s.key.clone().into()
            } else {
                Default::default()
            },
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
    show_background(ui, shown.get(selected).map(|i| i.id));
    pin_running(ui, app);
    art::end_frame();
}

/// Pendant une partie, le bandeau montre toujours le jeu lancé (avec son fond,
/// son logo et son activité), quels que soient la vue, le survol ou le clic.
pub fn pin_running(ui: &AppWindow, app: &App) {
    let Some(id) = app.running.as_ref().map(|r| r.item_id) else {
        return;
    };
    let Ok(Some(item)) = app.library.item(id) else {
        return;
    };
    let sources = app.library.all_sources().unwrap_or_default();
    let mut view = item_view(&item, &sources);
    view.running = true;
    ui.set_running_view(view);
    let (values, total) = activity_for(&app.library, id);
    ui.set_activity(ModelRc::new(VecModel::from(values)));
    ui.set_activity_total(total.into());
    show_background(ui, Some(id));
}

/// Affiche un élément dans la zone « sélection » (jeu lancé…).
pub fn select_item(ui: &AppWindow, app: &App, id: i64) {
    use slint::Model;
    let items = ui.get_items();
    if let Some(n) =
        (0..items.row_count()).find(|n| items.row_data(*n).is_some_and(|v| v.id as i64 == id))
    {
        ui.set_selected(n as i32);
        let (values, total) = activity_for(&app.library, id);
        ui.set_activity(ModelRc::new(VecModel::from(values)));
        ui.set_activity_total(total.into());
        show_background(ui, Some(id));
    }
}

/// Fond et logo de la zone « sélection » : seulement ceux du jeu affiché.
fn show_background(ui: &AppWindow, item_id: Option<i64>) {
    match item_id.and_then(art::logo) {
        Some(logo) => {
            ui.set_current_logo(logo);
            ui.set_has_current_logo(true);
        }
        None => {
            ui.set_current_logo(Default::default());
            ui.set_has_current_logo(false);
        }
    }
    match item_id.and_then(art::background) {
        Some(img) => {
            ui.set_current_background(img);
            ui.set_has_current_background(true);
        }
        None => {
            ui.set_current_background(Default::default());
            ui.set_has_current_background(false);
        }
    }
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

pub fn item_view(item: &Item, sources: &[Source]) -> ItemView {
    let source = sources.iter().find(|s| s.id == item.source_id);
    let imgs = art::of(item.id);
    // Vignettes seulement : la taille réelle des images n'est jamais chargée ici.
    let cover = imgs
        .cover
        .as_deref()
        .and_then(|p| art::thumb(p, launchme_core::images::Kind::Cover));
    let icon = imgs
        .icon
        .as_deref()
        .and_then(|p| art::thumb(p, launchme_core::images::Kind::Icon));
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
        source_icon: source.and_then(source_image).unwrap_or_default(),
        has_source_icon: source.is_some_and(|s| source_image(s).is_some()),
        locked: source.is_some_and(Source::is_fixed),
        missing: item.missing,
        hidden: item.hidden,
        favorite: item.favorite,
        running: false,
        installable: false,
        cover: cover.clone().unwrap_or_default(),
        has_cover: cover.is_some(),
        icon: icon.clone().unwrap_or_default(),
        has_icon: icon.is_some(),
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
pub fn tint_for(name: &str) -> Color {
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

/// Pastille sélectionnée dans la fenêtre d'une source ou d'une vue : position
/// dans la palette, -2 pour une couleur libre, -1 pour la couleur d'origine
/// (une source perso a toujours une couleur).
fn dialog_color(kind: &SourceKind, color: Option<&str>) -> i32 {
    match (kind, color) {
        (SourceKind::Custom, None) => bank::color_index(None) as i32,
        (_, Some(c)) => bank::color_position(c).map_or(-2, |i| i as i32),
        (_, None) => -1,
    }
}

/// Nom affiché d'une source (« sans source » par défaut pour les ajouts à la main).
fn source_name(s: &Source) -> String {
    // Nom par défaut (dans n'importe quelle langue) : traduit à l'affichage.
    let default = ["", "ajoutés à la main", "sans source", "no source"];
    if s.kind == SourceKind::Manual && default.contains(&s.name.trim()) {
        tr("sans source")
    } else {
        s.name.clone()
    }
}

fn source_tint(source: &Source) -> Color {
    source
        .color
        .as_deref()
        .and_then(parse_hex)
        .unwrap_or(Color::from_rgb_u8(0xd4, 0xd4, 0xda))
}

use bank::parse_hex;

/// Icône d'une source : logo du launcher, ou icône choisie dans la banque.
fn source_image(s: &Source) -> Option<slint::Image> {
    match s.kind {
        SourceKind::Custom => bank::icon(s.icon.as_deref().unwrap_or("folder")),
        SourceKind::Manual => bank::icon(s.icon.as_deref().unwrap_or("package")),
        _ => source_icon(&s.key),
    }
}

/// Trie les éléments : 0 nom, 1 temps de jeu, 2 dernière partie, 3 ajout récent.
/// À égalité (jamais joué…), l'ordre alphabétique départage.
fn sort_items(items: &mut [&Item], sort: usize) {
    items.sort_by_cached_key(|i| i.name.to_lowercase());
    match sort {
        1 => items.sort_by_key(|i| std::cmp::Reverse(i.playtime_secs)),
        2 => items.sort_by_key(|i| std::cmp::Reverse(i.last_played)),
        3 => items.sort_by_key(|i| std::cmp::Reverse(i.id)),
        _ => {}
    }
}

/// Charge ou libère les images d'un élément affiché.
fn set_images(v: &mut ItemView, on: bool) {
    use launchme_core::images::Kind;
    if on {
        let imgs = art::of(v.id as i64);
        let cover = imgs
            .cover
            .as_deref()
            .and_then(|p| art::thumb(p, Kind::Cover));
        let icon = imgs.icon.as_deref().and_then(|p| art::thumb(p, Kind::Icon));
        v.has_cover = cover.is_some();
        v.cover = cover.unwrap_or_default();
        v.has_icon = icon.is_some();
        v.icon = icon.unwrap_or_default();
    } else {
        v.cover = Default::default();
        v.has_cover = false;
        v.icon = Default::default();
        v.has_icon = false;
    }
}

/// Défilement : images chargées pour la nouvelle fenêtre, libérées ailleurs.
fn apply_image_window(ui: &AppWindow, (w0, w1): (usize, usize)) {
    use slint::Model;
    let model = ui.get_items();
    let Some(vec) = model.as_any().downcast_ref::<VecModel<ItemView>>() else {
        return;
    };
    art::begin_frame();
    for n in 0..vec.row_count() {
        let Some(mut v) = vec.row_data(n) else {
            continue;
        };
        let before = (v.has_cover, v.has_icon);
        set_images(&mut v, (w0..w1).contains(&n));
        if (v.has_cover, v.has_icon) != before {
            vec.set_row_data(n, v);
        }
    }
    art::end_frame();
}
