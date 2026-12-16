//! SteamGridDB : images de jeux faites par la communauté (jaquettes, fonds,
//! logos, icônes), pour tous les jeux, y compris hors Steam.
//!
//! Facultatif : il faut une clé d'API personnelle et gratuite (compte
//! SteamGridDB, connexion avec Steam), rangée dans le trousseau du système.

use std::io::Read;

use serde_json::Value;

use crate::images::{Kind, url_encode};
use crate::integrations::{ImageRef, ImageSources};
use crate::{Error, Result};

const BASE: &str = "https://www.steamgriddb.com/api/v2";

/// Page où l'on crée sa clé.
pub const KEY_PAGE: &str = "https://www.steamgriddb.com/profile/preferences/api";

/// Filtres de recherche (Paramètres › Images › SteamGridDB).
#[derive(Clone, Debug, PartialEq)]
pub struct Filters {
    /// Style des jaquettes : "" (tous), "alternate", "blurred", "white_logo",
    /// "material", "no_logo".
    pub cover_style: String,
    /// Images pour adultes.
    pub nsfw: bool,
    /// Images humoristiques.
    pub humor: bool,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            cover_style: String::new(),
            nsfw: false,
            humor: true,
        }
    }
}

fn get(key: &str, path: &str) -> Result<Value> {
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Error::Http("clé SteamGridDB invalide".into()));
    }
    let mut resp = crate::update::agent()
        .get(&format!("{BASE}{path}"))
        .header("Authorization", &format!("Bearer {key}"))
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(401) => Error::Http("clé SteamGridDB refusée".into()),
            ureq::Error::StatusCode(404) => Error::Http("introuvable sur SteamGridDB".into()),
            e => Error::Http(format!("SteamGridDB : {e}")),
        })?;
    let mut text = String::new();
    resp.body_mut()
        .as_reader()
        .take(8 * 1024 * 1024)
        .read_to_string(&mut text)?;
    let v: Value = serde_json::from_str(&text)?;
    if v["success"].as_bool() == Some(true) {
        Ok(v["data"].clone())
    } else {
        Err(Error::Http("SteamGridDB : aucun résultat".into()))
    }
}

/// Vérifie qu'une clé est acceptée.
pub fn check_key(key: &str) -> Result<()> {
    get(key, "/search/autocomplete/portal").map(|_| ())
}

/// Résultats d'une recherche par nom : (identifiant, nom).
pub fn parse_search(v: &Value) -> Vec<(u64, String)> {
    v.as_array()
        .map(|l| {
            l.iter()
                .filter_map(|g| Some((g["id"].as_u64()?, g["name"].as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// Recherche par nom.
pub fn search(key: &str, name: &str) -> Result<Vec<(u64, String)>> {
    Ok(parse_search(&get(
        key,
        &format!(
            "/search/autocomplete/{}",
            url_encode(name).replace('+', "%20")
        ),
    )?))
}

/// Jeu SteamGridDB : par son numéro Steam s'il en a un, sinon par son nom.
/// `exact` : n'accepter qu'un nom identique (attribution automatique : pas
/// de risque de mettre les images d'un autre jeu).
pub fn find_game(key: &str, name: &str, steam_appid: Option<u32>, exact: bool) -> Result<u64> {
    if let Some(appid) = steam_appid
        && let Ok(v) = get(key, &format!("/games/steam/{appid}"))
        && let Some(id) = v["id"].as_u64()
    {
        return Ok(id);
    }
    let list = search(key, name)?;
    list.iter()
        .find(|(_, n)| crate::images::same_title(n, name))
        .or_else(|| (!exact).then(|| list.first()).flatten())
        .map(|(id, _)| *id)
        .ok_or_else(|| Error::Http(format!("« {name} » introuvable sur SteamGridDB")))
}

/// Adresses d'images d'une réponse (déjà triées par SteamGridDB, les plus
/// populaires d'abord) ; seules les adresses https sont gardées.
pub fn parse_images(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|l| {
            l.iter()
                .filter_map(|i| i["url"].as_str())
                .filter(|u| u.starts_with("https://"))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Images d'un jeu pour un type.
pub fn images(key: &str, game: u64, kind: Kind, f: &Filters, limit: usize) -> Result<Vec<String>> {
    let nsfw = if f.nsfw { "any" } else { "false" };
    let humor = if f.humor { "any" } else { "false" };
    let common = format!("types=static&nsfw={nsfw}&humor={humor}");
    let path = match kind {
        Kind::Cover => {
            let style = if f.cover_style.is_empty() {
                String::new()
            } else {
                format!("&styles={}", url_encode(&f.cover_style))
            };
            format!("/grids/game/{game}?dimensions=600x900,342x482,660x930&{common}{style}")
        }
        Kind::Background => format!("/heroes/game/{game}?{common}"),
        Kind::Logo => format!("/logos/game/{game}?{common}"),
        Kind::Icon => format!("/icons/game/{game}?{common}"),
    };
    let mut urls = parse_images(&get(key, &path)?);
    urls.truncate(limit);
    Ok(urls)
}

/// Images d'un jeu pour les types demandés (une ou quelques par type).
pub fn sources(key: &str, game: u64, kinds: &[Kind], f: &Filters, limit: usize) -> ImageSources {
    let mut out = ImageSources::default();
    for kind in kinds {
        match images(key, game, *kind, f, limit) {
            Ok(urls) => {
                let list = match kind {
                    Kind::Cover => &mut out.cover,
                    Kind::Icon => &mut out.icon,
                    Kind::Background => &mut out.background,
                    Kind::Logo => &mut out.logo,
                };
                list.extend(urls.into_iter().map(ImageRef::Url));
            }
            Err(e) => log::debug!("SteamGridDB {} : {e}", kind.as_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reponses() {
        let v: Value = serde_json::from_str(
            r#"[{"id":1,"url":"https://cdn2.steamgriddb.com/grid/a.png","thumb":"x","width":600,"height":900},{"id":2,"url":"http://pas-sur/b.png"}]"#,
        )
        .unwrap();
        assert_eq!(
            parse_images(&v),
            vec!["https://cdn2.steamgriddb.com/grid/a.png"]
        );
        let s: Value = serde_json::from_str(r#"[{"id":5,"name":"Portal"},{"name":"x"}]"#).unwrap();
        assert_eq!(parse_search(&s), vec![(5, "Portal".to_string())]);
        // Clé piégée : refusée sans appel réseau.
        assert!(check_key("abc&x").is_err());
        assert!(check_key("").is_err());
    }
}
