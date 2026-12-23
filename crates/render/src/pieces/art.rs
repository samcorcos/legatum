//! The art the pieces are drawn from: the same files the web map loads. The painted miniatures and the far-zoom
//! class roundels (`app/src/assets/units`, `unitArt.ts`), the icon set and the faction glyphs (`assets/icons`,
//! `assets/heraldry/glyph-*`, `icons.ts`), and the two faces the banners are lettered in. Everything is decoded on
//! first use, on the painting threads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ab_glyph::FontVec;
use legatum_core::types::{Faction, UnitKind};
use tiny_skia::{Pixmap, Transform};

use super::ink::{Face, Faces, Ink};
use crate::files;
use crate::terrain::overlay::sfnt_from_woff;
use crate::terrain::sprite::Sprite;

type Lazy = (PathBuf, OnceLock<Option<Arc<Sprite>>>);

/// Icons drawn at a size in one ink, by name, ink and size.
type Tinted = HashMap<(String, u32, u32), Option<Arc<Sprite>>>;
/// Roundels painted in an ink at a size: (slug, ink, size).
type Roundels = HashMap<(String, u32, u32), Option<Arc<Sprite>>>;

pub struct PieceArt {
    /// `<slug>-256.png`, by slug.
    miniatures: HashMap<String, Lazy>,
    /// `<slug>-roundel.svg` sources, by slug.
    roundels: HashMap<String, PathBuf>,
    /// The icon set by name (`icons.ts`: `assets/icons/*.svg`, and every `heraldry/glyph-<faction>.svg` as both
    /// `glyph-<faction>` and `faction-<faction>`).
    icons: HashMap<String, PathBuf>,
    /// The aircraft and drone seen from above (`units/air/<slug>-plan.png`), for [`crate::effects`].
    pub plans: PathBuf,
    tinted: Mutex<Tinted>,
    roundel_cache: Mutex<Roundels>,
    /// The faces, when found (without them the pieces are drawn unlettered).
    pub faces: Option<Faces>,
}

fn svgs(dir: &Path) -> Vec<(String, PathBuf)> {
    files::list(dir)
        .into_iter()
        .filter_map(|(name, path)| Some((name.strip_suffix(".svg")?.to_string(), path)))
        .collect()
}

/// Render an SVG at `size` device px square.
fn rasterise(data: &[u8], size: u32) -> Option<Pixmap> {
    let tree = resvg::usvg::Tree::from_data(
        data,
        &resvg::usvg::Options::default(),
        &resvg::usvg::Resolvers::default(),
    )
    .ok()?;
    let mut pm = Pixmap::new(size, size)?;
    let t = tree.size();
    let k = Transform::from_scale(size as f32 / t.width(), size as f32 / t.height());
    resvg::render(&tree, k, &mut pm.as_mut());
    Some(pm)
}

impl PieceArt {
    /// Beside a `terrain/` folder: the checkout's `app/src/assets` (`<terrain>/../../src/assets`), else the app
    /// bundle's `<terrain>/units`, `<terrain>/icons` and `<terrain>/heraldry`, as `tools/release/app-dist.sh` lays
    /// them out. The faces: `<terrain>/fonts` (`app/public/terrain/fonts`, so the checkout and every build alike).
    pub fn locate(terrain: &Path) -> PieceArt {
        let base = assets(terrain);
        let mut miniatures = HashMap::new();
        let mut roundels = HashMap::new();
        for (name, path) in files::list(&base.join("units")) {
            if let Some(slug) = name.strip_suffix("-256.png") {
                miniatures.insert(slug.to_string(), (path, OnceLock::new()));
            } else if let Some(slug) = name.strip_suffix("-roundel.svg") {
                roundels.insert(slug.to_string(), path);
            }
        }
        let mut icons: HashMap<String, PathBuf> = svgs(&base.join("icons")).into_iter().collect();
        for (name, path) in svgs(&base.join("heraldry")) {
            if let Some(f) = name.strip_prefix("glyph-") {
                icons.insert(format!("faction-{f}"), path.clone());
                icons.insert(name, path);
            }
        }
        let find = |file: &str| -> Option<FontVec> {
            let bytes = files::read(&terrain.join("fonts").join(file)).ok()?;
            FontVec::try_from_vec(sfnt_from_woff(&bytes)?).ok()
        };
        let faces = (|| {
            Some(Faces {
                display: Face::new(find("cormorant-latin-700-normal.woff")?),
                sans: Face::new(find("libre-franklin-latin-700-normal.woff")?),
            })
        })();
        PieceArt {
            miniatures,
            roundels,
            icons,
            plans: base.join("units/air"),
            tinted: Mutex::new(HashMap::new()),
            roundel_cache: Mutex::new(HashMap::new()),
            faces,
        }
    }

    pub fn has_miniature(&self, slug: &str) -> bool {
        self.miniatures.contains_key(slug)
    }

    /// The 256 px painted miniature of a slug.
    pub fn miniature(&self, slug: &str) -> Option<Arc<Sprite>> {
        let (path, cell) = self.miniatures.get(slug)?;
        cell.get_or_init(|| {
            let img = files::image(path).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            Some(Arc::new(Sprite::from_straight(
                w as usize,
                h as usize,
                img.as_raw(),
            )))
        })
        .clone()
    }

    /// `tintedIcon(name, ink, px)`: the icon at `max(8, round(px))` device px, filled with one ink (`source-in`).
    pub fn tinted(&self, name: &str, ink: Ink, px: f64) -> Option<Arc<Sprite>> {
        let size = (px.round() as u32).max(8);
        let key = (name.to_string(), ink.key(), size);
        if let Some(v) = self.tinted.lock().expect("icons").get(&key) {
            return v.clone();
        }
        let made = self.icons.get(name).and_then(|path| {
            let pm = rasterise(&files::read(path).ok()?, size)?;
            let mut px = Vec::with_capacity(pm.data().len());
            for p in pm.data().as_chunks::<4>().0 {
                let a = (p[3] as f32 * ink.a).round() as u8;
                px.extend_from_slice(&[ink.rgb[0], ink.rgb[1], ink.rgb[2], a]);
            }
            Some(Arc::new(Sprite::from_straight(
                size as usize,
                size as usize,
                &px,
            )))
        });
        self.tinted.lock().expect("icons").insert(key, made.clone());
        made
    }

    /// `roundelImage`: a slug's class roundel with `currentColor` as `ink`, rendered at `size` device px.
    pub fn roundel(&self, slug: &str, ink: Ink, size: u32) -> Option<Arc<Sprite>> {
        let key = (slug.to_string(), ink.key(), size);
        if let Some(v) = self.roundel_cache.lock().expect("roundels").get(&key) {
            return v.clone();
        }
        let made = self.roundels.get(slug).and_then(|path| {
            let src = String::from_utf8(files::read(path).ok()?).ok()?;
            let hex = format!("#{:02x}{:02x}{:02x}", ink.rgb[0], ink.rgb[1], ink.rgb[2]);
            let pm = rasterise(src.replace("currentColor", &hex).as_bytes(), size)?;
            let mut img = crate::terrain::raster::Image::new(size as usize, size as usize);
            img.data.copy_from_slice(pm.data());
            Some(Arc::new(Sprite::from_image(img)))
        });
        self.roundel_cache
            .lock()
            .expect("roundels")
            .insert(key, made.clone());
        made
    }
}

/// `UNIT_ART`: the art slug of each unit kind (the retired Heir has none).
pub fn unit_art(kind: UnitKind) -> Option<&'static str> {
    use UnitKind as K;
    Some(match kind {
        K::Scout => "scout",
        K::Settler => "settler",
        K::Phalangite => "phalangite",
        K::CompositeArcher => "composite-archer",
        K::Cataphract => "cataphract",
        K::Arquebusier => "arquebusier",
        K::Cuirassier => "cuirassier",
        K::Spearman => "spearman",
        K::Pikeman => "pikeman",
        K::Musketman => "musketman",
        K::Rifleman => "rifleman",
        K::Infantry => "infantry",
        K::HunterKiller => "hunter-killer",
        K::Archer => "archer",
        K::Crossbowman => "crossbowman",
        K::FieldCannon => "field-cannon",
        K::Artillery => "artillery",
        K::CombatDrone => "drone-swarm",
        K::Horseman => "horseman",
        K::Knight => "knight",
        K::Cavalry => "cavalry",
        K::Tank => "tank",
        K::AutonomousArmour => "autonomous-armour",
        K::Fighter => "fighter",
        K::Bomber => "bomber",
        K::StealthFighter => "stealth-fighter",
        K::StealthBomber => "stealth-bomber",
        K::TrenchInfantry => "trench-infantry",
        K::Howitzer => "howitzer",
        K::EarlyTank => "landship",
        K::Biplane => "biplane",
        K::MechanisedInfantry => "mechanised-infantry",
        K::MainBattleTank => "main-battle-tank",
        K::RocketArtillery => "rocket-artillery",
        K::JetFighter => "jet-fighter",
        K::JetBomber => "jet-bomber",
        K::HeirToTheThrone => return None,
    })
}

/// `unitArtSlug`: a faction's own figure for its special unit (`FACTION_ART`), else the kind's.
pub fn unit_art_slug(kind: UnitKind, faction: Option<Faction>) -> Option<&'static str> {
    use Faction as F;
    use UnitKind as K;
    let special = match (faction, kind) {
        (Some(F::Sparta), K::Spearman) => Some("spartan-hoplite"),
        (Some(F::Mongols), K::Cataphract) => Some("keshig"),
        (Some(F::Byzantium), K::Pikeman) => Some("tagmatic-soldier"),
        (Some(F::Rome), K::Phalangite) => Some("legionary"),
        (Some(F::Aztecs), K::Spearman) => Some("eagle-warrior"),
        (Some(F::Egypt), K::Archer) => Some("chariot-archer"),
        (Some(F::Russia), K::Cavalry) => Some("cossack"),
        (Some(F::Celts), K::Phalangite) => Some("gaesatae"),
        (Some(F::Athens), K::CompositeArcher) => Some("peltast"),
        (Some(F::India), K::Knight) => Some("war-elephant"),
        (Some(F::Switzerland), K::Pikeman) => Some("reislaufer"),
        (Some(F::Germany), K::Tank) => Some("panzer"),
        (Some(F::Inca), K::Archer) => Some("warakaq"),
        _ => None,
    };
    special.or_else(|| unit_art(kind))
}

/// `unitIconName`: the engraved glyph of a unit (`FACTION_UNIT_ICON` for faction pieces).
pub fn unit_icon(kind: UnitKind, faction: Option<Faction>) -> String {
    use Faction as F;
    use UnitKind as K;
    let special = match (faction, kind) {
        (Some(F::Byzantium), K::Pikeman) => Some("unit-tagmatic"),
        (Some(F::Rome), K::Phalangite) => Some("unit-legionary"),
        (Some(F::Mongols), K::Cataphract) => Some("unit-keshig"),
        (Some(F::Sparta), K::Spearman) => Some("unit-spartanhoplite"),
        (Some(F::Aztecs), K::Spearman) => Some("unit-eaglewarrior"),
        (Some(F::Egypt), K::Archer) => Some("unit-chariot-archer"),
        (Some(F::Celts), K::Phalangite) => Some("unit-gaesatae"),
        (Some(F::Athens), K::CompositeArcher) => Some("unit-peltast"),
        (Some(F::India), K::Knight) => Some("unit-warelephant"),
        (Some(F::Switzerland), K::Pikeman) => Some("unit-reislaufer"),
        (Some(F::Germany), K::Tank) => Some("unit-panzer"),
        (Some(F::Inca), K::Archer) => Some("unit-archer"),
        _ => None,
    };
    special
        .map(str::to_string)
        .unwrap_or_else(|| format!("unit-{}", format!("{kind:?}").to_lowercase()))
}

/// A faction's name as the art files spell it (`athens`, `switzerland`).
pub fn faction_slug(f: Faction) -> String {
    format!("{f:?}").to_lowercase()
}

/// The art folder beside a `terrain/` folder: the checkout's `app/src/assets`, else the app's own `terrain/`
/// (see [`PieceArt::locate`]).
fn assets(terrain: &Path) -> PathBuf {
    let repo = terrain.join("../../src/assets");
    if files::is_dir(&repo.join("units")) {
        repo
    } else {
        terrain.to_path_buf()
    }
}

/// An icon of the web's set by its web name (`icons.ts`: "yield-food", "mark-heal", "faction-rome") at `px` device
/// pixels square, for the native screens to tint: white, its shape in the alpha, premultiplied, so all four bytes of a
/// pixel are its alpha. None when there is no such icon. It reads one file and touches no shared state, so any thread
/// may call it. `terrain` as for [`PieceArt::locate`].
pub fn icon_rgba(terrain: &Path, name: &str, px: u32) -> Option<Vec<u8>> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if !name.bytes().all(plain) {
        return None;
    }
    let base = assets(terrain);
    let glyph = name
        .strip_prefix("faction-")
        .or_else(|| name.strip_prefix("glyph-"))
        .and_then(|f| files::read(&base.join(format!("heraldry/glyph-{f}.svg"))).ok());
    let svg = match glyph {
        Some(svg) => svg,
        None => files::read(&base.join(format!("icons/{name}.svg"))).ok()?,
    };
    let pm = rasterise(&svg, px.clamp(1, 1024))?;
    Some(
        pm.data()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[3]; 4])
            .collect(),
    )
}

/// A faction's seal (`heraldry/glyph-<faction>.svg`, the web's `faction-<faction>` icon) as a PNG of
/// `px` device pixels square: white, its shape in the alpha, for the native screens to tint (the
/// advisor's tip line). `terrain` as for [`PieceArt::locate`].
pub fn seal_png(terrain: &Path, faction: Faction, px: u32) -> Option<Vec<u8>> {
    let art = PieceArt::locate(terrain);
    let path = art
        .icons
        .get(&format!("faction-{}", faction_slug(faction)))?;
    let pm = rasterise(&std::fs::read(path).ok()?, px.max(8))?;
    let mut rgba = Vec::with_capacity(pm.data().len());
    for p in pm.data().as_chunks::<4>().0 {
        rgba.extend_from_slice(&[255, 255, 255, p[3]]);
    }
    let img = image::RgbaImage::from_raw(pm.width(), pm.height(), rgba)?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
