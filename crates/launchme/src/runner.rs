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
use launchme_core::integrations::LaunchTarget;
use launchme_core::launch::{LaunchPlan, Tracker, snapshot};
use launchme_core::model::{SourceKind, format_playtime, initials};
use slint::ComponentHandle;

use crate::{App, AppWindow, launchers, refresh, tr};

/// Attente maximale du jeu après le lancement (launcher à démarrer, mise à jour…).
const WAIT_MAX_SECS: u32 = 180;

/// Partie en cours.
pub struct Running {
    pub item_id: i64,
    pub name: String,
    pub started: i64,
    started_instant: Instant,
    stop: Arc<AtomicBool>,
    /// Le jeu a été vu au moins une fois.
    seen: Arc<AtomicBool>,
    /// Intégration qui a lancé le jeu, identifiant chez elle, launcher déjà ouvert ?
    launcher: Option<(String, String, bool)>,
    /// Compagnons démarrés par LaunchMe, à fermer à la fin (noms de processus).
    companions_to_close: Vec<String>,
    _clock: slint::Timer,
}

/// Fermeture d'un launcher programmée (compte à rebours annulable).
pub struct Closing {
    key: &'static str,
    _timer: slint::Timer,
}

/// Lance un élément. Renvoie un message d'erreur lisible en cas d'échec.
pub fn launch(ui: &AppWindow, app: &Rc<RefCell<App>>, item_id: i64) -> Result<(), String> {
    if let Some(r) = &app.borrow().running {
        return Err(format!("{} {}", tr("partie déjà en cours :"), r.name));
    }
    // Un nouveau lancement annule une fermeture de launcher en attente.
    cancel_closing(ui, app);
    let item = app
        .borrow()
        .library
        .item(item_id)
        .ok()
        .flatten()
        .ok_or_else(|| tr("élément introuvable"))?;
    let source = app.borrow().library.source(item.source_id).ok().flatten();
    let integ = source
        .as_ref()
        .filter(|s| s.kind == SourceKind::Integration)
        .and_then(|s| launchers::find(&s.key));

    let started = now();
    let tracker;
    let mut launcher = None;
    let stop = Arc::new(AtomicBool::new(false));
    let mut companions_to_close = Vec::new();
    match &integ {
        Some(integ) => {
            let ext = item.external_id.clone().unwrap_or_default();
            if item.missing {
                // Non installé : on ouvre la page du jeu dans son launcher.
                return match integ.install(&ext) {
                    Some(t) => {
                        t.run()
                            .map_err(|e| format!("{} : {e}", tr("ouverture impossible")))?;
                        ui.set_status_message(
                            format!(
                                "{} · {} {}",
                                item.name,
                                tr("page d’installation ouverte dans"),
                                integ.name()
                            )
                            .into(),
                        );
                        Ok(())
                    }
                    None => Err(tr("jeu introuvable : il a peut-être été désinstallé.")),
                };
            }
            let procs = sysinfo::System::new()
                .map(|mut sys| snapshot(&mut sys))
                .unwrap_or_default();
            let was_open = integ.launcher_running(&procs);
            // Le lancement peut attendre le launcher (Battle.net) : hors de l'interface.
            {
                let (key, ext, stop, ui_weak, name) = (
                    integ.key().to_string(),
                    ext.clone(),
                    stop.clone(),
                    ui.as_weak(),
                    item.name.clone(),
                );
                let args = item.args.clone();
                std::thread::spawn(move || {
                    let Some(integ) = launchers::find(&key) else {
                        return;
                    };
                    if let Err(e) = integ.start(&ext, &args) {
                        log::warn!("lancement de « {name} » impossible : {e}");
                        stop.store(true, Ordering::Relaxed);
                        let msg = format!("{} : {e}", tr("lancement impossible"));
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            ui.set_status_message(msg.into());
                        });
                    }
                });
            }
            // Compagnons (Porofessor…), sauf s'ils tournent déjà.
            let opts = launchers::options(&app.borrow().library, integ.as_ref());
            for c in integ.companions(&ext, &opts) {
                let already = c.process.as_ref().is_some_and(|p| {
                    launchme_core::integrations::any_running(&procs, &[p.as_str()])
                });
                if already {
                    log::info!("{} tourne déjà", c.name);
                    continue;
                }
                match c.target.run() {
                    Ok(()) => {
                        log::info!("{} démarré avec « {} »", c.name, item.name);
                        if c.close_at_end
                            && let Some(p) = c.process
                        {
                            companions_to_close.push(p);
                        }
                    }
                    Err(e) => log::warn!("{} : démarrage impossible : {e}", c.name),
                }
            }
            log::info!("lancement de « {} » par {}", item.name, integ.name());
            tracker = item
                .workdir
                .as_deref()
                .map(|d| Tracker::for_install_dir(d, started as u64));
            launcher = Some((integ.key().to_string(), ext, was_open));
        }
        None => {
            let plan = LaunchPlan::for_item(&item).map_err(|_| tr("programme introuvable"))?;
            let pid = plan
                .spawn()
                .map_err(|e| format!("{} : {e}", tr("lancement impossible")))?;
            log::info!(
                "lancement de « {} » (pid {pid}) : {}",
                item.name,
                plan.program.display()
            );
            tracker = Some(Tracker::new(pid, &plan.program, started as u64));
        }
    }

    // Fil de suivi.
    let seen = Arc::new(AtomicBool::new(false));
    {
        let (stop, seen, ui_weak) = (stop.clone(), seen.clone(), ui.as_weak());
        let integ_key = launcher.as_ref().map(|(k, e, _)| (k.clone(), e.clone()));
        let mut tracker = tracker;
        std::thread::spawn(move || {
            let Ok(mut sys) = sysinfo::System::new() else {
                log::warn!("liste des processus indisponible : suivi impossible");
                let _ = ui_weak.upgrade_in_event_loop(|ui| ui.invoke_tracking_ended());
                return;
            };
            let integ = integ_key.as_ref().and_then(|(k, _)| launchers::find(k));
            let mut waited = 0u32;
            let mut misses = 0;
            loop {
                // Toutes les 2 s : relire la liste des processus a un coût.
                std::thread::sleep(Duration::from_secs(2));
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let procs = snapshot(&mut sys);
                let by_procs = tracker.as_mut().is_some_and(|t| t.update(&procs));
                // Le launcher dit lui-même quel jeu tourne (Steam : RunningAppID).
                let by_launcher = match (&integ, &integ_key) {
                    (Some(i), Some((_, ext))) => i.running_game().as_deref() == Some(ext),
                    _ => false,
                };
                if by_procs || by_launcher {
                    misses = 0;
                    if !seen.swap(true, Ordering::Relaxed) {
                        let _ = ui_weak.upgrade_in_event_loop(|ui| ui.invoke_tracking_started());
                    }
                } else if seen.load(Ordering::Relaxed) {
                    // Deux lectures vides d'affilée : le jeu est vraiment fermé.
                    misses += 1;
                    if misses >= 2 {
                        break;
                    }
                } else {
                    waited += 2;
                    if waited >= WAIT_MAX_SECS {
                        log::info!("jeu jamais vu en {WAIT_MAX_SECS} s : suivi arrêté");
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

    let view = crate::item_view(
        &item,
        &app.borrow().library.all_sources().unwrap_or_default(),
    );
    ui.set_running_name(item.name.clone().into());
    ui.set_running_initials(initials(&item.name).into());
    ui.set_running_tint(crate::tint_for(&item.name));
    ui.set_running_source(view.source);
    // Jaquette dans un cadre vertical, sinon icône dans un cadre carré.
    // Barre réduite : icône carrée du jeu (sinon sa jaquette, recadrée).
    ui.set_running_logo(view.icon.clone());
    ui.set_running_has_logo(view.has_icon);
    ui.set_running_square(!view.has_cover);
    if view.has_cover {
        ui.set_running_icon(view.cover);
        ui.set_running_has_icon(true);
    } else {
        ui.set_running_icon(view.icon);
        ui.set_running_has_icon(view.has_icon);
    }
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
        seen,
        launcher,
        companions_to_close,
        _clock: clock,
    });
    refresh(ui, &app.borrow());
    // Le bandeau montre le jeu lancé, et y reste pendant la partie.
    crate::select_item(ui, &app.borrow(), item_id);
    crate::pin_running(ui, &app.borrow());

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
    let seen = r.seen.load(Ordering::Relaxed);
    let counted = seen
        && app
            .borrow()
            .library
            .record_session(r.item_id, r.started, r.started + duration.max(0), min_secs)
            .unwrap_or(false);
    log::info!(
        "fin de « {} » après {duration} s (vu : {seen}, comptée : {counted})",
        r.name
    );

    ui.set_running(false);
    ui.set_status_message(
        if !seen {
            format!(
                "{} · {}",
                r.name,
                tr("jeu non détecté, session non comptée")
            )
        } else if counted {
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
    // Retour au premier plan (réglable). Le launcher (Steam…) réaffiche souvent
    // sa propre fenêtre une ou deux secondes après la fin du jeu : on revient
    // devant juste après lui, sauf si une autre partie a démarré entre-temps.
    if app.borrow().settings.end_front {
        let ui_weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(2000), move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let busy = crate::APP.with(|a| {
                a.borrow()
                    .as_ref()
                    .is_some_and(|(app, _)| app.borrow().running.is_some())
            });
            if !busy {
                crate::bring_to_front(&ui);
            }
        });
    }
    refresh(ui, &app.borrow());
    crate::update_tray_menu(&app.borrow());

    // Compagnons démarrés par LaunchMe : fermés à la fin si demandé.
    if !r.companions_to_close.is_empty() {
        log::info!("fermeture des compagnons : {:?}", r.companions_to_close);
        // Fermeture en arrière-plan : elle peut attendre quelques secondes.
        let names = r.companions_to_close.clone();
        std::thread::spawn(move || {
            let _ = LaunchTarget::CloseProcesses(names).run();
        });
    }

    // Fermeture automatique du launcher.
    if seen && let Some((key, ext, was_open)) = r.launcher {
        let Some(integ) = launchers::find(&key) else {
            return;
        };
        let procs = sysinfo::System::new()
            .map(|mut sys| snapshot(&mut sys))
            .unwrap_or_default();
        let running = integ.launcher_running(&procs);
        let decision = {
            let a = app.borrow();
            let other = launchers::other_game_running(&a.library, &key, r.item_id, &procs);
            launchers::should_close(
                &a.library,
                &a.settings,
                integ.as_ref(),
                &ext,
                was_open,
                duration,
                running,
                other,
            )
        };
        if let Some(d) = decision {
            start_closing(ui, app, d);
        }
    }
}

/// Compte à rebours avant la fermeture du launcher, annulable.
fn start_closing(ui: &AppWindow, app: &Rc<RefCell<App>>, d: launchers::CloseDecision) {
    let left = Rc::new(std::cell::Cell::new(d.delay));
    ui.set_closing_name(d.name.into());
    ui.set_closing_left(d.delay as i32);
    ui.set_closing(true);
    let timer = slint::Timer::default();
    {
        let (ui_weak, app_weak, key) = (ui.as_weak(), Rc::downgrade(app), d.key);
        let tick = move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let n = left.get();
            if n > 0 {
                left.set(n - 1);
                ui.set_closing_left((n - 1) as i32);
                if n > 1 {
                    return;
                }
            }
            ui.set_closing(false);
            if let Some(app) = app_weak.upgrade() {
                app.borrow_mut().closing = None;
            }
            close_launcher(key);
        };
        if d.delay == 0 {
            tick();
            return;
        }
        timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), tick);
    }
    app.borrow_mut().closing = Some(Closing {
        key: d.key,
        _timer: timer,
    });
}

fn close_launcher(key: &str) {
    let Some(integ) = launchers::find(key) else {
        return;
    };
    // Dernière vérification : un autre jeu du launcher a pu démarrer entre-temps.
    if let Some(other) = integ.running_game() {
        log::info!(
            "{} : un jeu tourne ({other}), fermeture annulée",
            integ.name()
        );
        return;
    }
    log::info!("fermeture de {}", integ.name());
    if let Some(t) = integ.close() {
        let name = integ.name();
        std::thread::spawn(move || {
            if let Err(e) = t.run() {
                log::warn!("fermeture de {name} impossible : {e}");
            }
        });
    }
}

/// « fermer maintenant » sur le compte à rebours.
pub fn close_now(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let closing = app.borrow_mut().closing.take();
    if let Some(c) = closing {
        ui.set_closing(false);
        close_launcher(c.key);
        ui.set_status_message(tr("launcher fermé").into());
    }
}

/// « annuler » sur le compte à rebours.
pub fn cancel_closing(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    if app.borrow_mut().closing.take().is_some() {
        ui.set_closing(false);
        ui.set_status_message(tr("fermeture du launcher annulée").into());
    }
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
