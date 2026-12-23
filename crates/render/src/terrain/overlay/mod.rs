//! The web map's static layers over the land, painted into the same chunks after the land painter: a port of the part
//! of `app/src/map/render.ts` `draw` between the terrain cache and the units, in its order:
//!
//! 1. natural wonders (`wonderArt.ts` `drawWonderArt`), behind any town beside them;
//! 2. improvement paintings (`improvementArt.ts` `drawImprovements`), stepping aside for city banners and towns, then
//!    the visible towns beside an improvement stamped over them again;
//! 3. roads (`roadArt.ts`), behind the towns they reach and under every built wonder, site and medallion;
//! 4. built wonders (`landmarks.ts` `drawLandmarks`), behind any town beside them, their spots chosen against every
//!    banner and town at the reference zoom (`referenceBannerCovers`);
//! 5. wonder sites under construction (`constructionFx.ts` `drawConstructionSites`, the stage paintings);
//! 6. known resources (`resourceIcons.ts` `drawResourceIcons`): medallions beside banners and towns, dots zoomed out;
//! 7. sea, range and region names (`labels.ts`, `sprites.ts` `drawLabel`), zoomed out clear of the seals and their
//!    names;
//! 8. ruins and barbarian camps (`mapFeatures.ts` art, placed as `draw` places them).
//!
//! These change only with the view, so they are painted once per chunk like the land. Each layer is drawn at the
//! chunk level's zoom, the way the web draws it at the camera's: the web sizes some of them in screen pixels (road
//! widths, the far-zoom marks, medallions, names, and the banners things keep clear of), so a chunk shows them at its
//! level's size, at most a level step (about 1.4x) from the web's at the same camera. The banners' covers are
//! `cityBanners`' at the level's zoom, every city placed (the web places those near the screen); they depend on the
//! zoom alone. Not drawn: wonders' name labels (Georgia, which the app does not ship), the seals of works left
//! unpainted, the Yam Relay Station's rhumb lines, badge and Sakoku's palisade, Egypt's Royal Tomb (its stages and
//! finished painting), yields and every lens. Payoff-moment reveals and animations stay with the web.

mod improvements;
mod labels;
mod landmarks;
mod resources;
mod roads;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use legatum_core::hex::Hex;
use legatum_core::resources::Resource;
use legatum_core::types::{
    BuildingKind, Faction, ImprovementKind, ProductionItem, TechId, Terrain,
};
use legatum_core::view::{CityView, PlayerView};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::sprite::{Canvas, Sprite};
use super::towns;
use super::{CHUNK, Ctx, TerrainPainter};
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index};
use crate::pieces::layout;

pub use labels::Fonts;
pub(crate) use labels::sfnt_from_woff;

/// Icons tinted ink, by name and device size.
type Tinted = HashMap<(String, u32), Option<Arc<Sprite>>>;

/// A file, and its sprite once decoded (None when it will not decode).
type Lazy = (PathBuf, OnceLock<Option<Arc<Sprite>>>);

/// Every `*.png` in a folder, decoded on first use.
#[derive(Default)]
pub struct Files {
    files: HashMap<String, Lazy>,
}

impl Files {
    fn dir(dir: &Path, keep: impl Fn(&str) -> bool) -> Files {
        let mut files = HashMap::new();
        for (name, path) in crate::files::list(dir) {
            if let Some(stem) = name.strip_suffix(".png")
                && keep(stem)
            {
                files.insert(stem.to_string(), (path, OnceLock::new()));
            }
        }
        Files { files }
    }

    pub fn has(&self, key: &str) -> bool {
        self.files.contains_key(key)
    }

    pub fn get(&self, key: &str) -> Option<Arc<Sprite>> {
        let (path, cell) = self.files.get(key)?;
        cell.get_or_init(|| {
            let img = crate::files::image(path).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            Some(Arc::new(Sprite::from_straight(
                w as usize,
                h as usize,
                img.as_raw(),
            )))
        })
        .clone()
    }
}

/// The art of the static layers: the same files the web map loads (`app/src/assets/{improvements,map-features,
/// landmarks,unlocks,construction}` and `app/public/wonders`), each decoded on first use.
pub struct OverlayArt {
    improvements: Files,
    features: Files,
    landmarks: Files,
    unlocks: Files,
    construction: Files,
    wonders: Files,
    /// The resource medallions (`assets/resources`).
    resources: resources::ResourceArt,
    /// The icon set's building icons (`assets/icons/building-*.svg`), for the far-zoom seals.
    icons: HashMap<String, PathBuf>,
    /// Icons tinted ink, by name and device size.
    tinted: Mutex<Tinted>,
    /// Improvement paintings with their rim feathered (`getFeatheredSprite`), built once.
    feathered: Mutex<HashMap<String, Option<Arc<Sprite>>>>,
    /// The faces the names are lettered in, when found.
    pub fonts: Option<Fonts>,
    world_scale: serde_json::Value,
}

impl OverlayArt {
    /// Beside a `terrain/` folder: the Vite-imported art in `<terrain>/../../src/assets` (a checkout), else in
    /// `<terrain>/<folder>` (an app bundle, as `tools/release/app-dist.sh` lays it out); the natural wonders in
    /// `<terrain>/../wonders`.
    pub fn locate(terrain: &Path) -> OverlayArt {
        let repo = terrain.join("../../src/assets");
        let base = if crate::files::is_dir(&repo.join("improvements")) {
            repo
        } else {
            terrain.to_path_buf()
        };
        let all = |_: &str| true;
        OverlayArt {
            improvements: Files::dir(&base.join("improvements"), all),
            features: Files::dir(&base.join("map-features"), all),
            landmarks: Files::dir(&base.join("landmarks"), all),
            unlocks: Files::dir(&base.join("unlocks"), |s| s.starts_with("building-")),
            construction: Files::dir(&base.join("construction"), |s| s.starts_with("building-")),
            wonders: Files::dir(&terrain.join("../wonders"), |s| s.contains("-b-")),
            resources: resources::ResourceArt::new(Files::dir(&base.join("resources"), all)),
            icons: crate::files::list(&base.join("icons"))
                .into_iter()
                .filter_map(|(name, path)| {
                    let stem = name.strip_suffix(".svg")?;
                    stem.starts_with("building-")
                        .then(|| (stem.to_string(), path))
                })
                .collect(),
            tinted: Mutex::new(HashMap::new()),
            feathered: Mutex::new(HashMap::new()),
            fonts: Fonts::locate(terrain),
            world_scale: serde_json::from_str(include_str!(
                "../../../../../app/src/map/worldScale.json"
            ))
            .expect("worldScale.json"),
        }
    }

    /// `improvementWorldScale`.
    fn improvement_scale(&self, stem: &str) -> f64 {
        self.world_scale["improvements"][stem]["drawScale"]
            .as_f64()
            .unwrap_or(1.0)
    }

    /// `landmarkWorldScale` of a slug.
    fn landmark_scale(&self, slug: &str) -> f64 {
        let ws = &self.world_scale;
        let s = ws["landmarks"][slug]["drawScale"]
            .as_f64()
            .unwrap_or(ws["defaultLandmarkScale"].as_f64().unwrap_or(0.55));
        s.max(ws["minimumPaintingSpan"].as_f64().unwrap_or(0.55))
    }

    /// `tintedIcon(name, ink, px)`: the icon drawn at `max(8, round(px))` px square, as an ink silhouette.
    fn tinted(&self, name: &str, px: f64) -> Option<Arc<Sprite>> {
        let size = (px.round() as u32).max(8);
        let key = (name.to_string(), size);
        if let Some(v) = self.tinted.lock().expect("icons").get(&key) {
            return v.clone();
        }
        let made = self.icons.get(name).and_then(|path| {
            let data = crate::files::read(path).ok()?;
            let tree = resvg::usvg::Tree::from_data(
                &data,
                &resvg::usvg::Options::default(),
                &resvg::usvg::Resolvers::default(),
            )
            .ok()?;
            let mut pm = Pixmap::new(size, size)?;
            let t = tree.size();
            let k = Transform::from_scale(size as f32 / t.width(), size as f32 / t.height());
            resvg::render(&tree, k, &mut pm.as_mut());
            let ink = [0x2b, 0x24, 0x19];
            let mut px = Vec::with_capacity(pm.data().len());
            for p in pm.data().as_chunks::<4>().0 {
                px.extend_from_slice(&[ink[0], ink[1], ink[2], p[3]]);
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

    /// `landmarkImage`: the map-graded painting, else the unlock painting (256, else 128, else 64).
    fn landmark(&self, slug: &str) -> Option<Arc<Sprite>> {
        let graded = format!("{slug}-256");
        if self.landmarks.has(&graded) {
            return self.landmarks.get(&graded);
        }
        [256, 128, 64]
            .iter()
            .map(|s| format!("{slug}-{s}"))
            .find(|k| self.unlocks.has(k))
            .and_then(|k| self.unlocks.get(&k))
    }
}

/// `buildingArtSlug` for a work on the map (no faction replaces a great work's painting).
fn building_slug(b: BuildingKind) -> String {
    format!("building-{}", format!("{b:?}").to_lowercase())
}

/// `WONDER_INFO[wonder].slug`.
fn wonder_slug(w: legatum_core::wonders::Wonder) -> &'static str {
    use legatum_core::wonders::Wonder as W;
    match w {
        W::MountFuji => "mount-fuji",
        W::VictoriaFalls => "victoria-falls",
        W::GrandCanyon => "grand-canyon",
        W::GiantsCauseway => "giants-causeway",
        W::Uluru => "uluru",
        W::HaLongBay => "ha-long-bay",
        W::IguazuFalls => "iguazu-falls",
        W::GreatBarrierReef => "great-barrier-reef",
    }
}

/// An improvement drawn as a painting (`drawImprovements`; the rest are drawn into the land as pieces).
#[derive(Clone, Debug, PartialEq)]
struct Imp {
    stem: &'static str,
    pillaged: bool,
}

/// A built wonder or a wonder site, where it stands (`landmarkBoxes`).
#[derive(Clone, Debug, PartialEq)]
struct Work {
    tile: usize,
    slug: String,
    /// The chosen spot (offsets from the centred footprint, hex radii) and the painting's world scale.
    spot: [f64; 2],
    k: f64,
    /// A site: its stage (1 to 3, or 4 when finished), and whether the stage paintings exist.
    stage: Option<u8>,
    staged: bool,
}

/// What the static layers draw for one view.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Overlays {
    road: Vec<u8>,
    town: Vec<bool>,
    imp: Vec<Option<Imp>>,
    units: Vec<u16>,
    wonder: Vec<Option<&'static str>>,
    ruin: Vec<Option<bool>>,
    /// Barbarian camps: world centre and whether in sight.
    camps: Vec<(f64, f64, bool)>,
    /// Built wonders then sites, in the web's order.
    works: Vec<Work>,
    sites: Vec<Work>,
    /// Each explored town's painted footprint (`cityArtCovers`), in world units, and its tile.
    covers: Vec<[f64; 4]>,
    cover_tiles: Vec<usize>,
    /// The known resource on each tile.
    res: Vec<Option<resources::Mark>>,
    /// Every city's banner block at the landmarks' reference zoom and its town (`referenceBannerCovers`), in world
    /// units: what built wonders choose their spot against.
    ref_covers: Vec<[f64; 4]>,
    /// For each chunk level: whether it is zoomed out (seals and names), and what each city's banner covers at its
    /// zoom, in world units (`cityBanners` covers).
    banners: Vec<(bool, Vec<[f64; 4]>)>,
    beside_imp: Vec<usize>,
    road_towns: Vec<usize>,
    labels: Vec<labels::Label>,
}

/// The world centre of a hex (`hexToPixel`), on or off the map.
fn hex_world(h: Hex) -> (f64, f64) {
    (
        HEX_SIZE * 3f64.sqrt() * (h.q as f64 + h.r as f64 / 2.0),
        HEX_SIZE * 1.5 * h.r as f64,
    )
}

fn tile_of(h: Hex, w: i32, ht: i32) -> Option<usize> {
    let (c, r) = h.to_offset();
    (c >= 0 && r >= 0 && c < w && r < ht).then_some((r * w + c) as usize)
}

fn hex_at(i: usize, w: i32) -> Hex {
    Hex::from_offset(i as i32 % w, i as i32 / w)
}

/// `improvementStem`.
fn improvement_stem(kind: ImprovementKind, upgraded: bool) -> &'static str {
    use ImprovementKind as K;
    match kind {
        K::Farm if upgraded => "irrigated-farm",
        K::Farm => "farm",
        K::Pasture if upgraded => "ranch",
        K::Pasture => "pasture",
        K::Quarry if upgraded => "deep-quarry",
        K::Quarry => "quarry",
        K::Mine if upgraded => "deep-mine",
        K::Mine => "mine",
        K::LumberMill => "lumber-mill",
        K::Aquaculture => "aquaculture",
        K::FishingBoats if upgraded => "aquaculture",
        K::FishingBoats => "fishing-boats",
        K::SaltpetreWorks => "saltpetre-works",
        K::OilWell => "oil-well",
        K::QuartzMine => "quartz-mine",
    }
}

/// `fieldsOnly` with every piece set loaded: the improvement is part of the land (fields or loose pieces), no painting.
fn fields_only(kind: ImprovementKind, pillaged: bool, terrain: Option<Terrain>) -> bool {
    use ImprovementKind as K;
    if pillaged {
        return false;
    }
    match kind {
        K::Farm | K::Quarry | K::Pasture | K::SaltpetreWorks | K::OilWell | K::QuartzMine => true,
        K::LumberMill => terrain == Some(Terrain::Forest),
        K::Mine => terrain == Some(Terrain::Hills),
        K::Aquaculture | K::FishingBoats => false,
    }
}

/// `constructionStage`.
fn construction_stage(k: f64) -> u8 {
    if k >= 1.0 {
        4
    } else if k >= 0.75 {
        3
    } else if k >= 0.4 {
        2
    } else if k >= 0.1 {
        1
    } else {
        0
    }
}

/// Whether a town stands in a ring of Walls (`cityRing`): finished ones in sight, or ones being built while the city
/// builds no wonder.
fn has_ring(view: &PlayerView, c: &CityView) -> bool {
    let producing = c.detail.as_ref().and_then(|d| d.producing.as_ref());
    let wonder =
        matches!(producing, Some(ProductionItem::Wonder { .. })) || c.construction.is_some();
    let walls_site = c.walls_building
        || c.constantinople_walls_stage > 0
        || (c.owner == view.me
            && matches!(
                producing,
                Some(ProductionItem::Building {
                    building: BuildingKind::Walls | BuildingKind::WallsOfConstantinople
                })
            ));
    (c.visible && c.walls) || (!wonder && walls_site)
}

/// What an explored town covers in world units (min x, min y, max x, max y), where `cityRing` places it, and the
/// town's scale (`cityArtCovers`).
pub(crate) fn town_cover(
    view: &PlayerView,
    art: &towns::CityArt,
    c: &CityView,
) -> Option<([f64; 4], f64)> {
    let (w, h) = (view.width, view.height);
    let tiles = &view.tiles;
    let ct = tile_of(c.pos, w, h).filter(|&i| tiles[i].explored)?;
    let era = view
        .players
        .iter()
        .find(|p| p.id == c.owner)
        .map_or(0, |p| p.era.max(1) as usize - 1);
    let ring = has_ring(view, c);
    let blocked = towns::blocked_dirs(ct, w, h, |j| (tiles[j].explored, tiles[j].terrain));
    let tier = towns::city_tier(c.population);
    let (_, p) = towns::place_city(art, era, tier, c.id.0 as i64, ring, &blocked);
    let f = towns::footprint(if ring { p.ring_scale } else { p.town_scale });
    let (x, y) = (center_x(ct, w) + p.dx, center_y(ct, w) + p.dy);
    Some(([x + f[0], y + f[1], x + f[2], y + f[3]], p.town_scale))
}

impl Overlays {
    /// What the banners cover at a chunk's level (world units), as `cityBanners` gives it.
    fn banner_covers(&self, level: usize) -> &[[f64; 4]] {
        self.banners.get(level).map_or(&[], |b| &b.1)
    }

    pub(super) fn new(view: &PlayerView, art: &super::TerrainArt, dpr: f64) -> Overlays {
        let (w, h) = (view.width, view.height);
        let n = (w * h) as usize;
        let tiles = &view.tiles;
        let mut o = Overlays {
            road: vec![0; n],
            town: vec![false; n],
            imp: vec![None; n],
            units: vec![0; n],
            wonder: vec![None; n],
            ruin: vec![None; n],
            res: vec![None; n],
            ..Default::default()
        };
        let me = view.players.iter().find(|p| p.id == view.me);
        let known = &view.research.known;
        // `offersImprovement`: Egypt's Nile has no Quarry on Stone; the Inca's Mit'a no Mine on Copper before Steam
        // Power.
        let offers = |r: Resource| match me.map(|p| p.faction) {
            Some(Faction::Egypt) => r != Resource::Stone,
            Some(Faction::Inca) => r != Resource::Copper || known.contains(&TechId::SteamPower),
            _ => true,
        };
        for (i, t) in tiles.iter().enumerate() {
            if !t.explored {
                continue;
            }
            o.road[i] = t.road;
            if let Some(r) = t.resource {
                let imp = t.improvement.as_ref();
                o.res[i] = Some(resources::Mark {
                    res: r,
                    visible: t.visible,
                    dormant: t.owner == Some(view.me)
                        && imp.is_none_or(|m| m.kind != legatum_core::improvements::kind_for(r))
                        && offers(r),
                    pillaged: imp.is_some_and(|m| m.pillaged),
                    improved: imp.is_some_and(|m| !m.pillaged),
                });
            }
            if let Some(imp) = &t.improvement
                && !fields_only(imp.kind, imp.pillaged, t.terrain)
            {
                o.imp[i] = Some(Imp {
                    stem: improvement_stem(imp.kind, imp.upgraded),
                    pillaged: imp.pillaged,
                });
            }
            o.wonder[i] = t.wonder.map(wonder_slug);
            if t.ruin {
                o.ruin[i] = Some(t.visible);
            }
        }
        for u in view.units.iter() {
            if let Some(i) = tile_of(u.pos, w, h) {
                o.units[i] = o.units[i].saturating_add(1);
            }
        }
        for c in view.barbarian_camps.iter() {
            let (x, y) = hex_world(c.pos);
            o.camps.push((x, y, c.visible));
        }
        let any_road = tiles.iter().any(|t| t.road != 0);
        let seats = crate::pieces::Seats::of(view);
        let siege = layout::besieged(view);
        // Sites (`sitesOf`): a chosen wonder tile, own or public; else Walls being built (drawn with the town).
        let mut sites: Vec<(usize, BuildingKind, f64)> = Vec::new();
        for c in view.cities.iter() {
            let Some(ct) = tile_of(c.pos, w, h) else {
                continue;
            };
            o.town[ct] = true;
            let d = c.detail.as_ref();
            let own_k = d.and_then(|d| {
                d.production_cost
                    .filter(|&p| p > 0)
                    .map(|p| (d.production_stored as f64 / p as f64).clamp(0.0, 1.0))
            });
            let wonder = match d.and_then(|d| d.producing.as_ref()) {
                Some(&ProductionItem::Wonder { building, tile }) => {
                    Some((building, tile, own_k.unwrap_or(0.0)))
                }
                _ => c.construction.as_ref().map(|p| {
                    (
                        p.building,
                        p.tile,
                        (p.progress as f64 / 1000.0).clamp(0.0, 1.0),
                    )
                }),
            };
            if let Some((b, tile, k)) = wonder
                && let Some(t) = tile_of(tile, w, h)
            {
                sites.push((t, b, k));
            }
            // `cityArtCovers` (explored towns, at the placement `cityRing` gives them).
            if let Some((town, town_scale)) =
                art.cities.as_ref().and_then(|ca| town_cover(view, ca, c))
            {
                o.covers.push(town);
                o.cover_tiles.push(ct);
                o.ref_covers.push(layout::reference_banner_cover(
                    view,
                    &seats,
                    &art.pieces,
                    c,
                    siege.contains(&c.id),
                    town_scale,
                    landmarks::REF_ZOOM,
                ));
                o.ref_covers.push(town);
            }
            let near = |f: &dyn Fn(usize) -> bool| {
                f(ct) || (0..6).any(|e| neighbor_index(ct, e, w, h).is_some_and(f))
            };
            if near(&|j| tiles[j].improvement.is_some()) {
                o.beside_imp.push(ct);
            }
            if any_road
                && c.pos
                    .neighbors()
                    .iter()
                    .chain([&c.pos])
                    .any(|n| tile_of(*n, w, h).is_some_and(|j| tiles[j].road != 0))
            {
                o.road_towns.push(ct);
            }
        }
        o.beside_imp.sort_unstable();
        o.road_towns.sort_unstable();
        // Built works (`landmarksOf`) then the sites, placed once at the reference zoom (`landmarkBoxes`).
        let mut works: Vec<(usize, String, Option<u8>)> = Vec::new();
        for (i, t) in tiles.iter().enumerate() {
            if let Some(l) = &t.landmark {
                works.push((i, building_slug(l.building), None));
            }
        }
        for &(t, b, k) in &sites {
            works.push((t, building_slug(b), Some(construction_stage(k))));
        }
        let placed = landmarks::place(&works, &o.ref_covers, w, |slug| {
            art.overlay.landmark_scale(slug)
        });
        for (wk, (spot, k)) in works.into_iter().zip(placed) {
            // `hasStages`: any stage file of the building.
            let staged = ["", "-256", "-128", "-64"].iter().any(|sfx| {
                (1..=3).any(|n| {
                    art.overlay
                        .construction
                        .has(&format!("{}-stage{n}{sfx}", wk.1))
                })
            });
            let work = Work {
                tile: wk.0,
                slug: wk.1,
                spot,
                k,
                stage: wk.2,
                staged,
            };
            if work.stage.is_some() {
                o.sites.push(work);
            } else {
                o.works.push(work);
            }
        }
        o.labels = labels::compute(view);
        o.banners = super::LEVELS
            .iter()
            .map(|s| layout::banner_covers(view, &seats, &art.pieces, art.cities.as_ref(), s / dpr))
            .collect();
        o
    }

    /// World rects whose chunks must repaint going from `old` to `self`, for a painter at `dpr` lettering names
    /// in `fonts`.
    pub(super) fn changes(
        &self,
        old: &Overlays,
        w: i32,
        dpr: f64,
        fonts: Option<&Fonts>,
    ) -> Vec<[f64; 4]> {
        // The first view: the land painter's own diff already reaches every tile.
        if self == old || old.road.len() != self.road.len() {
            return Vec::new();
        }
        let mut rects = Vec::new();
        // Names: at each level, the boxes of the names kept in one view and not the other (a new name, one gone,
        // or one a seal now pushes out or lets in, and any name that frees or takes the room of).
        if let Some(fonts) = fonts
            && (self.labels != old.labels || self.banners != old.banners)
        {
            for (k, s) in super::LEVELS.iter().enumerate() {
                let avoid = |o: &'_ Overlays| -> Vec<[f64; 4]> {
                    match o.banners.get(k) {
                        Some((true, c)) => c.clone(),
                        _ => Vec::new(),
                    }
                };
                let (a, b) = (avoid(self), avoid(old));
                if self.labels == old.labels && a == b {
                    continue;
                }
                let zoom = s / dpr;
                let now: Vec<(&labels::Label, [f64; 4])> =
                    labels::kept(zoom, dpr, &self.labels, fonts, &a)
                        .into_iter()
                        .map(|(l, _, r)| (l, r))
                        .collect();
                let was: Vec<(&labels::Label, [f64; 4])> =
                    labels::kept(zoom, dpr, &old.labels, fonts, &b)
                        .into_iter()
                        .map(|(l, _, r)| (l, r))
                        .collect();
                // A rotated name's sprite reaches a little past its box; a CSS px either side covers its rounding.
                let m = 2.0 / zoom;
                for (_, r) in now
                    .iter()
                    .filter(|x| !was.contains(x))
                    .chain(was.iter().filter(|x| !now.contains(x)))
                {
                    rects.push([r[0] - m, r[1] - m, r[2] + m, r[3] + m]);
                }
            }
        }
        // Camps found, razed or seen again.
        for c in self
            .camps
            .iter()
            .filter(|c| !old.camps.contains(c))
            .chain(old.camps.iter().filter(|c| !self.camps.contains(c)))
        {
            rects.push([c.0, c.1, c.0, c.1]);
        }
        // A town or banner that changed its footprint moves the improvements beside it (they look a hex around).
        let m = HEX_SIZE * 2.5;
        let mut moved = |a: &[[f64; 4]], b: &[[f64; 4]]| {
            for c in a
                .iter()
                .filter(|c| !b.contains(c))
                .chain(b.iter().filter(|c| !a.contains(c)))
            {
                rects.push([c[0] - m, c[1] - m, c[2] + m, c[3] + m]);
            }
        };
        moved(&self.covers, &old.covers);
        for (a, b) in self.banners.iter().zip(&old.banners) {
            moved(&a.1, &b.1);
        }
        let mut at = |i: usize| {
            let (x, y) = (center_x(i, w), center_y(i, w));
            rects.push([x, y, x, y]);
        };
        for i in 0..self.road.len() {
            if self.road[i] != old.road[i]
                || self.imp[i] != old.imp[i]
                || self.units[i] != old.units[i]
                || self.wonder[i] != old.wonder[i]
                || self.ruin[i] != old.ruin[i]
                || self.town[i] != old.town[i]
                || self.res[i] != old.res[i]
            {
                at(i);
            }
        }
        for (a, b) in [(&self.works, &old.works), (&self.sites, &old.sites)] {
            for wk in a
                .iter()
                .filter(|x| !b.contains(x))
                .chain(b.iter().filter(|x| !a.contains(x)))
            {
                at(wk.tile);
            }
        }
        if self.beside_imp != old.beside_imp || self.road_towns != old.road_towns {
            for &t in self
                .beside_imp
                .iter()
                .chain(&old.beside_imp)
                .chain(&self.road_towns)
                .chain(&old.road_towns)
            {
                at(t);
            }
        }
        rects
    }
}

/// A chunk's camera in the web's terms: CSS px per world px (`zoom`), the hex radius in CSS px, and the device scale.
#[derive(Clone, Copy)]
struct View {
    x0: f64,
    y0: f64,
    zoom: f64,
    dpr: f64,
    hex_px: f64,
    far: bool,
    /// The chunk's level (an index into [`super::LEVELS`]).
    level: usize,
}

impl View {
    /// World to the chunk's CSS px.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x0) * self.zoom, (y - self.y0) * self.zoom)
    }
}

/// A whole chunk as a sprite canvas.
fn canvas(pm: &mut Pixmap) -> Canvas<'_> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    Canvas {
        data: pm.data_mut(),
        w,
        y0: 0,
        h,
    }
}

fn layer() -> Pixmap {
    Pixmap::new(CHUNK as u32, CHUNK as u32).expect("layer")
}

/// Lay `src` over `out` (both premultiplied, the same size).
fn over_all(out: &mut Pixmap, src: &Pixmap) {
    out.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

impl TerrainPainter {
    /// Paint the static layers of the chunk over `out`.
    pub(super) fn paint_overlays(&self, out: &mut Pixmap, c: &Ctx, tiles: &[usize]) {
        let o = &self.overlays;
        let v = View {
            x0: c.x0,
            y0: c.y0,
            zoom: c.zoom,
            dpr: self.dpr,
            hex_px: HEX_SIZE * c.zoom,
            far: super::geom::is_far(HEX_SIZE * c.zoom),
            level: super::LEVELS.iter().position(|&l| l == c.s).unwrap_or(0),
        };
        let art = &self.art.overlay;
        let land = &self.land;
        let near_town = |pred: &dyn Fn(usize) -> bool| {
            tiles
                .iter()
                .any(|&i| self.towns[i].is_some() && land.explored[i] && pred(i))
        };
        // 1. Natural wonders.
        if !v.far && tiles.iter().any(|&i| o.wonder[i].is_some()) {
            let reach: Vec<usize> = tiles
                .iter()
                .filter(|&&i| o.wonder[i].is_some())
                .flat_map(|&i| (0..6).filter_map(move |e| neighbor_index(i, e, land.w, land.h)))
                .collect();
            let draw = |pm: &mut Pixmap| landmarks::paint_wonders(pm, &v, o, art, land, tiles);
            if near_town(&|i| reach.contains(&i)) {
                self.behind_towns(out, c, tiles, &|i| reach.contains(&i), &draw);
            } else {
                draw(out);
            }
        }
        // 2. Improvements, and the visible towns beside them over them.
        if !v.far {
            if tiles.iter().any(|&i| o.imp[i].is_some()) {
                improvements::paint(out, &v, o, art, land, tiles);
            }
            if !o.beside_imp.is_empty() {
                self.stamp_towns(out, c, tiles, &|i| {
                    o.beside_imp.binary_search(&i).is_ok() && land.visible[i]
                });
            }
        }
        // 3. Roads, under the built wonders, their sites and badges, and the medallions: a road never crosses one.
        if o.road.iter().any(|&r| r != 0) {
            let draw = |pm: &mut Pixmap| roads::paint(pm, &v, o, land);
            if !v.far && !o.road_towns.is_empty() {
                self.behind_towns(
                    out,
                    c,
                    tiles,
                    &|i| o.road_towns.binary_search(&i).is_ok(),
                    &draw,
                );
            } else {
                draw(out);
            }
        }
        // 4. Built wonders.
        if v.far {
            landmarks::paint_work_seals(out, &v, &o.works, art, land);
        } else if !o.works.is_empty() {
            let near: Vec<usize> = o
                .works
                .iter()
                .flat_map(|wk| {
                    (0..6).filter_map(move |e| neighbor_index(wk.tile, e, land.w, land.h))
                })
                .collect();
            let draw = |pm: &mut Pixmap| landmarks::paint_works(pm, &v, &o.works, art, land);
            if near_town(&|i| near.contains(&i)) {
                self.behind_towns(out, c, tiles, &|i| near.contains(&i), &draw);
            } else {
                draw(out);
            }
        }
        // 5. Wonder sites.
        if !o.sites.is_empty() {
            landmarks::paint_sites(out, &v, &o.sites, art, land);
        }
        // 6. Known resources.
        resources::paint(out, &v, o, &art.resources, land.w, tiles);
        // 7. Names.
        if let Some(fonts) = &art.fonts {
            // Zoomed out, names keep clear of the city seals and their names.
            let avoid: &[[f64; 4]] = match o.banners.get(v.level) {
                Some((true, covers)) => covers,
                _ => &[],
            };
            labels::paint(out, &v, &o.labels, fonts, avoid);
        }
        // 8. Ruins and camps.
        landmarks::paint_features(out, &v, o, art, land, &self.towns);
    }

    /// `stampTowns` over `out`: the explored towns `near` accepts, whole, as the land painter draws them.
    fn stamp_towns(
        &self,
        out: &mut Pixmap,
        c: &Ctx,
        tiles: &[usize],
        near: &dyn Fn(usize) -> bool,
    ) {
        let Some(cities) = &self.art.cities else {
            return;
        };
        let land = &self.land;
        let far = super::geom::is_far(HEX_SIZE * c.zoom);
        let mut cv = canvas(out);
        for &i in tiles {
            let Some(town) = &self.towns[i] else { continue };
            if !land.explored[i] || !near(i) {
                continue;
            }
            let blocked = if far {
                Vec::new()
            } else {
                towns::blocked_dirs(i, land.w, land.h, |j| (land.explored[j], land.terrain[j]))
            };
            let td = towns::TownDraw {
                art: cities,
                s: c.s,
                far,
                alpha: 1.0,
            };
            let (x, y) = c.map()(center_x(i, land.w), center_y(i, land.w));
            td.draw(&mut cv, x as f64, y as f64, town, &blocked);
        }
    }

    /// `drawBehindTowns`: `draw` on a clear layer, the towns `near` accepts cut out of it, laid over `out`.
    fn behind_towns(
        &self,
        out: &mut Pixmap,
        c: &Ctx,
        tiles: &[usize],
        near: &dyn Fn(usize) -> bool,
        draw: &dyn Fn(&mut Pixmap),
    ) {
        let mut l = layer();
        draw(&mut l);
        let mut stamp = layer();
        self.stamp_towns(&mut stamp, c, tiles, near);
        for (d, s) in l
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(stamp.data().as_chunks::<4>().0)
        {
            let keep = 255 - s[3] as u32;
            if keep == 255 {
                continue;
            }
            for v in d.iter_mut() {
                *v = ((*v as u32 * keep + 127) / 255) as u8;
            }
        }
        over_all(out, &l);
    }
}
