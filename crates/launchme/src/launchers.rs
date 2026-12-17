//! Intégrations côté application : réglages, recherche des jeux, fermeture
//! automatique des launchers.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use launchme_core::db::Library;
use launchme_core::integrations::{self, FoundGame, Integration, Options};

use crate::settings::{flag, set_flag};

/// Délai maximum de la recherche d'une intégration : une intégration bloquée
/// ne bloque ni les autres ni l'interface.
const SCAN_TIMEOUT: Duration = Duration::from_secs(60);

/// Emplacements indiqués par l'utilisateur (clé → dossier), lus au démarrage
/// et à chaque changement ; partagés avec les fils de recherche et de suivi.
static PATHS: std::sync::Mutex<Option<std::collections::HashMap<String, PathBuf>>> =
    std::sync::Mutex::new(None);

fn paths() -> std::collections::HashMap<String, PathBuf> {
    PATHS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Recharge les emplacements indiqués (à appeler sur le fil de l'interface).
pub fn load_paths(lib: &Library) {
    let map = integrations::all()
        .iter()
        .filter(|i| i.path_setting().is_some())
        .filter_map(|i| {
            lib.setting(&format!("integration.{}.path", i.key()))
                .ok()
                .flatten()
                .filter(|p| !p.is_empty())
                .map(|p| (i.key().to_string(), PathBuf::from(p)))
        })
        .collect();
    *PATHS.lock().unwrap_or_else(|e| e.into_inner()) = Some(map);
}

/// Emplacement indiqué pour une intégration.
pub fn user_path(key: &str) -> Option<PathBuf> {
    paths().get(key).cloned()
}

pub fn set_user_path(lib: &Library, key: &str, path: Option<&std::path::Path>) {
    let value = path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let _ = lib.set_setting(&format!("integration.{key}.path"), &value);
    load_paths(lib);
}

/// Toutes les intégrations, avec les emplacements indiqués.
pub fn all() -> Vec<Box<dyn Integration>> {
    integrations::all_with(&paths())
}

/// Intégration proposée sur ce système (les launchers Windows n'existent pas
/// sous Linux). Liste calculée une fois.
pub fn available(key: &str) -> bool {
    static KEYS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| all().iter().map(|i| i.key()).collect())
        .contains(&key)
}

pub fn find(key: &str) -> Option<Box<dyn Integration>> {
    all().into_iter().find(|i| i.key() == key)
}

/// Intégration suivie ? Nouvelle installation : rien n'est coché tant que
/// l'accueil n'a pas été validé ; après, une intégration jamais réglée l'est.
pub fn enabled(lib: &Library, key: &str) -> bool {
    let welcomed = lib.setting("welcome.done").ok().flatten().is_some();
    flag(lib, &format!("integration.{key}.enabled"), welcomed)
}

/// Enregistre l'état actuel de chaque intégration (fin de l'accueil) : les
/// choix de l'accueil restent exactement ceux affichés.
pub fn save_all_enabled(lib: &Library) {
    for i in all() {
        let on = enabled(lib, i.key());
        set_enabled(lib, i.key(), on);
    }
}

pub fn set_enabled(lib: &Library, key: &str, on: bool) {
    set_flag(lib, &format!("integration.{key}.enabled"), on);
    if let Ok(Some(src)) = lib.source_by_key(key) {
        let _ = lib.set_source_enabled(src.id, on);
    }
}

/// Fermer ce launcher après une partie (décoché par défaut).
pub fn autoclose(lib: &Library, key: &str) -> bool {
    flag(lib, &format!("integration.{key}.autoclose"), false)
}

pub fn set_autoclose(lib: &Library, key: &str, on: bool) {
    set_flag(lib, &format!("integration.{key}.autoclose"), on);
}

/// Réglages déclarés d'une intégration, avec leurs valeurs.
pub fn options(lib: &Library, integ: &dyn Integration) -> Options {
    integ
        .settings()
        .iter()
        .map(|d| {
            (
                d.key.to_string(),
                flag(
                    lib,
                    &format!("integration.{}.{}", integ.key(), d.key),
                    d.default,
                ),
            )
        })
        .collect()
}

pub fn set_option(lib: &Library, key: &str, opt: &str, on: bool) {
    set_flag(lib, &format!("integration.{key}.{opt}"), on);
}

/// Résultat de la recherche d'une intégration.
pub struct ScanResult {
    pub key: &'static str,
    pub name: &'static str,
    pub detected: Option<PathBuf>,
    /// `None` : launcher absent ou délai dépassé ; `Some(Err)` : erreur.
    /// Dans ces cas la bibliothèque n'est pas touchée.
    pub games: Option<Result<Vec<FoundGame>, String>>,
    /// Jeux possédés non installés (vide si l'intégration n'en donne pas).
    pub owned: Vec<FoundGame>,
    pub owned_error: Option<String>,
}

/// Nom de la clé personnelle d'une intégration dans le trousseau.
pub fn secret_name(key: &str) -> String {
    format!("{key}.api")
}

/// Travail préparé sur le fil de l'interface (lecture des réglages).
pub struct Job {
    integ: Box<dyn Integration>,
    opts: Options,
}

pub fn jobs(lib: &Library) -> Vec<Job> {
    jobs_where(lib, |key| enabled(lib, key))
}

/// Toutes les intégrations, suivies ou non (détection pour l'accueil).
pub fn jobs_all(lib: &Library) -> Vec<Job> {
    jobs_where(lib, |_| true)
}

fn jobs_where(lib: &Library, keep: impl Fn(&str) -> bool) -> Vec<Job> {
    all()
        .into_iter()
        .filter(|i| keep(i.key()))
        .map(|integ| {
            let opts = options(lib, integ.as_ref());
            Job { integ, opts }
        })
        .collect()
}

/// Lance chaque intégration dans son fil, avec un délai maximum.
pub fn run(jobs: Vec<Job>, progress: impl Fn(usize, usize, &'static str)) -> Vec<ScanResult> {
    let total = jobs.len();
    let handles: Vec<_> =
        jobs.into_iter()
            .map(|job| {
                let (tx, rx) = mpsc::channel();
                let key = job.integ.key();
                let name = job.integ.name();
                std::thread::spawn(move || {
                    let detected = job.integ.detect();
                    let games = detected
                        .as_ref()
                        .map(|_| job.integ.scan(&job.opts).map_err(|e| e.to_string()));
                    let (mut owned, mut owned_error) = (Vec::new(), None);
                    if detected.is_some() {
                        let secret = job.integ.secret().and_then(|_| {
                            launchme_core::secrets::get(&secret_name(job.integ.key()))
                        });
                        match job.integ.owned(&job.opts, secret.as_deref()) {
                            Ok(o) => owned = o,
                            Err(e) => {
                                log::warn!("{} : jeux possédés illisibles : {e}", job.integ.name());
                                owned_error = Some(e.to_string());
                            }
                        }
                    }
                    let _ = tx.send((detected, games, owned, owned_error));
                });
                (key, name, rx)
            })
            .collect();
    handles
        .into_iter()
        .enumerate()
        .map(|(n, (key, name, rx))| {
            let r = rx.recv_timeout(SCAN_TIMEOUT);
            progress(n + 1, total, name);
            (key, name, r)
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(key, name, r)| match r {
            Ok((detected, games, owned, owned_error)) => ScanResult {
                key,
                name,
                detected,
                games,
                owned,
                owned_error,
            },
            Err(_) => {
                log::warn!("{name} : recherche trop longue, abandonnée");
                ScanResult {
                    key,
                    name,
                    detected: None,
                    games: None,
                    owned: Vec::new(),
                    owned_error: None,
                }
            }
        })
        .collect()
}

/// État d'une intégration pour la page des paramètres.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub detected: Option<PathBuf>,
    pub error: Option<String>,
    /// Jeux possédés lus (clé personnelle) et erreur éventuelle.
    pub owned: usize,
    pub owned_error: Option<String>,
    /// Jeux trouvés à la dernière lecture (même si l'intégration n'est pas suivie).
    pub found: usize,
}

/// Fermeture automatique : faut-il fermer le launcher, et dans combien de secondes ?
pub struct CloseDecision {
    pub key: &'static str,
    pub name: &'static str,
    pub delay: u64,
}

/// Règles (cahier des charges §5) : case cochée pour ce launcher ; pas si le
/// launcher était ouvert avant le jeu (option) ; pas après une session courte
/// (option) ; jamais si un autre jeu du launcher tourne encore.
#[allow(clippy::too_many_arguments)]
pub fn should_close(
    lib: &Library,
    settings: &crate::settings::Settings,
    integ: &dyn Integration,
    external_id: &str,
    was_open_before: bool,
    session_secs: i64,
    launcher_running: bool,
    other_game_running: bool,
) -> Option<CloseDecision> {
    if !autoclose(lib, integ.key()) || !launcher_running {
        return None;
    }
    if settings.close_keep_if_open && was_open_before {
        log::info!("{} était ouvert avant le jeu : laissé ouvert", integ.name());
        return None;
    }
    if settings.close_keep_short
        && session_secs < crate::settings::SHORT_SESSIONS[settings.close_short]
    {
        log::info!("session courte : {} laissé ouvert", integ.name());
        return None;
    }
    if other_game_running {
        log::info!("un autre jeu de {} tourne : laissé ouvert", integ.name());
        return None;
    }
    if let Some(other) = integ.running_game()
        && other != external_id
    {
        log::info!(
            "un autre jeu {} tourne ({other}) : laissé ouvert",
            integ.name()
        );
        return None;
    }
    Some(CloseDecision {
        key: integ.key(),
        name: integ.name(),
        delay: crate::settings::CLOSE_DELAYS[settings.close_delay] as u64,
    })
}

/// Un autre jeu de cette source tourne-t-il ? (processus lancé depuis son dossier)
pub fn other_game_running(
    lib: &Library,
    source_key: &str,
    except_item: i64,
    procs: &[launchme_core::launch::ProcInfo],
) -> bool {
    let Ok(Some(src)) = lib.source_by_key(source_key) else {
        return false;
    };
    let dirs: Vec<PathBuf> = [
        launchme_core::model::Space::Games,
        launchme_core::model::Space::Apps,
    ]
    .iter()
    .flat_map(|sp| lib.items(*sp).unwrap_or_default())
    .filter(|i| i.source_id == src.id && i.id != except_item && !i.missing)
    .filter_map(|i| i.workdir)
    .filter(|d| d.components().count() > 2)
    .collect();
    procs.iter().any(|p| {
        p.exe
            .as_ref()
            .is_some_and(|exe| dirs.iter().any(|d| exe.starts_with(d)))
    })
}
