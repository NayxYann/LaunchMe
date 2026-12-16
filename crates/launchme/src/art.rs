//! Images des éléments côté application : affichage (cache), attribution
//! automatique en arrière-plan, fenêtre « apparence » et recadrage.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use image::DynamicImage;
use launchme_core::db::Library;
use launchme_core::images::{self, Crop, Kind, Mode};
use launchme_core::integrations::{ImageRef, ImageSources};
use launchme_core::model::{Item, SourceKind, Space};
use launchme_core::paths;
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, VecModel};

use crate::{App, AppWindow, CandidateView, launchers, refresh, tr, with_ui};

/// Images enregistrées d'un élément.
#[derive(Clone, Debug, Default)]
pub struct ItemImages {
    pub cover: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    pub background: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

thread_local! {
    /// Vignettes chargées pour l'interface (chemin de la vignette → image).
    /// Vidé de ce qui ne sert plus à chaque actualisation : la mémoire reste
    /// proportionnelle à ce qui est affiché.
    static LOADED: RefCell<HashMap<PathBuf, slint::Image>> = RefCell::new(HashMap::new());
    /// Vignettes utilisées depuis le début de l'actualisation en cours.
    static USED: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
    /// Images dont la vignette reste à fabriquer.
    static PENDING: RefCell<Vec<(PathBuf, Kind)>> = const { RefCell::new(Vec::new()) };
    /// Images de chaque élément, relues à chaque actualisation.
    static STORED: RefCell<HashMap<i64, ItemImages>> = RefCell::new(HashMap::new());
    /// Éléments déjà cherchés pendant cette session (pas de recherche en boucle).
    static TRIED: RefCell<HashSet<i64>> = RefCell::new(HashSet::new());
    /// Fenêtre « apparence » ouverte.
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

/// Début d'une actualisation : on note les vignettes réellement utilisées.
pub fn begin_frame() {
    USED.with(|u| u.borrow_mut().clear());
}

/// Fin d'une actualisation : on libère les vignettes qui ne servent plus et on
/// lance la fabrication de celles qui manquent.
pub fn end_frame() {
    let used = USED.with(|u| u.borrow().clone());
    LOADED.with(|c| c.borrow_mut().retain(|k, _| used.contains(k)));
    make_pending_thumbs();
}

static MAKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Fabrique les vignettes manquantes en arrière-plan, puis actualise.
fn make_pending_thumbs() {
    if PENDING.with(|p| p.borrow().is_empty())
        || MAKING.swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        // Déjà en cours : les demandes attendent la fin du travail actuel.
        return;
    }
    let jobs: Vec<(PathBuf, Kind)> = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    std::thread::spawn(move || {
        let dir = paths::images_dir();
        let mut made = 0;
        for (src, kind) in jobs {
            match images::ensure_thumb(&dir, &src, kind) {
                Ok(_) => made += 1,
                Err(e) => log::debug!("vignette impossible ({}) : {e}", src.display()),
            }
        }
        MAKING.store(false, std::sync::atomic::Ordering::SeqCst);
        if made > 0 {
            let _ = slint::invoke_from_event_loop(crate::request_refresh);
        }
    });
}

/// Vignette d'une image pour l'affichage ; `None` tant qu'elle n'existe pas
/// encore (elle est alors fabriquée en arrière-plan).
pub fn thumb(src: &Path, kind: Kind) -> Option<slint::Image> {
    let dir = paths::images_dir();
    let th = images::thumb_path(&dir, src, kind)?;
    if !th.is_file() {
        PENDING.with(|p| {
            let mut p = p.borrow_mut();
            if !p.iter().any(|(s, _)| s == src) {
                p.push((src.to_path_buf(), kind));
            }
        });
        return None;
    }
    USED.with(|u| u.borrow_mut().insert(th.clone()));
    load(&th)
}

/// Fond du jeu sélectionné (un seul en mémoire à la fois).
pub fn background(item_id: i64) -> Option<slint::Image> {
    let src = of(item_id).background?;
    let th = images::thumb_path(&paths::images_dir(), &src, Kind::Background)?;
    if !th.is_file() {
        PENDING.with(|p| p.borrow_mut().push((src, Kind::Background)));
        make_pending_thumbs();
        return None;
    }
    slint::Image::load_from_path(&th).ok()
}

/// Logo du jeu affiché.
/// Logo de la zone « sélection », avec son halo de lisibilité.
pub struct LogoView {
    pub image: slint::Image,
    pub halo: slint::Image,
    /// Luminosité moyenne du logo (0 sombre … 1 clair).
    pub luma: f32,
    /// Marge du halo, en fraction de la hauteur du logo.
    pub pad: f32,
}

thread_local! {
    /// Halo du dernier logo affiché (vignette → halo, luminosité, marge).
    static HALO: RefCell<Option<(PathBuf, slint::Image, f32, f32)>> = const { RefCell::new(None) };
}

pub fn logo(item_id: i64) -> Option<LogoView> {
    let src = of(item_id).logo?;
    let th = images::thumb_path(&paths::images_dir(), &src, Kind::Logo)?;
    if !th.is_file() {
        PENDING.with(|p| p.borrow_mut().push((src, Kind::Logo)));
        make_pending_thumbs();
        return None;
    }
    let image = slint::Image::load_from_path(&th).ok()?;
    let cached = HALO.with(|h| {
        h.borrow()
            .as_ref()
            .filter(|(p, ..)| *p == th)
            .map(|(_, img, luma, pad)| (img.clone(), *luma, *pad))
    });
    let (halo, luma, pad) = match cached {
        Some(c) => c,
        None => {
            let rgba = image::open(&th).ok()?.to_rgba8();
            let pad_px = 20;
            let (halo, luma) = images::logo_halo(&rgba, pad_px);
            let pad = pad_px as f32 / rgba.height().max(1) as f32;
            let buf = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                halo.as_raw(),
                halo.width(),
                halo.height(),
            );
            let img = slint::Image::from_rgba8(buf);
            HALO.with(|h| *h.borrow_mut() = Some((th.clone(), img.clone(), luma, pad)));
            (img, luma, pad)
        }
    };
    Some(LogoView {
        image,
        halo,
        luma,
        pad,
    })
}

/// Relit la liste des images enregistrées.
pub fn reload(lib: &Library) {
    let mut map: HashMap<i64, ItemImages> = HashMap::new();
    for s in lib.images().unwrap_or_default() {
        if !s.file.is_file() {
            continue;
        }
        let e = map.entry(s.item_id).or_default();
        match Kind::parse(&s.kind) {
            Some(Kind::Cover) => e.cover = Some(s.file),
            Some(Kind::Icon) => e.icon = Some(s.file),
            Some(Kind::Background) => e.background = Some(s.file),
            Some(Kind::Logo) => e.logo = Some(s.file),
            None => {}
        }
    }
    STORED.with(|m| *m.borrow_mut() = map);
}

pub fn of(item_id: i64) -> ItemImages {
    STORED.with(|m| m.borrow().get(&item_id).cloned().unwrap_or_default())
}

/// Image pour l'interface, chargée une seule fois.
pub fn load(path: &Path) -> Option<slint::Image> {
    LOADED.with(|c| {
        if let Some(img) = c.borrow().get(path) {
            return Some(img.clone());
        }
        let img = slint::Image::load_from_path(path).ok()?;
        c.borrow_mut().insert(path.to_path_buf(), img.clone());
        Some(img)
    })
}

fn to_slint(img: &DynamicImage, max: u32) -> slint::Image {
    let small = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img.clone()
    };
    let rgba = small.to_rgba8();
    let buf = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    slint::Image::from_rgba8(buf)
}

// ---------------------------------------------------------------------------
// Attribution automatique
// ---------------------------------------------------------------------------

/// Ce qu'il faut chercher pour un élément sans image.
struct AutoJob {
    item_id: i64,
    name: String,
    space: Space,
    /// Intégration et identifiant (images connues du launcher).
    integration: Option<(String, String)>,
    exe: Option<PathBuf>,
    install_dir: Option<PathBuf>,
    need: Vec<Kind>,
}

/// Réglages des images automatiques, lus sur le fil de l'interface.
#[derive(Clone)]
pub struct AutoCfg {
    pub by_name: bool,
    pub sgdb: bool,
    pub sgdb_kinds: Vec<Kind>,
    pub sgdb_priority: bool,
    pub sgdb_filters: launchme_core::sgdb::Filters,
    /// Intégrations exclues de SteamGridDB.
    pub sgdb_excluded: HashSet<String>,
}

impl AutoCfg {
    pub fn read(app: &App) -> Self {
        let s = &app.settings;
        let mut kinds = Vec::new();
        for (on, k) in [
            (s.sgdb_covers, Kind::Cover),
            (s.sgdb_backgrounds, Kind::Background),
            (s.sgdb_logos, Kind::Logo),
            (s.sgdb_icons, Kind::Icon),
        ] {
            if on {
                kinds.push(k);
            }
        }
        let sgdb_excluded = launchers::all()
            .iter()
            .map(|i| i.key().to_string())
            .filter(|k| crate::settings::flag(&app.library, &format!("sgdb.exclude.{k}"), false))
            .collect();
        Self {
            by_name: s.images_by_name,
            sgdb: s.sgdb_enabled,
            sgdb_kinds: kinds,
            sgdb_priority: s.sgdb_priority,
            sgdb_filters: s.sgdb_filters(),
            sgdb_excluded,
        }
    }
}

/// Cherche en arrière-plan les images manquantes (jamais celles choisies à la main).
pub fn auto_fetch(app: &Rc<RefCell<App>>) {
    let a = app.borrow();
    if !a.settings.images_auto || a.demo {
        return;
    }
    let cfg = AutoCfg::read(&a);
    // Images déjà réglées (fichier présent, ou choix manuel même « aucune »).
    let settled: HashSet<(i64, String)> = a
        .library
        .images()
        .unwrap_or_default()
        .into_iter()
        // Fichier vide : déjà cherché sans succès (pas de nouvelle requête à
        // chaque démarrage ; « vider et rechercher » relance la recherche).
        .filter(|s| s.manual || s.file.as_os_str().is_empty() || s.file.is_file())
        .map(|s| (s.item_id, s.kind))
        .collect();
    let sources = a.library.all_sources().unwrap_or_default();
    let mut jobs = Vec::new();
    for space in [Space::Games, Space::Apps] {
        for item in a.library.items(space).unwrap_or_default() {
            if item.hidden || TRIED.with(|t| t.borrow().contains(&item.id)) {
                continue;
            }
            let missing = |k: Kind| !settled.contains(&(item.id, k.as_str().to_string()));
            let wanted: &[Kind] = if space == Space::Games {
                &[Kind::Cover, Kind::Icon, Kind::Background, Kind::Logo]
            } else {
                &[Kind::Icon]
            };
            let mut need: Vec<Kind> = wanted.iter().copied().filter(|k| missing(*k)).collect();
            if need.is_empty() {
                continue;
            }
            let src = sources.iter().find(|s| s.id == item.source_id);
            let integration = src
                .filter(|s| s.kind == SourceKind::Integration)
                .zip(item.external_id.clone())
                .map(|(s, e)| (s.key.clone(), e));
            // Hors intégration et sans SteamGridDB : recherche par nom seulement si permise.
            if integration.is_none() && space == Space::Games && !cfg.by_name && !cfg.sgdb {
                need.retain(|k| *k == Kind::Icon);
            }
            TRIED.with(|t| t.borrow_mut().insert(item.id));
            jobs.push(AutoJob {
                item_id: item.id,
                name: item.name.clone(),
                space,
                integration,
                exe: item.exe.clone(),
                install_dir: item.workdir.clone(),
                need,
            });
        }
    }
    drop(a);
    if jobs.is_empty() {
        return;
    }
    // Nouvelle recherche : le réseau est peut-être revenu.
    NET_FAILURES.store(0, std::sync::atomic::Ordering::Relaxed);
    let total = jobs.len();
    std::thread::spawn(move || {
        let dir = paths::images_dir();
        let sgdb_key = if cfg.sgdb {
            launchme_core::secrets::get(crate::SGDB_SECRET)
        } else {
            None
        };
        for (n, job) in jobs.into_iter().enumerate() {
            let _ = slint::invoke_from_event_loop(move || crate::set_image_progress(n, total));
            let sources = auto_sources(&job, &cfg, sgdb_key.as_deref());
            let mut saved = Vec::new();
            for kind in &job.need {
                for r in sources.get(*kind) {
                    if matches!(r, ImageRef::Url(_)) && offline() {
                        continue;
                    }
                    match images::fetch(r) {
                        Ok((_, img)) => {
                            let out = images::render(
                                &img,
                                *kind,
                                Mode::Fill,
                                Crop::centered(img.width(), img.height(), *kind),
                            );
                            match images::save(&dir, job.item_id, *kind, &out) {
                                Ok(p) => saved.push((*kind, p)),
                                Err(e) => log::warn!("image non enregistrée : {e}"),
                            }
                            break;
                        }
                        Err(e) => {
                            log::debug!("image indisponible ({r:?}) : {e}");
                            if matches!(r, ImageRef::Url(_))
                                && matches!(e, launchme_core::Error::Http(_))
                            {
                                note_network_failure();
                            }
                        }
                    }
                }
            }
            let id = job.item_id;
            // Types introuvables : notés pour ne pas les rechercher à chaque démarrage.
            let not_found: Vec<Kind> = job
                .need
                .iter()
                .copied()
                .filter(|k| !saved.iter().any(|(s, _)| s == k))
                .collect();
            if saved.is_empty() && offline() {
                // Hors ligne : on réessaiera plus tard.
                continue;
            }
            let _ = slint::invoke_from_event_loop(move || {
                with_ui(|_, app| {
                    let a = app.borrow();
                    // Un choix manuel fait entre-temps n'est jamais remplacé.
                    let manual: HashSet<String> = a
                        .library
                        .images()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|s| s.item_id == id && s.manual)
                        .map(|s| s.kind)
                        .collect();
                    for (kind, p) in &saved {
                        if !manual.contains(kind.as_str()) {
                            let _ = a.library.set_image(id, kind.as_str(), p, false);
                        }
                    }
                    for kind in &not_found {
                        if !manual.contains(kind.as_str()) {
                            let _ = a.library.set_image(id, kind.as_str(), Path::new(""), false);
                        }
                    }
                });
                if !saved.is_empty() {
                    // Actualisation regroupée : pas une par image.
                    crate::request_refresh();
                }
            });
        }
        let _ = slint::invoke_from_event_loop(move || crate::set_image_progress(total, total));
    });
}

/// Échecs réseau consécutifs pendant une recherche automatique : au-delà de 3,
/// on considère le PC hors ligne et on se contente des images locales.
static NET_FAILURES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn offline() -> bool {
    NET_FAILURES.load(std::sync::atomic::Ordering::Relaxed) >= 3
}

fn note_network_failure() {
    NET_FAILURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Icône du programme lui-même : son exécutable, ou le programme principal
/// de son dossier d'installation (League of Legends…). Windows seulement.
fn os_icon(exe: Option<&Path>, install_dir: Option<&Path>) -> Option<ImageRef> {
    if !cfg!(windows) {
        return None;
    }
    let program = exe
        .map(Path::to_path_buf)
        .filter(|p| p.is_file())
        .or_else(|| install_dir.and_then(launchme_core::watched::main_program))?;
    program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        .then_some(ImageRef::File(program))
}

/// Sources d'images automatiques d'un élément, de la plus sûre à la moins sûre
/// (SteamGridDB en premier si on lui donne la priorité).
fn auto_sources(job: &AutoJob, cfg: &AutoCfg, sgdb_key: Option<&str>) -> ImageSources {
    let mut out = ImageSources::default();
    let mut steam_appid = None;
    if let Some((key, ext)) = &job.integration {
        if let Some(integ) = launchers::find(key) {
            out.extend(integ.images(ext));
        }
        if key == "steam" {
            steam_appid = ext.parse::<u32>().ok();
        }
    }
    let missing_after = |out: &ImageSources| job.need.iter().any(|k| out.get(*k).is_empty());

    // SteamGridDB (clé de l'utilisateur), sauf pour les intégrations exclues.
    let excluded = job
        .integration
        .as_ref()
        .is_some_and(|(k, _)| cfg.sgdb_excluded.contains(k));
    if let Some(key) = sgdb_key
        && !excluded
        && !offline()
        && (cfg.sgdb_priority || missing_after(&out))
    {
        let kinds: Vec<Kind> = job
            .need
            .iter()
            .copied()
            .filter(|k| cfg.sgdb_kinds.contains(k))
            .collect();
        if !kinds.is_empty()
            && let Ok(game) = launchme_core::sgdb::find_game(key, &job.name, steam_appid, true)
        {
            let found = launchme_core::sgdb::sources(key, game, &kinds, &cfg.sgdb_filters, 1);
            if cfg.sgdb_priority {
                out.prepend(found);
            } else {
                out.extend(found);
            }
        }
    }

    // Boutique Steam : le jeu Steam lui-même, ou recherche par nom exact.
    if !offline() && missing_after(&out) {
        if let Some(appid) = steam_appid {
            out.extend(images::steam_store_images(appid));
        } else if job.space == Space::Games
            && cfg.by_name
            && job.need.iter().any(|k| *k != Kind::Icon)
            && let Ok(results) = images::steam_search(&job.name)
            && let Some((appid, _)) = results
                .iter()
                .find(|(_, n)| images::same_title(n, &job.name))
        {
            out.extend(images::steam_store_images(*appid));
        }
    }

    // Icône de l'OS : celle du programme.
    if let Some(r) = os_icon(job.exe.as_deref(), job.install_dir.as_deref()) {
        out.icon.push(r);
    }
    out
}

// ---------------------------------------------------------------------------
// Fenêtre « apparence » : propositions, Google, fichier, coller
// ---------------------------------------------------------------------------

struct Picker {
    item_id: i64,
    name: String,
    kind: Kind,
    /// Images proposées (original complet), dans l'ordre affiché.
    candidates: Vec<(Vec<u8>, DynamicImage)>,
    /// Image en cours de recadrage.
    cropping: Option<(Vec<u8>, DynamicImage)>,
    /// Numéro de la recherche en cours (les résultats d'une ancienne sont ignorés).
    generation: u64,
}

/// Ouvre la fenêtre « apparence » d'un élément.
pub fn open(ui: &AppWindow, app: &Rc<RefCell<App>>, item_id: i64) {
    let Some(item) = app.borrow().library.item(item_id).ok().flatten() else {
        return;
    };
    let kind = if item.space == Space::Apps {
        Kind::Icon
    } else {
        Kind::Cover
    };
    PICKER.with(|p| {
        *p.borrow_mut() = Some(Picker {
            item_id,
            name: item.name.clone(),
            kind,
            candidates: Vec::new(),
            cropping: None,
            generation: 0,
        })
    });
    ui.set_art_name(item.name.clone().into());
    ui.set_art_tab(kind_index(kind));
    ui.set_art_url("".into());
    ui.set_art_open(true);
    show_current(ui, item_id);
    search(ui, app, &item, kind);
}

fn kind_index(k: Kind) -> i32 {
    match k {
        Kind::Cover => 0,
        Kind::Icon => 1,
        Kind::Background => 2,
        Kind::Logo => 3,
    }
}

fn kind_of(i: i32) -> Kind {
    match i {
        1 => Kind::Icon,
        2 => Kind::Background,
        3 => Kind::Logo,
        _ => Kind::Cover,
    }
}

fn show_current(ui: &AppWindow, item_id: i64) {
    let imgs = of(item_id);
    let kind = kind_of(ui.get_art_tab());
    let path = match kind {
        Kind::Cover => imgs.cover,
        Kind::Icon => imgs.icon,
        Kind::Background => imgs.background,
        Kind::Logo => imgs.logo,
    };
    match path.and_then(|p| slint::Image::load_from_path(&p).ok()) {
        Some(img) => {
            ui.set_art_current(img);
            ui.set_art_has_current(true);
        }
        None => ui.set_art_has_current(false),
    }
}

/// Changement d'onglet (jaquette, icône, fond).
pub fn set_tab(ui: &AppWindow, app: &Rc<RefCell<App>>, tab: i32) {
    let Some(id) = PICKER.with(|p| {
        p.borrow_mut().as_mut().map(|p| {
            p.kind = kind_of(tab);
            p.candidates.clear();
            p.item_id
        })
    }) else {
        return;
    };
    ui.set_art_tab(tab);
    show_current(ui, id);
    if let Some(item) = app.borrow().library.item(id).ok().flatten() {
        search(ui, app, &item, kind_of(tab));
    }
}

/// Propositions automatiques : launcher, boutique Steam (par nom), exécutable.
fn search(ui: &AppWindow, app: &Rc<RefCell<App>>, item: &Item, kind: Kind) {
    let generation = PICKER.with(|p| {
        p.borrow_mut()
            .as_mut()
            .map(|p| {
                p.generation += 1;
                p.candidates.clear();
                p.generation
            })
            .unwrap_or(0)
    });
    ui.set_art_candidates(ModelRc::new(VecModel::<CandidateView>::default()));
    ui.set_art_searching(true);
    let source = app.borrow().library.source(item.source_id).ok().flatten();
    let integration = source
        .filter(|s| s.kind == SourceKind::Integration)
        .zip(item.external_id.clone())
        .map(|(s, e)| (s.key, e));
    let (name, exe, item_id) = (item.name.clone(), item.exe.clone(), item.id);
    let install_dir = item.workdir.clone();
    let demo = app.borrow().demo;
    std::thread::spawn(move || {
        let mut refs: Vec<(ImageRef, String)> = Vec::new();
        let pick = |s: &ImageSources| -> Vec<ImageRef> { s.get(kind).clone() };
        if let Some((key, ext)) = &integration
            && let Some(integ) = launchers::find(key)
        {
            for r in pick(&integ.images(ext)) {
                refs.push((r, integ.name().to_string()));
            }
        }
        // SteamGridDB (si une clé est enregistrée) : jusqu'à 8 propositions.
        if !demo && let Some(key) = launchme_core::secrets::get(crate::SGDB_SECRET) {
            let appid = integration
                .as_ref()
                .filter(|(k, _)| k == "steam")
                .and_then(|(_, e)| e.parse::<u32>().ok());
            if let Ok(game) = launchme_core::sgdb::find_game(&key, &name, appid, false) {
                let filters = launchme_core::sgdb::Filters::default();
                if let Ok(urls) = launchme_core::sgdb::images(&key, game, kind, &filters, 8) {
                    for u in urls {
                        refs.push((ImageRef::Url(u), "SteamGridDB".to_string()));
                    }
                }
            }
        }
        if !demo {
            // Boutique Steam : le jeu lui-même, puis les résultats de recherche par nom.
            let mut appids = Vec::new();
            if let Some((key, ext)) = &integration
                && key == "steam"
                && let Ok(id) = ext.parse::<u32>()
            {
                appids.push((id, name.clone()));
            }
            if let Ok(found) = images::steam_search(&name) {
                for (id, n) in found.into_iter().take(5) {
                    if !appids.iter().any(|(a, _)| *a == id) {
                        appids.push((id, n));
                    }
                }
            }
            for (id, n) in appids {
                // Une seule proposition par jeu et par type (la meilleure).
                if let Some(r) = pick(&images::steam_store_images(id)).into_iter().next() {
                    refs.push((r, format!("Steam · {n}")));
                }
            }
        }
        if kind == Kind::Icon
            && let Some(r) = os_icon(exe.as_deref(), install_dir.as_deref())
        {
            refs.push((r, tr("programme")));
        }
        let _ = item_id;
        // Téléchargement une par une : chaque image apparaît dès qu'elle arrive.
        let mut seen_files = HashSet::new();
        for (r, label) in refs {
            if let ImageRef::File(p) = &r
                && !seen_files.insert(p.clone())
            {
                continue;
            }
            let Ok((bytes, img)) = images::fetch(&r) else {
                continue;
            };
            let thumb = img.thumbnail(320, 320).to_rgba8();
            let size = format!("{}×{}", img.width(), img.height());
            let _ = slint::invoke_from_event_loop(move || {
                with_ui(|ui, _| add_candidate(ui, generation, bytes, img, thumb, label, size));
            });
        }
        let _ = slint::invoke_from_event_loop(move || {
            with_ui(|ui, _| {
                if PICKER.with(|p| p.borrow().as_ref().map(|p| p.generation)) == Some(generation) {
                    ui.set_art_searching(false);
                }
            });
        });
    });
}

fn add_candidate(
    ui: &AppWindow,
    generation: u64,
    bytes: Vec<u8>,
    img: DynamicImage,
    thumb: image::RgbaImage,
    label: String,
    size: String,
) {
    let ok = PICKER.with(|p| {
        let mut p = p.borrow_mut();
        match p.as_mut() {
            Some(p) if p.generation == generation => {
                p.candidates.push((bytes, img));
                true
            }
            _ => false,
        }
    });
    if !ok {
        return;
    }
    let buf = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        thumb.as_raw(),
        thumb.width(),
        thumb.height(),
    );
    let model = ui.get_art_candidates();
    let mut list: Vec<CandidateView> = model.iter().collect();
    list.push(CandidateView {
        image: slint::Image::from_rgba8(buf),
        label: label.into(),
        size: size.into(),
    });
    ui.set_art_candidates(ModelRc::new(VecModel::from(list)));
}

/// Une proposition choisie : on passe au recadrage.
pub fn choose(ui: &AppWindow, index: i32) {
    let chosen = PICKER.with(|p| {
        p.borrow()
            .as_ref()
            .and_then(|p| p.candidates.get(index.max(0) as usize).cloned())
    });
    if let Some((bytes, img)) = chosen {
        start_crop(ui, bytes, img);
    }
}

/// Image venue d'ailleurs (fichier, glisser-déposer, presse-papiers, adresse).
pub fn start_crop(ui: &AppWindow, bytes: Vec<u8>, img: DynamicImage) {
    let Some(kind) = PICKER.with(|p| p.borrow().as_ref().map(|p| p.kind)) else {
        return;
    };
    // Un logo ne se recadre pas : il est enregistré tel quel (transparence gardée).
    if kind == Kind::Logo {
        PICKER.with(|p| {
            if let Some(p) = p.borrow_mut().as_mut() {
                p.cropping = Some((bytes, img));
            }
        });
        with_ui(apply_crop);
        return;
    }
    let c = Crop::centered(img.width(), img.height(), kind);
    ui.set_crop_image(to_slint(&img, 1600));
    ui.set_crop_aspect(kind.aspect());
    ui.set_crop_img_aspect(img.width() as f32 / img.height().max(1) as f32);
    ui.set_crop_base_w(c.w);
    ui.set_crop_base_h(c.h);
    ui.set_crop_zoom(1.0);
    ui.set_crop_cx(c.x + c.w / 2.0);
    ui.set_crop_cy(c.y + c.h / 2.0);
    ui.set_crop_fit(false);
    ui.set_crop_info(format!("{}×{}", img.width(), img.height()).into());
    PICKER.with(|p| {
        if let Some(p) = p.borrow_mut().as_mut() {
            p.cropping = Some((bytes, img));
        }
    });
    ui.set_crop_open(true);
}

/// « valider » le recadrage : rendu, enregistrement (choix manuel), actualisation.
pub fn apply_crop(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let Some((item_id, kind, bytes, img)) = PICKER.with(|p| {
        p.borrow_mut()
            .as_mut()
            .and_then(|p| p.cropping.take().map(|(b, i)| (p.item_id, p.kind, b, i)))
    }) else {
        return;
    };
    let zoom = ui.get_crop_zoom().max(1.0);
    let (w, h) = (ui.get_crop_base_w() / zoom, ui.get_crop_base_h() / zoom);
    let crop = Crop {
        x: ui.get_crop_cx() - w / 2.0,
        y: ui.get_crop_cy() - h / 2.0,
        w,
        h,
    };
    let mode = if ui.get_crop_fit() {
        Mode::FitBlur
    } else {
        Mode::Fill
    };
    let out = images::render(&img, kind, mode, crop);
    let dir = paths::images_dir();
    let saved = images::save(&dir, item_id, kind, &out).and_then(|p| {
        let _ = images::save_original(&dir, item_id, kind, &bytes);
        app.borrow()
            .library
            .set_image(item_id, kind.as_str(), &p, true)?;
        Ok(p)
    });
    match saved {
        Ok(_) => {
            ui.set_crop_open(false);
            refresh(ui, &app.borrow());
            show_current(ui, item_id);
            ui.set_status_message(tr("image enregistrée").into());
        }
        Err(e) => {
            log::warn!("image non enregistrée : {e}");
            ui.set_status_message(format!("{} : {e}", tr("image non enregistrée")).into());
        }
    }
}

/// « revenir à l'automatique » : l'image choisie est oubliée, une nouvelle
/// recherche automatique est lancée.
pub fn reset_auto(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let Some((item_id, kind)) = PICKER.with(|p| p.borrow().as_ref().map(|p| (p.item_id, p.kind)))
    else {
        return;
    };
    let _ = app.borrow().library.clear_image(item_id, kind.as_str());
    TRIED.with(|t| t.borrow_mut().remove(&item_id));
    refresh(ui, &app.borrow());
    show_current(ui, item_id);
    auto_fetch(app);
}

/// « tout automatique » : jaquette, icône, fond et logo choisis à la main sont
/// oubliés d'un coup, puis tout est recherché automatiquement.
pub fn reset_all(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let Some(item_id) = PICKER.with(|p| p.borrow().as_ref().map(|p| p.item_id)) else {
        return;
    };
    for kind in Kind::ALL {
        let _ = app.borrow().library.clear_image(item_id, kind.as_str());
    }
    TRIED.with(|t| t.borrow_mut().remove(&item_id));
    refresh(ui, &app.borrow());
    show_current(ui, item_id);
    if app.borrow().settings.images_auto {
        ui.set_status_message(tr("recherche automatique de toutes les images…").into());
        auto_fetch(app);
    } else {
        ui.set_status_message(tr("images automatiques désactivées (Paramètres › Images)").into());
    }
}

/// « aucune » : on garde les initiales colorées (choix manuel, sans fichier).
pub fn set_none(ui: &AppWindow, app: &Rc<RefCell<App>>) {
    let Some((item_id, kind)) = PICKER.with(|p| p.borrow().as_ref().map(|p| (p.item_id, p.kind)))
    else {
        return;
    };
    let _ = app
        .borrow()
        .library
        .set_image(item_id, kind.as_str(), Path::new(""), true);
    refresh(ui, &app.borrow());
    show_current(ui, item_id);
}

/// Recherche Google Images dans le navigateur, déjà remplie selon le type.
pub fn google(ui: &AppWindow) {
    let Some((name, kind)) = PICKER.with(|p| p.borrow().as_ref().map(|p| (p.name.clone(), p.kind)))
    else {
        return;
    };
    let q = format!("{name} {}", kind.search_words());
    let url = format!(
        "https://www.google.com/search?tbm=isch&q={}",
        images::url_encode(&q)
    );
    if let Err(e) = open::that_detached(url) {
        log::warn!("navigateur introuvable : {e}");
    }
    ui.set_art_hint(
        tr("Dans le navigateur : clic droit sur l’image › « copier l’image », puis ctrl v ici. Tu peux aussi glisser l’image sur cette fenêtre.").into(),
    );
}

/// Image glissée sur la fenêtre alors que « apparence » est ouverte.
pub fn dropped(ui: &AppWindow, path: &Path) {
    load_in_background(ui, ImageRef::File(path.to_path_buf()));
}

/// Adresse tapée ou collée.
pub fn from_url(ui: &AppWindow, url: &str) {
    let url = url.trim();
    if url.is_empty() {
        return;
    }
    if !url.starts_with("https://") {
        ui.set_art_hint(tr("L’adresse doit commencer par https://").into());
        return;
    }
    load_in_background(ui, ImageRef::Url(url.to_string()));
}

/// « fichier… »
pub fn from_file(ui: &AppWindow) {
    let file = rfd::FileDialog::new()
        .set_title(tr("Choisir une image"))
        .add_filter(
            tr("Images"),
            &["png", "jpg", "jpeg", "webp", "bmp", "gif", "ico"],
        )
        .pick_file();
    if let Some(f) = file {
        load_in_background(ui, ImageRef::File(f));
    }
}

/// ctrl v : image copiée, adresse d'image ou chemin de fichier.
pub fn paste(ui: &AppWindow) {
    let Ok(mut cb) = arboard::Clipboard::new() else {
        ui.set_art_hint(tr("Presse-papiers indisponible.").into());
        return;
    };
    if let Ok(img) = cb.get_image() {
        let w = img.width as u32;
        let h = img.height as u32;
        if let Some(buf) = image::RgbaImage::from_raw(w, h, img.bytes.into_owned()) {
            let dynimg = DynamicImage::ImageRgba8(buf);
            let mut png = Vec::new();
            let _ = dynimg.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png);
            start_crop(ui, png, dynimg);
            return;
        }
    }
    match cb.get_text() {
        Ok(text) => {
            let t = text.trim().trim_matches('"');
            let p = Path::new(t);
            if p.is_file() {
                load_in_background(ui, ImageRef::File(p.to_path_buf()));
            } else {
                from_url(ui, t);
            }
        }
        Err(_) => ui.set_art_hint(tr("Rien à coller : copie d’abord une image.").into()),
    }
}

fn load_in_background(ui: &AppWindow, r: ImageRef) {
    ui.set_art_hint(tr("chargement de l’image…").into());
    let ui_weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = images::fetch(&r);
        let _ = ui_weak.upgrade_in_event_loop(move |ui| match result {
            Ok((bytes, img)) => {
                ui.set_art_hint("".into());
                start_crop(&ui, bytes, img);
            }
            Err(e) => ui.set_art_hint(format!("{} : {e}", tr("image illisible")).into()),
        });
    });
}

/// Fermeture de la fenêtre « apparence ».
pub fn close(ui: &AppWindow) {
    PICKER.with(|p| *p.borrow_mut() = None);
    ui.set_art_open(false);
    ui.set_crop_open(false);
    ui.set_art_hint("".into());
}

/// La fenêtre « apparence » est-elle ouverte ?
pub fn is_open() -> bool {
    PICKER.with(|p| p.borrow().is_some())
}

/// Cache vidé : les images automatiques seront cherchées à nouveau.
/// « tout remettre en automatique » : oublie toutes les images, choisies à la
/// main ou non (« aucune image » compris), pour toute la bibliothèque.
pub fn clear_all(app: &Rc<RefCell<App>>) -> usize {
    let a = app.borrow();
    let dir = paths::images_dir();
    let mut n = 0;
    for s in a.library.images().unwrap_or_default() {
        let _ = a.library.clear_image(s.item_id, &s.kind);
        // Seulement les copies de LaunchMe, jamais un fichier ailleurs.
        if s.file.starts_with(&dir) {
            let _ = std::fs::remove_file(&s.file);
        }
        n += 1;
    }
    TRIED.with(|t| t.borrow_mut().clear());
    LOADED.with(|c| c.borrow_mut().clear());
    reload(&a.library);
    n
}

pub fn clear_auto(app: &Rc<RefCell<App>>) -> usize {
    let a = app.borrow();
    let mut n = 0;
    for s in a.library.images().unwrap_or_default() {
        if !s.manual {
            let _ = a.library.clear_image(s.item_id, &s.kind);
            let _ = std::fs::remove_file(&s.file);
            n += 1;
        }
    }
    TRIED.with(|t| t.borrow_mut().clear());
    LOADED.with(|c| c.borrow_mut().clear());
    reload(&a.library);
    n
}
