// LaunchMe — lanceur de jeux et de logiciels.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bank;
mod demo;
mod i18n;
mod runner;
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
use slint::{Color, ModelRc, VecModel};

pub use i18n::tr;

slint::include_modules!();

/// État partagé côté Rust.
pub struct App {
    library: Library,
    space: Space,
    search: String,
    /// -1 : tous ; -2 : récents ; sinon id de la source.
    filter: i64,
    /// Élément en cours de modification dans la fenêtre d'ajout (None : ajout).
    editing: Option<i64>,
    /// Source personnalisée ouverte dans sa fenêtre (None : création).
    editing_source: Option<i64>,
    /// Résumé de la dernière analyse des dossiers, affiché avec « bibliothèque relue ».
    scan_note: Option<String>,
    running: Option<runner::Running>,
}

/// État de l'application et fenêtre, accessibles depuis le fil de l'interface.
type Shared = (Rc<RefCell<App>>, slint::Weak<AppWindow>);

thread_local! {
    /// Accès à l'état depuis les retours des fils d'arrière-plan
    /// (`invoke_from_event_loop` exige des fermetures `Send`).
    static APP: RefCell<Option<Shared>> = const { RefCell::new(None) };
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

    let app = Rc::new(RefCell::new(App {
        library,
        space: Space::Games,
        search: String::new(),
        filter: -1,
        editing: None,
        editing_source: None,
        scan_note: None,
        running: None,
    }));
    APP.with(|a| *a.borrow_mut() = Some((app.clone(), ui.as_weak())));
    refresh(&ui, &app.borrow());
    // Dossiers surveillés relus au démarrage (en arrière-plan).
    scan_folders(&ui, &app);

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
            let space = app.borrow().space;
            let Some(src) = app
                .borrow()
                .library
                .sources(space)
                .ok()
                .and_then(|v| v.into_iter().find(|s| s.id == id as i64))
            else {
                return;
            };
            app.borrow_mut().editing_source = Some(src.id);
            ui.set_source_dialog_editing(true);
            ui.set_source_dialog_games(src.space == Space::Games);
            ui.set_source_dialog_name(src.name.clone().into());
            ui.set_source_dialog_folder(
                src.folder
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_source_dialog_color(bank::color_index(src.color.as_deref()) as i32);
            ui.set_source_dialog_icon(bank::icon_index(src.icon.as_deref()) as i32);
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
                color: bank::PALETTE
                    .get(ui.get_source_dialog_color() as usize)
                    .map(|c| (*c).to_string()),
                icon: bank::ICONS
                    .get(ui.get_source_dialog_icon() as usize)
                    .map(|(n, _)| (*n).to_string()),
                folder: (!folder.is_empty()).then(|| PathBuf::from(&folder)),
            };
            let space = if ui.get_source_dialog_games() {
                Space::Games
            } else {
                Space::Apps
            };
            let editing = app.borrow().editing_source;
            let result = match editing {
                Some(id) => app.borrow().library.update_custom_source(id, &draft),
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
                    ui.set_active_source(-1);
                    app.borrow_mut().filter = -1;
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
            if app
                .borrow_mut()
                .library
                .move_source(id as i64, to.max(0) as usize)
                .is_ok()
            {
                refresh(&ui, &app.borrow());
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

    // ---- fermeture : on retient la taille de la fenêtre ----
    {
        let (ui_weak, app) = (ui.as_weak(), app.clone());
        ui.window().on_close_requested(move || {
            let ui = ui_weak.unwrap();
            let size = ui.window().size().to_logical(ui.window().scale_factor());
            let lib = &app.borrow().library;
            let _ = lib.set_setting("window.width", &size.width.round().to_string());
            let _ = lib.set_setting("window.height", &size.height.round().to_string());
            slint::CloseRequestResponse::HideWindow
        });
    }

    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    updater::install(&ui);

    ui.run().expect("boucle d'événements");
}

/// Relit les dossiers surveillés en arrière-plan, puis met la bibliothèque à jour.
fn scan_folders(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let jobs: Vec<(i64, Space, PathBuf)> = [Space::Games, Space::Apps]
        .iter()
        .flat_map(|sp| app.borrow().library.sources(*sp).unwrap_or_default())
        .filter_map(|s| s.folder.clone().map(|f| (s.id, s.space, f)))
        .collect();
    if jobs.is_empty() {
        return;
    }
    let _ = ui;
    std::thread::spawn(move || {
        let results: Vec<_> = jobs
            .into_iter()
            .map(|(id, space, folder)| {
                let found = launchme_core::watched::scan(&folder);
                (id, space, folder, found)
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            APP.with(|a| {
                let Some((app, ui_weak)) = a.borrow().clone() else {
                    return;
                };
                let Some(ui) = ui_weak.upgrade() else { return };
                let (mut added, mut missing, mut unreachable) = (0, 0, 0);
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
                refresh(&ui, &app.borrow());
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
                if unreachable > 0 {
                    parts.push(format!("{unreachable} {}", tr("dossier inaccessible")));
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
            name: if s.kind == SourceKind::Manual {
                tr("ajoutés à la main")
            } else {
                s.name.clone()
            }
            .into(),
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

fn save_dialog(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let name = ui.get_dialog_name().trim().to_string();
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

/// Choisit la langue de l'interface d'après celle du système (français par défaut).
fn select_language() {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if !locale.starts_with("fr")
        && let Err(e) = slint::select_bundled_translation("en")
    {
        log::warn!("traduction anglaise indisponible : {e}");
    }
}

/// Recharge les listes affichées depuis la bibliothèque.
pub fn refresh(ui: &AppWindow, app: &App) {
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
            icon: source_image(s).unwrap_or_default(),
            has_icon: source_image(s).is_some(),
            custom: s.kind == SourceKind::Custom,
            keep_color: s.kind == SourceKind::Custom,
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

pub fn item_view(item: &Item, sources: &[Source]) -> ItemView {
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
        source_icon: source.and_then(source_image).unwrap_or_default(),
        has_source_icon: source.is_some_and(|s| source_image(s).is_some()),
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

use bank::parse_hex;

/// Icône d'une source : logo du launcher, ou icône choisie dans la banque.
fn source_image(s: &Source) -> Option<slint::Image> {
    match s.kind {
        SourceKind::Custom => bank::icon(s.icon.as_deref().unwrap_or("folder")),
        _ => source_icon(&s.key),
    }
}
