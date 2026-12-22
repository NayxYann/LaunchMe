//! Textes affichés depuis le code Rust (messages de la barre d'état, erreurs).
//! Les textes des fichiers `.slint` passent par `@tr()` et `launchme.po`.
//! Un test vérifie que chaque `tr("…")` du code a sa traduction anglaise.

use std::sync::atomic::{AtomicBool, Ordering};

/// (français, anglais)
const EN: &[(&str, &str)] = &[
    ("Choisir le dossier de travail", "Choose the working folder"),
    ("Choisir un programme", "Choose a program"),
    (
        "Choisir le dossier à surveiller",
        "Choose the folder to watch",
    ),
    ("Donne un nom à cette source.", "Give this source a name."),
    ("Ce dossier n’existe pas.", "This folder does not exist."),
    ("source", "source"),
    ("enregistrée", "saved"),
    ("source supprimée", "source deleted"),
    ("nouvel élément détecté", "new item found"),
    ("nouveaux éléments détectés", "new items found"),
    ("éléments introuvables", "items missing"),
    ("dossier inaccessible", "folder unreachable"),
    (
        "Choisis un programme qui existe (bouton « parcourir » ou glisser-déposer).",
        "Choose a program that exists (« browse » button or drag and drop).",
    ),
    ("Donne un nom à cet élément.", "Give this item a name."),
    (
        "Le dossier de travail n’existe pas.",
        "The working folder does not exist.",
    ),
    (
        "Le programme est introuvable : il a peut-être été déplacé ou désinstallé.",
        "The program cannot be found: it may have been moved or uninstalled.",
    ),
    ("Programmes", "Programs"),
    ("Tous les fichiers", "All files"),
    ("actualisation…", "refreshing…"),
    ("ajouté", "added"),
    ("ajoutés à la main", "added manually"),
    ("aujourd’hui", "today"),
    ("bibliothèque relue", "library reloaded"),
    ("dossier impossible à ouvrir", "cannot open the folder"),
    ("dossier introuvable", "folder not found"),
    ("enregistrement impossible", "cannot save"),
    (
        "glisse un programme, pas un dossier",
        "drop a program, not a folder",
    ),
    ("hier", "yesterday"),
    (
        "impossible de retirer un jeu en cours",
        "cannot remove a running game",
    ),
    ("jamais", "never"),
    ("lancement de", "launching"),
    ("lancement impossible", "cannot launch"),
    (
        "les paramètres arrivent dans la v0.4",
        "settings come in v0.4",
    ),
    (
        "les sources personnalisées arrivent dans la v0.3",
        "custom sources come in v0.3",
    ),
    ("manuel", "manual"),
    ("mode démonstration", "demo mode"),
    (
        "mode démonstration : rien n’est désinstallé",
        "demo mode: nothing is uninstalled",
    ),
    ("désinstallation impossible", "uninstall failed"),
    ("modifié", "updated"),
    ("partie déjà en cours :", "already playing:"),
    ("partie terminée", "game over"),
    ("prêt", "ready"),
    ("programme introuvable", "program not found"),
    ("retiré de LaunchMe", "removed from LaunchMe"),
    (
        "session trop courte, non comptée",
        "session too short, not counted",
    ),
    ("téléchargement de LaunchMe", "downloading LaunchMe"),
    ("échec de la mise à jour", "update failed"),
    ("élément", "item"),
    ("élément introuvable", "item not found"),
    ("éléments", "items"),
    ("trouvé", "found"),
    ("lecture des launchers", "reading launchers"),
    ("recherche des images", "finding images"),
    (
        "Choisir l’emplacement du launcher",
        "Choose the launcher location",
    ),
    ("c’est parti ! bonne partie", "let’s go! have fun"),
    ("non trouvé sur ce PC", "not found on this PC"),
    ("indique son emplacement", "set its location"),
    (
        "Emplacement de MultiMC ou de Prism Launcher",
        "Location of MultiMC or Prism Launcher",
    ),
    (
        "Le dossier qui contient MultiMC.exe (ou prismlauncher), ou son dossier de données. Les instances sont trouvées toutes seules.",
        "The folder that contains MultiMC.exe (or prismlauncher), or its data folder. Instances are found automatically.",
    ),
    ("launcher fermé", "launcher closed"),
    ("jeu désinstallé", "game uninstalled"),
    ("jeux désinstallés", "games uninstalled"),
    (
        "clé enregistrée dans le trousseau du système",
        "key saved in the system keyring",
    ),
    ("trousseau indisponible", "keyring unavailable"),
    ("clé supprimée", "key deleted"),
    (
        "clé enregistrée, mais lecture impossible",
        "key saved, but reading failed",
    ),
    ("clé enregistrée", "key saved"),
    ("jeux possédés lus", "owned games read"),
    ("ouverture impossible", "could not open"),
    ("page d’installation ouverte dans", "install page opened in"),
    (
        "masqué : retrouve-le dans « masqués »",
        "hidden: find it in “hidden”",
    ),
    ("de nouveau affiché", "shown again"),
    ("rangé dans les jeux", "moved to games"),
    ("rangé dans les logiciels", "moved to software"),
    (
        "Démarrer Porofessor avec mes parties",
        "Start Porofessor with my games",
    ),
    (
        "Aide en jeu (version autonome, Overwolf ou raccourci, trouvée toute seule). Pas avec VALORANT, qu’il ne prend pas en charge.",
        "In-game helper (standalone, Overwolf or shortcut, found automatically). Not with VALORANT, which it does not support.",
    ),
    (
        "Porofessor avec League of Legends",
        "Porofessor with League of Legends",
    ),
    (
        "Porofessor avec Teamfight Tactics",
        "Porofessor with Teamfight Tactics",
    ),
    (
        "TFT se lance depuis le client League of Legends : s’il n’a pas d’entrée à part, c’est le réglage League of Legends qui compte.",
        "TFT starts from the League of Legends client: if it has no separate entry, the League of Legends setting applies.",
    ),
    (
        "Fermer Porofessor à la fin de la partie",
        "Close Porofessor when the game ends",
    ),
    (
        "Version autonome (ou raccourci) : fermée avec ses processus.",
        "Standalone version (or shortcut): closed with its processes.",
    ),
    (
        "Fermer aussi Overwolf à la fin (version Overwolf)",
        "Also close Overwolf at the end (Overwolf version)",
    ),
    (
        "Ferme Overwolf entier, donc ses autres applications aussi.",
        "Closes all of Overwolf, so its other apps too.",
    ),
    ("vérification de la clé…", "checking the key…"),
    ("clé vérifiée et enregistrée", "key checked and saved"),
    ("clé non enregistrée", "key not saved"),
    ("SteamGridDB pour", "SteamGridDB for"),
    ("sans source", "no source"),
    (
        "images oubliées, recherche automatique en cours",
        "images forgotten, automatic search running",
    ),
    (
        "vue masquée : Paramètres › Apparence pour la réafficher",
        "view hidden: Settings › Appearance to show it again",
    ),
    (
        "recherche automatique de toutes les images…",
        "searching all images automatically…",
    ),
    (
        "images automatiques désactivées (Paramètres › Images)",
        "automatic images are off (Settings › Images)",
    ),
    ("tous", "all"),
    ("favoris", "favorites"),
    ("masqués", "hidden"),
    ("ajouté aux favoris", "added to favorites"),
    ("retiré des favoris", "removed from favorites"),
    (
        "Clé API Steam (jeux non installés)",
        "Steam API key (games not installed)",
    ),
    (
        "Gratuite, créée sur ton compte Steam ; jamais de mot de passe. Ton compte est reconnu sur ce PC. Si la liste reste vide : profil Steam › confidentialité › « détails des jeux » public.",
        "Free, created on your Steam account; never a password. Your account is recognized on this PC. If the list stays empty: Steam profile › privacy › “game details” public.",
    ),
    ("Choisir une image", "Choose an image"),
    (
        "Dans le navigateur : clic droit sur l’image › « copier l’image », puis ctrl v ici. Tu peux aussi glisser l’image sur cette fenêtre.",
        "In the browser: right-click the image › “Copy image”, then press ctrl v here. You can also drag the image onto this window.",
    ),
    ("Images", "Images"),
    (
        "L’adresse doit commencer par https://",
        "The address must start with https://",
    ),
    ("Presse-papiers indisponible.", "Clipboard unavailable."),
    (
        "Rien à coller : copie d’abord une image.",
        "Nothing to paste: copy an image first.",
    ),
    ("automatiques", "automatic"),
    ("bientôt", "coming soon"),
    ("chargement de l’image…", "loading image…"),
    ("choisies à la main", "chosen by hand"),
    ("désactivée", "disabled"),
    ("détecté", "detected"),
    (
        "fermeture du launcher annulée",
        "launcher closing cancelled",
    ),
    ("image enregistrée", "image saved"),
    ("image illisible", "unreadable image"),
    ("image non enregistrée", "image not saved"),
    (
        "images effacées, recherche en cours",
        "images cleared, searching again",
    ),
    (
        "jeu introuvable : il a peut-être été désinstallé.",
        "game not found: it may have been uninstalled.",
    ),
    (
        "jeu non détecté, session non comptée",
        "game not detected, session not counted",
    ),
    ("lecture impossible", "read failed"),
    ("non détecté", "not detected"),
    ("programme", "program"),
    (
        "Écarter les outils et les bandes-son",
        "Skip tools and soundtracks",
    ),
    (
        "Proton, environnements d’exécution, serveurs dédiés, musiques.",
        "Proton, runtimes, dedicated servers, music.",
    ),
    ("recherche des mises à jour…", "checking for updates…"),
    ("disponible :", "available:"),
    ("LaunchMe est à jour.", "LaunchMe is up to date."),
    ("vérification impossible", "check failed"),
    ("bibliothèque sauvegardée", "library backed up"),
    ("paramètres réinitialisés", "settings reset"),
    ("afficher LaunchMe", "show LaunchMe"),
    ("récents", "recent"),
    ("quitter LaunchMe", "quit LaunchMe"),
    ("aucune copie pour l’instant", "no copy yet"),
    ("dernière :", "latest:"),
    ("réglage impossible", "setting failed"),
];

static ENGLISH: AtomicBool = AtomicBool::new(false);

fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Langue du système : français ?
pub fn system_is_french() -> bool {
    sys_locale::get_locale()
        .unwrap_or_default()
        .to_lowercase()
        .starts_with("fr")
}

/// Choisit la langue (`None` : celle du système) pour le code Rust et l'interface.
/// À appeler une fois la fenêtre créée (traductions embarquées de Slint).
pub fn apply_language(code: Option<&str>) {
    let english = match code {
        Some(c) => c == "en",
        None => !system_is_french(),
    };
    ENGLISH.store(english, Ordering::Relaxed);
    // Le français est la langue d'origine des textes : chaîne vide.
    if let Err(e) = slint::select_bundled_translation(if english { "en" } else { "" }) {
        log::warn!("traduction indisponible : {e}");
    }
}

/// Traduit un texte du code Rust selon la langue du système.
pub fn tr(text: &str) -> String {
    if english()
        && let Some((_, en)) = EN.iter().find(|(fr, _)| *fr == text)
    {
        return (*en).to_string();
    }
    text.to_string()
}

/// « 1 élément », « 3 éléments ».
pub fn count_items(n: i64) -> String {
    format!(
        "{n} {}",
        if n <= 1 {
            tr("élément")
        } else {
            tr("éléments")
        }
    )
}

#[cfg(test)]
mod tests {
    use super::EN;

    #[test]
    fn chaque_texte_du_code_est_traduit() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == "i18n.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let mut rest = text.as_str();
            while let Some(i) = rest.find("tr(\"") {
                // Ignore `@tr(` éventuels et les identifiants qui finissent par « tr ».
                let before = rest[..i].chars().last();
                rest = &rest[i + 4..];
                let end = rest.find('"').unwrap();
                let s = &rest[..end];
                rest = &rest[end..];
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '@') {
                    continue;
                }
                if !EN.iter().any(|(fr, _)| *fr == s) {
                    missing.push(format!("{}: {s}", path.display()));
                }
            }
        }
        assert!(missing.is_empty(), "textes sans traduction : {missing:#?}");
    }
}
