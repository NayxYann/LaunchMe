//! Textes affichés depuis le code Rust (messages de la barre d'état, erreurs).
//! Les textes des fichiers `.slint` passent par `@tr()` et `launchme.po`.
//! Un test vérifie que chaque `tr("…")` du code a sa traduction anglaise.

use std::sync::OnceLock;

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
];

fn english() -> bool {
    static EN_UI: OnceLock<bool> = OnceLock::new();
    *EN_UI.get_or_init(|| {
        !sys_locale::get_locale()
            .unwrap_or_default()
            .to_lowercase()
            .starts_with("fr")
    })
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
