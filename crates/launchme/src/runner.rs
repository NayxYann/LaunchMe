//! Lancement d'un élément et suivi de la partie, côté application.
//!
//! Le suivi tourne dans un fil à part (une lecture des processus par seconde) ;
//! il prévient l'interface par `tracking-started` puis `tracking-ended`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use launchme_core::db::now;
use launchme_core::launch::{LaunchPlan, Tracker, snapshot};
use launchme_core::model::{format_playtime, initials};
use slint::ComponentHandle;

use crate::{App, AppWindow, refresh, tr};

/// Partie en cours.
pub struct Running {
    pub item_id: i64,
    pub name: String,
    pub started: i64,
    started_instant: Instant,
    stop: Arc<AtomicBool>,
    _clock: slint::Timer,
}

/// Lance un élément. Renvoie un message d'erreur lisible en cas d'échec.
pub fn launch(ui: &AppWindow, app: &Rc<RefCell<App>>, item_id: i64) -> Result<(), String> {
    if let Some(r) = &app.borrow().running {
        return Err(format!("{} {}", tr("partie déjà en cours :"), r.name));
    }
    let item = app
        .borrow()
        .library
        .item(item_id)
        .ok()
        .flatten()
        .ok_or_else(|| tr("élément introuvable"))?;
    let plan = LaunchPlan::for_item(&item).map_err(|_| tr("programme introuvable"))?;
    let pid = plan
        .spawn()
        .map_err(|e| format!("{} : {e}", tr("lancement impossible")))?;
    let started = now();
    log::info!(
        "lancement de « {} » (pid {pid}) : {}",
        item.name,
        plan.program.display()
    );

    // Fil de suivi.
    let stop = Arc::new(AtomicBool::new(false));
    {
        let (stop, ui_weak, program) = (stop.clone(), ui.as_weak(), plan.program.clone());
        std::thread::spawn(move || {
            let Ok(mut sys) = sysinfo::System::new() else {
                log::warn!("liste des processus indisponible : suivi impossible");
                let _ = ui_weak.upgrade_in_event_loop(|ui| ui.invoke_tracking_ended());
                return;
            };
            let mut tracker = Tracker::new(pid, &program, started as u64);
            let mut announced = false;
            let mut misses = 0;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                if tracker.update(&snapshot(&mut sys)) {
                    misses = 0;
                    if !announced {
                        announced = true;
                        let _ = ui_weak.upgrade_in_event_loop(|ui| ui.invoke_tracking_started());
                    }
                } else {
                    // Deux lectures vides d'affilée : le jeu est vraiment fermé.
                    misses += 1;
                    if misses >= 2 {
                        break;
                    }
                }
            }
            let _ = ui_weak.upgrade_in_event_loop(|ui| ui.invoke_tracking_ended());
        });
    }

    // Chrono du panneau « en cours ».
    let clock = slint::Timer::default();
    {
        let ui_weak = ui.as_weak();
        let t0 = Instant::now();
        clock.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_running_elapsed(clock_text(t0.elapsed().as_secs()).into());
                }
            },
        );
    }

    let source = crate::item_view(
        &item,
        &app.borrow().library.sources(item.space).unwrap_or_default(),
    )
    .source;
    ui.set_running_name(item.name.clone().into());
    ui.set_running_initials(initials(&item.name).into());
    ui.set_running_tint(crate::tint_for(&item.name));
    ui.set_running_source(source);
    ui.set_running_elapsed(clock_text(0).into());
    ui.set_running_waiting(true);
    ui.set_running(true);
    ui.set_status_message(format!("{} {}", tr("lancement de"), item.name).into());

    app.borrow_mut().running = Some(Running {
        item_id,
        name: item.name.clone(),
        started,
        started_instant: Instant::now(),
        stop,
        _clock: clock,
    });

    // Fenêtre de LaunchMe pendant la partie (paramètres › jeux et lancement).
    let mode = app.borrow().settings.launch_window;
    match mode {
        1 => ui.window().set_minimized(true),
        2 => crate::hide_to_tray(ui),
        _ => {}
    }
    Ok(())
}

/// Le fil de suivi a vu les processus du jeu : on quitte l'état « lancement… ».
pub fn on_started(ui: &AppWindow) {
    ui.set_running_waiting(false);
}

/// Fin de partie (jeu fermé ou suivi arrêté) : enregistre la session.
pub fn on_ended(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let Some(r) = app.borrow_mut().running.take() else {
        return;
    };
    let min_secs = app.borrow().settings.session_min_secs();
    let duration = r.started_instant.elapsed().as_secs() as i64;
    let counted = app
        .borrow()
        .library
        .record_session(r.item_id, r.started, r.started + duration.max(0), min_secs)
        .unwrap_or(false);
    log::info!(
        "fin de « {} » après {duration} s (comptée : {counted})",
        r.name
    );

    ui.set_running(false);
    ui.set_status_message(
        if counted {
            format!(
                "{} · {} · {}",
                r.name,
                tr("partie terminée"),
                format_playtime(duration)
            )
        } else {
            format!("{} · {}", r.name, tr("session trop courte, non comptée"))
        }
        .into(),
    );
    // Retour au premier plan (réglable).
    if app.borrow().settings.end_front {
        crate::show_window(ui);
    }
    refresh(ui, &app.borrow());
    crate::update_tray_menu(&app.borrow());
}

/// « arrêter le suivi » : la session est comptée jusqu'à maintenant.
pub fn stop(app: &Rc<RefCell<App>>) {
    if let Some(r) = &app.borrow().running {
        r.stop.store(true, Ordering::Relaxed);
    }
}

fn clock_text(secs: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn chrono() {
        assert_eq!(super::clock_text(0), "00:00:00");
        assert_eq!(super::clock_text(3725), "01:02:05");
    }
}
