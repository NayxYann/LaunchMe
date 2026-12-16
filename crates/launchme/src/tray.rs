//! Icône dans la zone de notification.
//!
//! - Linux : protocole StatusNotifierItem (KDE, XFCE, Cinnamon… ; GNOME avec
//!   l'extension AppIndicator). Sans hôte compatible, pas d'icône : LaunchMe
//!   ne se cache alors jamais dans la zone de notification.
//! - Windows : icône native.
//!
//! Clic : afficher ou cacher la fenêtre. Clic droit : jeux récents, quitter.

/// Action demandée depuis l'icône.
#[derive(Clone, Debug, PartialEq)]
pub enum TrayEvent {
    Toggle,
    Show,
    Launch(i64),
    Quit,
}

/// Contenu du menu : textes déjà traduits et jeux récents.
#[derive(Clone, Debug, Default)]
pub struct MenuSpec {
    pub show: String,
    pub recent_title: String,
    pub recent: Vec<(i64, String)>,
    pub quit: String,
}

type Sender = std::sync::Arc<dyn Fn(TrayEvent) + Send + Sync>;

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use ksni::blocking::TrayMethods;
    use ksni::menu::{MenuItem, StandardItem};

    struct LmTray {
        spec: MenuSpec,
        send: Sender,
    }

    impl ksni::Tray for LmTray {
        fn id(&self) -> String {
            "launchme".into()
        }
        fn title(&self) -> String {
            "LaunchMe".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // RGBA → ARGB (ordre réseau).
            let icon = |rgba: &[u8], size: i32| {
                let (pixels, _) = rgba.as_chunks::<4>();
                let data = pixels
                    .iter()
                    .flat_map(|&[r, g, b, a]| [a, r, g, b])
                    .collect();
                ksni::Icon {
                    width: size,
                    height: size,
                    data,
                }
            };
            vec![
                icon(include_bytes!("../../../assets/icons/tray-32.rgba"), 32),
                icon(include_bytes!("../../../assets/icons/tray-64.rgba"), 64),
            ]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            (self.send)(TrayEvent::Toggle);
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            let mut items: Vec<MenuItem<Self>> = vec![
                StandardItem {
                    label: self.spec.show.clone(),
                    activate: Box::new(|t: &mut Self| (t.send)(TrayEvent::Show)),
                    ..Default::default()
                }
                .into(),
            ];
            if !self.spec.recent.is_empty() {
                items.push(MenuItem::Separator);
                items.push(
                    StandardItem {
                        label: self.spec.recent_title.clone(),
                        enabled: false,
                        ..Default::default()
                    }
                    .into(),
                );
                for (id, name) in &self.spec.recent {
                    let id = *id;
                    items.push(
                        StandardItem {
                            // « _ » sert de raccourci clavier dans ce protocole.
                            label: name.replace('_', "__"),
                            activate: Box::new(move |t: &mut Self| (t.send)(TrayEvent::Launch(id))),
                            ..Default::default()
                        }
                        .into(),
                    );
                }
            }
            items.push(MenuItem::Separator);
            items.push(
                StandardItem {
                    label: self.spec.quit.clone(),
                    activate: Box::new(|t: &mut Self| (t.send)(TrayEvent::Quit)),
                    ..Default::default()
                }
                .into(),
            );
            items
        }
    }

    pub struct Handle(ksni::blocking::Handle<LmTray>);

    pub fn start(spec: MenuSpec, send: Sender) -> Option<Handle> {
        match (LmTray { spec, send }).spawn() {
            Ok(h) => Some(Handle(h)),
            Err(e) => {
                log::info!("zone de notification indisponible : {e}");
                None
            }
        }
    }

    impl Handle {
        pub fn set_menu(&self, spec: MenuSpec) {
            self.0.update(|t| t.spec = spec);
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Handle(TrayIcon);

    fn build_menu(spec: &MenuSpec) -> Menu {
        let menu = Menu::new();
        let _ = menu.append(&MenuItem::with_id("show", &spec.show, true, None));
        if !spec.recent.is_empty() {
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&MenuItem::new(&spec.recent_title, false, None));
            for (id, name) in &spec.recent {
                let _ = menu.append(&MenuItem::with_id(
                    format!("launch:{id}"),
                    name.replace('&', "&&"),
                    true,
                    None,
                ));
            }
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&MenuItem::with_id("quit", &spec.quit, true, None));
        menu
    }

    /// À appeler depuis le fil de l'interface, boucle d'événements démarrée.
    pub fn start(spec: MenuSpec, send: Sender) -> Option<Handle> {
        let rgba = include_bytes!("../../../assets/icons/tray-32.rgba").to_vec();
        let icon = tray_icon::Icon::from_rgba(rgba, 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("LaunchMe")
            .with_icon(icon)
            .with_menu(Box::new(build_menu(&spec)))
            .with_menu_on_left_click(false)
            .build();
        let tray = match tray {
            Ok(t) => t,
            Err(e) => {
                log::info!("zone de notification indisponible : {e}");
                return None;
            }
        };
        {
            let send = send.clone();
            TrayIconEvent::set_event_handler(Some(move |e| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    send(TrayEvent::Toggle);
                }
            }));
        }
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let id = e.id().0.as_str();
            match id {
                "show" => send(TrayEvent::Show),
                "quit" => send(TrayEvent::Quit),
                _ => {
                    if let Some(n) = id.strip_prefix("launch:").and_then(|n| n.parse().ok()) {
                        send(TrayEvent::Launch(n));
                    }
                }
            }
        })));
        Some(Handle(tray))
    }

    impl Handle {
        pub fn set_menu(&self, spec: MenuSpec) {
            self.0.set_menu(Some(Box::new(build_menu(&spec))));
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use super::*;
    pub struct Handle;
    pub fn start(_: MenuSpec, _: Sender) -> Option<Handle> {
        None
    }
    impl Handle {
        pub fn set_menu(&self, _: MenuSpec) {}
    }
}

pub use imp::Handle;

/// Crée l'icône ; `None` si le système n'a pas de zone de notification utilisable.
pub fn start(spec: MenuSpec, send: impl Fn(TrayEvent) + Send + Sync + 'static) -> Option<Handle> {
    imp::start(spec, std::sync::Arc::new(send))
}
