//! Images des éléments : jaquette (2:3), icône (carrée), fond (16:9).
//!
//! - Recherche sans compte : cache local des launchers, boutique Steam
//!   (images d'un jeu, recherche par nom), icône de l'exécutable.
//! - Téléchargement limité (https, taille, délai) et décodage borné : une image
//!   venue du web n'est jamais crue sur parole.
//! - Recadrage : rectangle choisi dans l'original (mode « remplir ») ou image
//!   entière sur un fond flou (mode « ajuster »). L'original est conservé.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageReader, Limits, RgbaImage};

use crate::integrations::{ImageRef, ImageSources};
use crate::{Error, Result};

/// Taille maximale d'une image téléchargée ou lue.
const MAX_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Cover,
    Icon,
    Background,
    Logo,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Cover, Kind::Icon, Kind::Background, Kind::Logo];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Cover => "cover",
            Kind::Icon => "icon",
            Kind::Background => "background",
            Kind::Logo => "logo",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Taille enregistrée (largeur, hauteur).
    pub fn size(self) -> (u32, u32) {
        match self {
            Kind::Cover => (600, 900),
            Kind::Icon => (256, 256),
            Kind::Background => (1920, 1080),
            Kind::Logo => (800, 310),
        }
    }

    /// Largeur / hauteur.
    pub fn aspect(self) -> f32 {
        let (w, h) = self.size();
        w as f32 / h as f32
    }

    /// Mots ajoutés à une recherche web (« Hollow Knight cover »).
    pub fn search_words(self) -> &'static str {
        match self {
            Kind::Cover => "cover",
            Kind::Icon => "icon png",
            Kind::Background => "wallpaper",
            Kind::Logo => "logo png",
        }
    }
}

/// Recadrage : rectangle dans l'image d'origine, en fractions (0 à 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Crop {
    /// Plus grand rectangle au bon format, centré.
    pub fn centered(img_w: u32, img_h: u32, kind: Kind) -> Self {
        let ratio = img_w as f32 / img_h.max(1) as f32;
        let target = kind.aspect();
        if ratio > target {
            let w = target / ratio;
            Crop {
                x: (1.0 - w) / 2.0,
                y: 0.0,
                w,
                h: 1.0,
            }
        } else {
            let h = ratio / target;
            Crop {
                x: 0.0,
                y: (1.0 - h) / 2.0,
                w: 1.0,
                h,
            }
        }
    }

    fn clamped(self) -> Self {
        let w = self.w.clamp(0.01, 1.0);
        let h = self.h.clamp(0.01, 1.0);
        Crop {
            x: self.x.clamp(0.0, 1.0 - w),
            y: self.y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Le rectangle choisi remplit le cadre.
    Fill,
    /// L'image entière, centrée, sur une version floue d'elle-même.
    FitBlur,
}

/// Décode une image en bornant sa taille (fichier piégé, image géante).
pub fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?)
}

/// Lit une image sur le disque.
pub fn load_file(path: &Path) -> Result<(Vec<u8>, DynamicImage)> {
    // Exécutable Windows : son icône.
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        let ico = crate::exeinfo::icon_ico(path)
            .ok_or_else(|| Error::Image("pas d'icône dans ce programme".into()))?;
        let img = decode(&ico)?;
        return Ok((ico, img));
    }
    if std::fs::metadata(path)?.len() > MAX_BYTES {
        return Err(Error::Image("fichier trop gros".into()));
    }
    let bytes = std::fs::read(path)?;
    let img = decode(&bytes)?;
    Ok((bytes, img))
}

/// Télécharge une image (https uniquement, 25 Mo au plus).
pub fn download(url: &str) -> Result<(Vec<u8>, DynamicImage)> {
    if !url.starts_with("https://") {
        return Err(Error::Image("adresse non sécurisée (https requis)".into()));
    }
    let mut resp = crate::update::agent()
        .get(url)
        .header("Accept", "image/*")
        .call()?;
    let mut bytes = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Error::Image("image trop grosse".into()));
    }
    let img = decode(&bytes)?;
    Ok((bytes, img))
}

/// Charge une image d'une source (fichier local ou web).
pub fn fetch(r: &ImageRef) -> Result<(Vec<u8>, DynamicImage)> {
    match r {
        ImageRef::File(p) => load_file(p),
        ImageRef::Url(u) => download(u),
    }
}

/// Produit l'image finale au format du type.
/// Halo d'un logo, pour qu'il reste lisible sur n'importe quel fond : la forme
/// du logo, floutée et agrandie de `pad` pixels de chaque côté, claire pour un
/// logo sombre et sombre pour un logo clair. Renvoie aussi la luminosité
/// moyenne du logo (0 noir … 1 blanc), pixels transparents ignorés.
pub fn logo_halo(img: &RgbaImage, pad: u32) -> (RgbaImage, f32) {
    let (mut sum, mut weight) = (0.0f64, 0.0f64);
    for p in img.pixels() {
        let a = f64::from(p[3]) / 255.0;
        if a < 0.1 {
            continue;
        }
        let l = (0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
            / 255.0;
        sum += l * a;
        weight += a;
    }
    let luma = if weight > 0.0 {
        (sum / weight) as f32
    } else {
        0.5
    };
    let shade = if luma < 0.5 { 255 } else { 0 };

    let mut mask = image::GrayImage::new(img.width() + 2 * pad, img.height() + 2 * pad);
    for (x, y, p) in img.enumerate_pixels() {
        mask.put_pixel(x + pad, y + pad, image::Luma([p[3]]));
    }
    let blurred = image::imageops::blur(&mask, (pad as f32 / 2.0).max(1.0));
    let mut out = RgbaImage::new(mask.width(), mask.height());
    for (x, y, m) in blurred.enumerate_pixels() {
        // Renforcé puis plafonné : un halo doux mais visible derrière les traits fins.
        let a = (f32::from(m[0]) * 1.8).min(255.0) * 0.5;
        out.put_pixel(x, y, image::Rgba([shade, shade, shade, a as u8]));
    }
    (out, luma)
}

pub fn render(img: &DynamicImage, kind: Kind, mode: Mode, crop: Crop) -> RgbaImage {
    let (tw, th) = kind.size();
    // Logo : jamais recadré, juste réduit pour tenir dans le cadre (transparence gardée).
    if kind == Kind::Logo {
        return if img.width() > tw || img.height() > th {
            img.resize(tw, th, FilterType::Lanczos3).to_rgba8()
        } else {
            img.to_rgba8()
        };
    }
    let (w, h) = img.dimensions();
    match mode {
        Mode::Fill => {
            let c = crop.clamped();
            let x = (c.x * w as f32).round() as u32;
            let y = (c.y * h as f32).round() as u32;
            let cw = ((c.w * w as f32).round() as u32).clamp(1, w - x.min(w - 1));
            let ch = ((c.h * h as f32).round() as u32).clamp(1, h - y.min(h - 1));
            img.crop_imm(x, y, cw, ch)
                .resize_exact(tw, th, FilterType::Lanczos3)
                .to_rgba8()
        }
        Mode::FitBlur => {
            // Fond : l'image remplie, réduite, floutée et assombrie.
            let small = img
                .resize_to_fill(tw / 8, th / 8, FilterType::Triangle)
                .blur(6.0)
                .brighten(-40);
            let mut canvas = small.resize_exact(tw, th, FilterType::Triangle).to_rgba8();
            let fg = img.resize(tw, th, FilterType::Lanczos3).to_rgba8();
            let ox = (tw - fg.width()) / 2;
            let oy = (th - fg.height()) / 2;
            image::imageops::overlay(&mut canvas, &fg, ox as i64, oy as i64);
            canvas
        }
    }
}

/// Enregistre l'image finale ; renvoie son chemin. Les anciennes versions de
/// la même image sont supprimées (nom horodaté : l'interface recharge bien).
pub fn save(dir: &Path, item_id: i64, kind: Kind, img: &RgbaImage) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let prefix = format!("{item_id}-{}-", kind.as_str());
    remove_with_prefix(dir, &prefix);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = if kind.transparent() {
        let p = dir.join(format!("{prefix}{stamp}.png"));
        img.save_with_format(&p, image::ImageFormat::Png)?;
        p
    } else {
        let p = dir.join(format!("{prefix}{stamp}.jpg"));
        DynamicImage::ImageRgba8(img.clone())
            .to_rgb8()
            .save_with_format(&p, image::ImageFormat::Jpeg)?;
        p
    };
    Ok(path)
}

impl Kind {
    /// Garde la transparence (PNG) : icônes et logos.
    pub fn transparent(self) -> bool {
        matches!(self, Kind::Icon | Kind::Logo)
    }

    /// Taille des vignettes affichées : assez pour l'écran, bien moins lourd
    /// que l'image enregistrée (une jaquette 600×900 décodée pèse 2 Mo ; sa
    /// vignette 240×360, 340 Ko).
    pub fn thumb_size(self) -> (u32, u32) {
        match self {
            Kind::Cover => (240, 360),
            Kind::Icon => (64, 64),
            Kind::Background => (960, 540),
            Kind::Logo => (400, 155),
        }
    }
}

/// Emplacement de la vignette d'une image (dépend du chemin, de la taille et
/// de la date du fichier : une image remplacée a une nouvelle vignette).
pub fn thumb_path(dir: &Path, src: &Path, kind: Kind) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let meta = std::fs::metadata(src).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    src.hash(&mut h);
    meta.len().hash(&mut h);
    meta.modified().ok().hash(&mut h);
    kind.as_str().hash(&mut h);
    let ext = if kind.transparent() { "png" } else { "jpg" };
    Some(
        dir.join("vignettes")
            .join(format!("{:016x}.{ext}", h.finish())),
    )
}

/// Crée la vignette si besoin ; renvoie son chemin.
pub fn ensure_thumb(dir: &Path, src: &Path, kind: Kind) -> Result<PathBuf> {
    let out = thumb_path(dir, src, kind).ok_or_else(|| Error::Image("image absente".into()))?;
    if out.is_file() {
        return Ok(out);
    }
    let (_, img) = load_file(src)?;
    let (w, h) = kind.thumb_size();
    let small = img.thumbnail(w, h);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Écriture dans un fichier temporaire puis renommage : jamais de vignette à moitié écrite.
    let tmp = out.with_extension("tmp");
    if kind.transparent() {
        small
            .to_rgba8()
            .save_with_format(&tmp, image::ImageFormat::Png)?;
    } else {
        small
            .to_rgb8()
            .save_with_format(&tmp, image::ImageFormat::Jpeg)?;
    }
    std::fs::rename(&tmp, &out)?;
    Ok(out)
}

/// Supprime les vignettes qui ne correspondent plus à aucune image.
pub fn prune_thumbs(dir: &Path, keep: &std::collections::HashSet<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir.join("vignettes")) {
        for e in rd.flatten() {
            if !keep.contains(&e.path()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Conserve l'original choisi (pour recadrer à nouveau plus tard).
pub fn save_original(dir: &Path, item_id: i64, kind: Kind, bytes: &[u8]) -> Result<PathBuf> {
    let dir = dir.join("originaux");
    std::fs::create_dir_all(&dir)?;
    let p = dir.join(format!("{item_id}-{}", kind.as_str()));
    std::fs::write(&p, bytes)?;
    Ok(p)
}

/// Supprime les images d'un élément retiré.
pub fn remove_item_files(dir: &Path, item_id: i64) {
    remove_with_prefix(dir, &format!("{item_id}-"));
    remove_with_prefix(&dir.join("originaux"), &format!("{item_id}-"));
}

fn remove_with_prefix(dir: &Path, prefix: &str) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with(prefix) && e.path().is_file() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Boutique Steam (publique, sans clé)
// ---------------------------------------------------------------------------

const STORE_ASSETS: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
const CDN: &str = "https://cdn.cloudflare.steamstatic.com/";

fn get_json(url: &str) -> Result<serde_json::Value> {
    let mut resp = crate::update::agent()
        .get(url)
        .header("Accept", "application/json")
        .call()?;
    let mut text = String::new();
    resp.body_mut()
        .as_reader()
        .take(4 * 1024 * 1024)
        .read_to_string(&mut text)?;
    Ok(serde_json::from_str(&text)?)
}

/// Encode un texte pour une adresse (RFC 3986, caractères non réservés gardés).
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Adresses des images d'un jeu de la boutique Steam, à partir de la réponse
/// de `IStoreBrowseService/GetItems` (noms de fichiers éventuellement hachés).
pub fn steam_assets_from_json(appid: u32, v: &serde_json::Value) -> ImageSources {
    let mut out = ImageSources::default();
    let assets = &v["response"]["store_items"][0]["assets"];
    let fmt = assets["asset_url_format"].as_str();
    let url = |key: &str| -> Option<String> {
        let file = assets[key].as_str()?;
        let fmt = fmt?;
        // Seuls des noms de fichiers simples sont acceptés dans l'adresse.
        if file.contains("..") || file.contains("://") {
            return None;
        }
        Some(format!(
            "{STORE_ASSETS}{}",
            fmt.replace("${FILENAME}", file)
        ))
    };
    for k in ["library_capsule_2x", "library_capsule"] {
        out.cover.extend(url(k).map(ImageRef::Url));
    }
    out.background
        .extend(url("library_hero").map(ImageRef::Url));
    out.background
        .extend(url("page_background").map(ImageRef::Url));
    out.logo.extend(url("library_logo").map(ImageRef::Url));
    if let Some(hash) = assets["community_icon"].as_str()
        && hash.chars().all(|c| c.is_ascii_hexdigit())
    {
        out.icon.push(ImageRef::Url(format!(
            "{CDN}steamcommunity/public/images/apps/{appid}/{hash}.jpg"
        )));
    }
    out
}

/// Images d'un jeu Steam : boutique, puis anciennes adresses fixes en secours.
pub fn steam_store_images(appid: u32) -> ImageSources {
    let input = format!(
        r#"{{"ids":[{{"appid":{appid}}}],"context":{{"language":"french","country_code":"FR"}},"data_request":{{"include_assets":true}}}}"#
    );
    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        url_encode(&input)
    );
    let mut out = match get_json(&url) {
        Ok(v) => steam_assets_from_json(appid, &v),
        Err(e) => {
            log::info!("boutique Steam injoignable pour {appid} : {e}");
            ImageSources::default()
        }
    };
    for f in ["library_600x900_2x.jpg", "library_600x900.jpg"] {
        out.cover
            .push(ImageRef::Url(format!("{CDN}steam/apps/{appid}/{f}")));
    }
    out.background.push(ImageRef::Url(format!(
        "{CDN}steam/apps/{appid}/library_hero.jpg"
    )));
    out.logo
        .push(ImageRef::Url(format!("{CDN}steam/apps/{appid}/logo.png")));
    out
}

/// Images d'un jeu de la boutique Microsoft (catalogue public, sans clé) :
/// affiche (jaquette), « BoxArt » (icône), « SuperHeroArt » (fond).
pub fn msstore_images(store_id: &str) -> ImageSources {
    let id: String = store_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let url = format!(
        "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={id}&market=FR&languages=fr-fr"
    );
    match get_json(&url) {
        Ok(v) => msstore_from_json(&v),
        Err(e) => {
            log::info!("boutique Microsoft injoignable pour {id} : {e}");
            ImageSources::default()
        }
    }
}

pub fn msstore_from_json(v: &serde_json::Value) -> ImageSources {
    let mut out = ImageSources::default();
    let images = v["Products"][0]["LocalizedProperties"][0]["Images"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let find = |purpose: &str| -> Option<String> {
        images.iter().find_map(|i| {
            (i["ImagePurpose"].as_str() == Some(purpose))
                .then(|| i["Uri"].as_str())
                .flatten()
                .map(|u| {
                    if u.starts_with("//") {
                        format!("https:{u}")
                    } else {
                        u.to_string()
                    }
                })
                .filter(|u| u.starts_with("https://"))
        })
    };
    out.cover.extend(find("Poster").map(ImageRef::Url));
    out.icon
        .extend(find("BoxArt").or_else(|| find("Logo")).map(ImageRef::Url));
    out.background.extend(
        find("SuperHeroArt")
            .or_else(|| find("TitledHeroArt"))
            .map(ImageRef::Url),
    );
    out
}

/// Recherche par nom dans la boutique Steam : (appid, nom).
pub fn steam_search(term: &str) -> Result<Vec<(u32, String)>> {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=french&cc=FR",
        url_encode(term)
    );
    Ok(parse_search(&get_json(&url)?))
}

pub fn parse_search(v: &serde_json::Value) -> Vec<(u32, String)> {
    v["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| {
                    let id = i["id"].as_u64().and_then(|id| u32::try_from(id).ok())?;
                    Some((id, i["name"].as_str()?.to_string()))
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

/// Deux titres désignent-ils le même jeu ? (casse, ponctuation, ™ ignorés)
pub fn same_title(a: &str, b: &str) -> bool {
    let n = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (a, b) = (n(a), n(b));
    !a.is_empty() && a == b
}

/// Délai par requête d'image (utilisé par l'appelant pour borner une recherche).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[cfg(test)]
mod tests {

    #[test]
    fn halo_des_logos() {
        // Logo bleu nuit sur fond transparent : halo clair autour.
        let mut logo = RgbaImage::new(40, 20);
        for x in 10..30 {
            for y in 5..15 {
                logo.put_pixel(x, y, image::Rgba([20, 30, 70, 255]));
            }
        }
        let (halo, luma) = logo_halo(&logo, 8);
        assert!(luma < 0.2, "{luma}");
        assert_eq!(halo.dimensions(), (56, 36));
        let centre = halo.get_pixel(28, 18);
        assert_eq!(&centre.0[..3], &[255, 255, 255]);
        assert!(centre[3] > 100);
        assert_eq!(halo.get_pixel(0, 0)[3], 0);
        // Logo blanc : halo sombre.
        let blanc = RgbaImage::from_pixel(10, 10, image::Rgba([250, 250, 250, 255]));
        let (halo, luma) = logo_halo(&blanc, 4);
        assert!(luma > 0.9);
        assert_eq!(halo.get_pixel(9, 9)[0], 0);
    }

    use super::*;
    use image::{Rgba, RgbaImage};

    fn sample(w: u32, h: u32) -> DynamicImage {
        let mut img = RgbaImage::new(w, h);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = if x < w / 2 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            };
        }
        DynamicImage::ImageRgba8(img)
    }

    #[test]
    fn recadrage_centre() {
        let c = Crop::centered(1920, 1080, Kind::Cover);
        assert!((c.h - 1.0).abs() < 1e-6);
        assert!((c.w * 1920.0 / 1080.0 - 2.0 / 3.0).abs() < 1e-3);
        let c = Crop::centered(100, 1000, Kind::Icon);
        assert!((c.w - 1.0).abs() < 1e-6 && (c.h - 0.1).abs() < 1e-6);
    }

    #[test]
    fn rendu_aux_bonnes_tailles() {
        let img = sample(800, 400);
        let fill = render(
            &img,
            Kind::Cover,
            Mode::Fill,
            Crop::centered(800, 400, Kind::Cover),
        );
        assert_eq!(fill.dimensions(), (600, 900));
        let fit = render(
            &img,
            Kind::Cover,
            Mode::FitBlur,
            Crop::centered(800, 400, Kind::Cover),
        );
        assert_eq!(fit.dimensions(), (600, 900));
        // Rectangle à gauche : que du rouge.
        let left = render(
            &img,
            Kind::Icon,
            Mode::Fill,
            Crop {
                x: 0.0,
                y: 0.0,
                w: 0.25,
                h: 0.5,
            },
        );
        assert_eq!(left.get_pixel(128, 128).0[0], 255);
        // Valeurs absurdes : bornées, pas de panique.
        let _ = render(
            &img,
            Kind::Icon,
            Mode::Fill,
            Crop {
                x: 5.0,
                y: -3.0,
                w: 9.0,
                h: 0.0,
            },
        );
    }

    #[test]
    fn enregistrement_et_remplacement() {
        let t = tempfile::tempdir().unwrap();
        let img = render(
            &sample(300, 300),
            Kind::Icon,
            Mode::Fill,
            Crop::centered(300, 300, Kind::Icon),
        );
        let a = save(t.path(), 7, Kind::Icon, &img).unwrap();
        std::thread::sleep(Duration::from_millis(3));
        let b = save(t.path(), 7, Kind::Icon, &img).unwrap();
        assert!(!a.exists() && b.exists());
        let c = save(
            t.path(),
            7,
            Kind::Cover,
            &render(
                &sample(10, 10),
                Kind::Cover,
                Mode::FitBlur,
                Crop::centered(10, 10, Kind::Cover),
            ),
        )
        .unwrap();
        assert!(c.extension().unwrap() == "jpg");
        let (_, back) = load_file(&b).unwrap();
        assert_eq!(back.dimensions(), (256, 256));
        remove_item_files(t.path(), 7);
        assert!(!b.exists() && !c.exists());
    }

    #[test]
    fn vignettes() {
        let t = tempfile::tempdir().unwrap();
        let src = save(
            t.path(),
            1,
            Kind::Cover,
            &render(
                &sample(800, 1200),
                Kind::Cover,
                Mode::Fill,
                Crop::centered(800, 1200, Kind::Cover),
            ),
        )
        .unwrap();
        let th = ensure_thumb(t.path(), &src, Kind::Cover).unwrap();
        let (_, img) = load_file(&th).unwrap();
        assert_eq!(img.dimensions(), (240, 360));
        // Deuxième appel : même fichier, pas recréé.
        assert_eq!(ensure_thumb(t.path(), &src, Kind::Cover).unwrap(), th);
        prune_thumbs(t.path(), &std::collections::HashSet::new());
        assert!(!th.exists());
    }

    #[test]
    fn images_piegees() {
        assert!(decode(b"pas une image").is_err());
        assert!(download("http://exemple.org/a.png").is_err());
    }

    #[test]
    fn boutique_steam() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"response":{"store_items":[{"appid":367520,"assets":{
                "asset_url_format":"steam/apps/367520/${FILENAME}?t=1",
                "library_capsule":"library_600x900.jpg",
                "library_capsule_2x":"abc/library_600x900_2x.jpg",
                "library_hero":"library_hero.jpg",
                "community_icon":"0d8c4d6cbc05ee1d24c4f7b9c6c5ba7b56ff22fc"}}]}}"#,
        )
        .unwrap();
        let s = steam_assets_from_json(367520, &v);
        assert_eq!(
            s.cover[0],
            ImageRef::Url(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/367520/abc/library_600x900_2x.jpg?t=1".into()
            )
        );
        assert_eq!(s.cover.len(), 2);
        assert_eq!(s.icon.len(), 1);
        let search: serde_json::Value = serde_json::from_str(
            r#"{"total":2,"items":[{"type":"app","name":"Hollow Knight","id":367520},{"name":"x"}]}"#,
        )
        .unwrap();
        assert_eq!(
            parse_search(&search),
            vec![(367520, "Hollow Knight".into())]
        );
        assert!(same_title("Hollow Knight™", "hollow knight"));
        assert!(!same_title("Hollow Knight", "Hollow Knight: Silksong"));
        assert_eq!(url_encode("a b&c"), "a+b%26c");
        let ms: serde_json::Value = serde_json::from_str(
            r#"{"Products":[{"LocalizedProperties":[{"Images":[
              {"ImagePurpose":"Poster","Uri":"//store-images.s-microsoft.com/p.jpg"},
              {"ImagePurpose":"SuperHeroArt","Uri":"https://store-images.s-microsoft.com/h.jpg"}]}]}]}"#,
        )
        .unwrap();
        let m = msstore_from_json(&ms);
        assert_eq!(
            m.cover,
            vec![ImageRef::Url(
                "https://store-images.s-microsoft.com/p.jpg".into()
            )]
        );
        assert_eq!(m.background.len(), 1);
    }
}
