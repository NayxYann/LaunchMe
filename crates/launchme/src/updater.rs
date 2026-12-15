//! Liaison entre le système de mise à jour du cœur et le bandeau de l'interface.
//!
//! La vérification et le téléchargement se font dans un thread ; les retours
//! vers l'interface passent par `slint::invoke_from_event_loop`.

use std::sync::{Arc, Mutex};

use launchme_core::update::{self, Platform, UpdateInfo};
use launchme_core::{VERSION, paths};
use slint::{ComponentHandle, Weak};

use crate::{AppWindow, UpdateView, tr};

/// Branche les actions du bandeau et lance la vérification en arrière-plan.
pub fn install(ui: &AppWindow) {
    // Désactivable pour les tests et les captures d'écran.
    if std::env::var_os("LAUNCHME_NO_UPDATE_CHECK").is_some() {
        return;
    }
    let found: Arc<Mutex<Option<UpdateInfo>>> = Arc::default();
    let platform = Platform::detect();

    {
        let ui_weak = ui.as_weak();
        ui.on_dismiss_update(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_update(UpdateView::default());
            }
        });
    }
    {
        let found = found.clone();
        ui.on_show_update_notes(move || {
            if let Some(info) = found.lock().unwrap().as_ref() {
                let _ = open::that(&info.page_url);
            }
        });
    }
    {
        let (ui_weak, found, platform) = (ui.as_weak(), found.clone(), platform.clone());
        ui.on_install_update(move || {
            let Some(info) = found.lock().unwrap().clone() else {
                return;
            };
            if info.asset.is_none() {
                // Pas d'installation automatique possible ici : on ouvre la page.
                let _ = open::that(&info.page_url);
                return;
            }
            start_install(ui_weak.clone(), info, platform.clone());
        });
    }

    // En développement, `LAUNCHME_PRETEND_VERSION=0.0.1` simule une ancienne version
    // pour voir le bandeau. Ignoré dans les versions publiées.
    let current = if cfg!(debug_assertions) {
        std::env::var("LAUNCHME_PRETEND_VERSION").unwrap_or_else(|_| VERSION.to_string())
    } else {
        VERSION.to_string()
    };
    let ui_weak = ui.as_weak();
    std::thread::spawn(move || match update::check(&current, &platform) {
        Ok(Some(info)) => {
            log::info!("mise à jour disponible : {}", info.version);
            let version = info.version.to_string();
            *found.lock().unwrap() = Some(info);
            set_view(
                &ui_weak,
                UpdateView {
                    available: true,
                    version: version.into(),
                    progress: -1.0,
                    ..Default::default()
                },
            );
        }
        Ok(None) => log::info!("LaunchMe est à jour ({current})"),
        Err(e) => log::warn!("vérification des mises à jour impossible : {e}"),
    });
}

fn start_install(ui_weak: Weak<AppWindow>, info: UpdateInfo, platform: Platform) {
    let version = info.version.to_string();
    set_view(
        &ui_weak,
        UpdateView {
            available: true,
            version: version.clone().into(),
            progress: 0.0,
            status: slint::format!("{} {version}…", tr("téléchargement de LaunchMe")),
            busy: true,
            ..Default::default()
        },
    );
    std::thread::spawn(move || {
        let progress_ui = ui_weak.clone();
        let v = version.clone();
        let mut last = 0.0f32;
        let result = update::download(&info, &paths::downloads_dir(), move |got, total| {
            let p = if total > 0 {
                got as f32 / total as f32
            } else {
                0.0
            };
            if p - last >= 0.01 || p >= 1.0 {
                last = p;
                set_view(
                    &progress_ui,
                    UpdateView {
                        available: true,
                        version: v.clone().into(),
                        progress: p,
                        status: slint::format!(
                            "{} {v}… {}%",
                            tr("téléchargement de LaunchMe"),
                            (p * 100.0) as u32
                        ),
                        busy: true,
                        ..Default::default()
                    },
                );
            }
        })
        .and_then(|file| update::apply(&file, &platform));

        match result {
            Ok(()) => {
                log::info!("mise à jour {version} lancée, fermeture");
                let _ = slint::invoke_from_event_loop(|| {
                    let _ = slint::quit_event_loop();
                });
            }
            Err(e) => {
                log::error!("mise à jour impossible : {e}");
                set_view(
                    &ui_weak,
                    UpdateView {
                        available: true,
                        version: version.clone().into(),
                        progress: -1.0,
                        status: slint::format!("{} : {e}", tr("échec de la mise à jour")),
                        busy: false,
                        ..Default::default()
                    },
                );
            }
        }
    });
}

fn set_view(ui_weak: &Weak<AppWindow>, view: UpdateView) {
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_update(view);
        }
    });
}
