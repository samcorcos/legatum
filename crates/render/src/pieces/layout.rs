//! Where the web map puts its units, city banners and wonders' badges for a camera (the parts of `render.ts` `draw` that place
//! them: `cityBanners`, `bannerBlock`, `placeFarNames`, the unit loop with its stacks, city drop and banner lift), in
//! the order it draws them: far seals, units, far names, then the zoomed-in banners over everything.

use std::collections::HashMap;

use legatum_client::combat_fx::{CUE_DRIFT, Cue, Pt, world};
use legatum_client::diplomacy::people_hidden;
use legatum_client::icons::item_icon;
use legatum_core::data::unit_era_tier;
use legatum_core::hex::Hex;
use legatum_core::types::{BuildingKind, Faction, PlayerId, StandingOrder, Terrain, UnitId};
use legatum_core::view::{CityView, PlayerView};

use super::Seats;
use super::art::{PieceArt, faction_slug, unit_icon};
use super::banners::{
    self, AlarmLook, BannerLook, Bar, BarKind, BarLook, MAX_WALL_UPGRADES, Meter, Mood, SealLook,
    Spec, Star, WingLook,
};
use super::fx::PieceFx;
use super::units::{self, Badge, Chip, PIP_HALF, PipLook, StrengthLook, TAG_H, TagLook, UnitLook};
use super::wonders::{self, WonderLook};
use crate::noise::js_round;
use crate::terrain::towns::{CityArt, city_tier};
use legatum_client::marks::{StrengthMark, TargetTag, UnitMark};

/// The world size of a hex's radius (`HEX_SIZE`).
pub const HEX_SIZE: f64 = 36.0;
/// `FAR_HEX_PX`.
pub const FAR_HEX_PX: f64 = 22.0;
/// `CITY_UNIT_DROP`, `STACK_LIFT`.
pub(super) const CITY_UNIT_DROP: f64 = 0.3;
const STACK_LIFT: f64 = 0.3;

/// `tokenHalf`.
pub fn token_half(hex_px: f64) -> f64 {
    (hex_px * 0.44).clamp(8.0, 18.0)
}

/// `sealRadius`.
pub fn seal_radius(hex_px: f64) -> f64 {
    (hex_px * 0.62).clamp(7.0, 11.0)
}

/// `cityBannerRise`.
pub fn banner_rise(scale: f64) -> f64 {
    (50.0 * scale + 3.0).max(18.0)
}

/// `bannerOffScreen`: a city centred at (px, py) shows no part of its banner on a `w` x `h` screen. The banner rises
/// with the zoom and the town's size, so how far below the screen its city can be grows with them; the 120 px on top
/// is the banner's own height with its bars and meters.
fn banner_off_screen(px: f64, py: f64, w: f64, h: f64, hex_px: f64, scale: f64) -> bool {
    let rise = banner_rise(scale) * hex_px / HEX_SIZE;
    px < -200.0 || px > w + 200.0 || py < -80.0 || py > h + rise + 120.0
}

/// What is drawn: a painted piece's key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Unit(UnitLook),
    Pip(PipLook),
    Banner(BannerLook),
    Seal(SealLook),
    Name(String),
    Wing(WingLook),
    Wonder(WonderLook),
    /// A city's bar: a hurt city's, or the siege bar of one under attack.
    Bar(BarLook),
    /// The ring and badge of a city under attack.
    Alarm(AlarmLook),
    /// The padlock on a unit a rule holds in place, by its token half-width in half CSS px.
    Lock(u32),
    /// A target tag (the phone's −N pill).
    Tag(TagLook),
    /// A stronger/weaker comparison mark (`drawStrengthChip`), drawn after all unit roundels and miniatures.
    Strength(StrengthLook),
}

/// A piece placed on screen: its anchor in CSS px from the viewport's top-left, and its opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub piece: Piece,
    pub x: f64,
    pub y: f64,
    pub alpha: f32,
    /// Whole CSS px (banners and names, as the web rounds them), else free.
    pub snap_css: bool,
}

/// The camera in CSS px: the world point at the viewport's centre, CSS px per world px, the viewport size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CssCamera {
    pub center: [f64; 2],
    pub zoom: f64,
    pub w: f64,
    pub h: f64,
}

impl CssCamera {
    /// `camera` on a `w` x `h` device-px target at `dpr`.
    pub fn of(camera: &crate::camera::Camera, dpr: f64, w: f32, h: f32) -> CssCamera {
        CssCamera {
            center: [camera.center[0] as f64, camera.center[1] as f64],
            zoom: camera.zoom as f64 / dpr,
            w: w as f64 / dpr,
            h: h as f64 / dpr,
        }
    }

    /// Where a world point is on screen.
    pub(crate) fn at(&self, p: Pt) -> Pt {
        Pt::new(
            (p.x - self.center[0]) * self.zoom + self.w / 2.0,
            (p.y - self.center[1]) * self.zoom + self.h / 2.0,
        )
    }

    pub(super) fn screen(&self, world: [f32; 2]) -> (f64, f64) {
        let p = self.at(Pt::new(world[0] as f64, world[1] as f64));
        (p.x, p.y)
    }
}

pub(super) type Rect = (f64, f64, f64, f64);

/// `bannerLift`: how far a token behind a zoomed-in banner rises so its head shows above it.
fn banner_lift(x: f64, y: f64, tw: f64, hex_px: f64, covers: &[Rect]) -> f64 {
    let mut lift: f64 = 0.0;
    for &(cx, cy, cw, ch) in covers {
        if x + tw <= cx || x - tw >= cx + cw || y >= cy + ch || y + tw * 1.3 <= cy {
            continue;
        }
        lift = lift.max(y - cy);
    }
    lift.min(hex_px * 0.8)
}

/// `rankLevel`.
fn rank(level: u8, faction: Option<Faction>) -> u8 {
    match level {
        1..=5 => level,
        6 if faction == Some(Faction::Sparta) => 6,
        _ => 0,
    }
}

/// `q24`, as twenty-fourths.
fn q24(f: f64) -> u8 {
    js_round(f.clamp(0.0, 1.0) * 24.0) as u8
}

/// `bannerMeters` for an own city (no build chosen this turn, no Royal Tomb work).
pub fn banner_meters(c: &CityView, faction: Option<Faction>) -> Vec<Meter> {
    if c.razing {
        return vec![raze_meter(c)];
    }
    let Some(d) = c.detail.as_deref() else {
        return Vec::new();
    };
    // `growthProgress`.
    let grow = d.turns_to_grow;
    let starve = d.turns_to_starve;
    #[derive(PartialEq)]
    enum G {
        Growing,
        Starving,
        Other,
    }
    let state = if d.resistance > 0 {
        G::Other
    } else if grow.is_some() {
        G::Growing
    } else if starve.is_some() {
        G::Starving
    } else {
        G::Other
    };
    let turns = match state {
        G::Growing => grow,
        G::Starving => starve,
        G::Other => None,
    };
    let needed = d.growth_threshold;
    let mut out = vec![Meter {
        growth: true,
        fraction24: q24(if needed > 0 {
            d.food_stored as f64 / needed as f64
        } else {
            0.0
        }),
        text: turns.map_or("–".to_string(), |t| t.to_string()),
        mood: match state {
            G::Starving => Mood::Bad,
            G::Growing => Mood::Normal,
            G::Other => Mood::Paused,
        },
        icon: None,
        ink_icon: false,
        auto: None,
    }];
    let auto = d
        .build_automation
        .is_some()
        .then(|| ("Auto".to_string(), "building-workshop".to_string()));
    // `productionProgress`.
    let (item, stored, needed, state) = if let Some(item) = d.producing {
        let stalled = d.production_stall.is_some();
        (
            Some(item),
            d.production_stored,
            d.production_cost.unwrap_or(0),
            if stalled { "stalled" } else { "building" },
        )
    } else if let Some(&q) = d.production_queue.first() {
        let cost = d
            .options
            .iter()
            .find(|o| o.item == q)
            .map_or(d.idle_production_cap, |o| o.cost);
        (Some(q), d.production_stored, cost, "waiting")
    } else {
        (None, d.production_stored, d.idle_production_cap, "idle")
    };
    if c.occupation_lock.is_some() {
        out.push(Meter {
            growth: false,
            fraction24: 0,
            text: "Held".into(),
            mood: Mood::Paused,
            icon: Some("fortify".into()),
            ink_icon: true,
            auto: None,
        });
    } else if state == "idle" {
        out.push(match auto {
            Some(_) => Meter {
                growth: false,
                fraction24: 0,
                text: "Auto".into(),
                mood: Mood::Paused,
                icon: Some("building-workshop".into()),
                ink_icon: true,
                auto: None,
            },
            None => Meter {
                growth: false,
                fraction24: 0,
                text: "Build".into(),
                mood: Mood::Bad,
                icon: None,
                ink_icon: false,
                auto: None,
            },
        });
    } else {
        let turns = if state == "building" {
            d.turns_to_complete
        } else {
            None
        };
        out.push(Meter {
            growth: false,
            fraction24: q24(if needed > 0 {
                stored as f64 / needed as f64
            } else {
                0.0
            }),
            text: turns.map_or("–".to_string(), |t| t.to_string()),
            mood: match state {
                "stalled" => Mood::Bad,
                "waiting" => Mood::Paused,
                _ => Mood::Normal,
            },
            icon: item.map(|i| item_icon(&i, faction)),
            ink_icon: false,
            auto,
        });
    }
    out
}

fn raze_meter(c: &CityView) -> Meter {
    Meter {
        growth: false,
        fraction24: 24,
        text: format!("Raze {}t", c.population),
        mood: Mood::Bad,
        icon: Some("goal-new-fire".into()),
        ink_icon: false,
        auto: None,
    }
}

/// `bannerSpec` (no goal cities yet: Rome's Colonia and Egypt's tomb seals are not drawn).
fn spec(view: &PlayerView, seats: &Seats, c: &CityView) -> Spec {
    let faction = seats.player_faction(c.owner);
    let star = c.original_capital.then(|| {
        let founder = c.original_capital_of.unwrap_or(c.owner);
        let took = |p: &legatum_core::view::PlayerPublic| {
            p.capitals_taken.iter().any(|(id, _)| *id == c.id)
        };
        let scored = view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .is_some_and(took);
        Star {
            ink: seats.ink(founder).rgb,
            scored,
        }
    });
    let wall_tier = if c.walls { c.walls_level.max(1) } else { 0 };
    Spec {
        name: c.name.clone(),
        pop: c.visible.then_some(c.population),
        color: seats.color(c.owner).rgb,
        tint: seats.tint(c.owner, 0.3).rgb,
        capital: star,
        // The "?" every screen shows for an empire not met yet.
        glyph: Some(faction.map_or("mark-invalid".into(), |f| {
            format!("glyph-{}", faction_slug(f))
        })),
        wall_tier,
        wall_upgrades: if wall_tier > 0 {
            c.walls_upgrades.min(MAX_WALL_UPGRADES)
        } else {
            0
        },
        constantinople: c.constantinople_walls,
    }
}

/// `bannerBarOf` (`cityBar`): a city's Walls while they stand, else its health, as it stands in a playback (`fx`)
/// or at rest.
fn city_bar(c: &CityView, fx: Option<&PieceFx>) -> Bar {
    let (hp, walls_hp, walls_max) = fx.map_or((c.hp, c.walls_hp, c.walls_max_hp), |fx| fx.city(c));
    let (value, max, walls) = if walls_max > 0 && walls_hp > 0 {
        (walls_hp, walls_max, true)
    } else {
        (hp, c.max_hp, false)
    };
    Bar {
        value,
        max,
        walls,
        constantinople: c.constantinople_walls,
    }
}

/// `bannerBarOf` when the bar is short of full.
fn hurt_bar(c: &CityView, fx: Option<&PieceFx>) -> Option<Bar> {
    if !c.visible {
        return None;
    }
    let bar = city_bar(c, fx);
    (bar.value < bar.max).then_some(bar)
}

/// `cityExposed` (rules 141): a city seen at 0 health with no military unit of its owner's team inside. Its bar
/// shows the population the next hits kill.
fn exposed(view: &PlayerView, c: &CityView) -> u8 {
    let team = |p: PlayerId| view.players.iter().find(|q| q.id == p).map(|q| q.team);
    let held = view
        .units
        .iter()
        .any(|u| u.military && u.pos == c.pos && team(u.owner) == team(c.owner));
    if !c.visible || c.hp > 0 || held {
        0
    } else {
        c.population.clamp(0, 255) as u8
    }
}

/// The viewer's team's cities under attack (`alarmedCities`: the alarms of kind attack), drawn alarmed.
pub fn besieged(view: &PlayerView) -> Vec<legatum_core::types::CityId> {
    legatum_client::alarms::city_alarms(view)
        .into_iter()
        .filter(|a| a.kind == legatum_client::alarms::AlarmKind::Attack)
        .map(|a| a.city)
        .collect()
}

/// The owner's name for a city's Walls bar (`itemName` of Walls for its faction).
fn walls_name(view: &PlayerView, c: &CityView) -> String {
    let faction = view
        .players
        .iter()
        .find(|p| p.id == c.owner && !people_hidden(view, p))
        .map_or(Faction::India, |p| p.faction);
    legatum_core::data::building_name_for(faction, BuildingKind::Walls).to_string()
}

struct BannerItem<'a> {
    city: &'a CityView,
    /// Index in `view.cities`, for looking up precomputed `ViewCache` entries.
    index: usize,
    /// Under attack (`alarmedCities`).
    alarmed: bool,
    x: f64,
    y: f64,
    alpha: f32,
    cover: Rect,
    plate: Option<Rect>,
    far: Option<(SealLook, f64, f64, f64)>,
    name: Option<(f64, f64)>,
    look: Option<BannerLook>,
}

/// Precomputed per-view / per-standing layout tables cached across frames by [`super::Pieces`].
pub(crate) struct ViewCache {
    besieged: Vec<legatum_core::types::CityId>,
    wonder_tiles: Vec<usize>,
    city_hexes: std::collections::HashSet<Hex>,
    player_era: [usize; 256],
    city_specs: Vec<Spec>,
    city_meters: Vec<Vec<Meter>>,
    city_exposed: Vec<u8>,
    unit_order: Vec<usize>,
    unit_by_tile: HashMap<Hex, Vec<usize>>,
    unit_badge_of: HashMap<Hex, usize>,
    wings_by_city: HashMap<legatum_core::types::CityId, (u32, bool)>,
}

impl ViewCache {
    pub(crate) fn of(view: &PlayerView, standing: &PlayerView, seats: &Seats) -> ViewCache {
        let mut player_era = [0usize; 256];
        for p in &view.players {
            player_era[p.id.0 as usize] = p.era.max(1) as usize - 1;
        }
        let besieged = besieged(view);
        let wonder_tiles = view
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| (t.explored && t.wonder.is_some()).then_some(i))
            .collect();
        let city_hexes = view.cities.iter().map(|c| c.pos).collect();
        let city_specs = view.cities.iter().map(|c| spec(view, seats, c)).collect();
        let city_meters = view
            .cities
            .iter()
            .map(|c| {
                if !c.visible {
                    Vec::new()
                } else if c.owner == view.me {
                    banner_meters(c, seats.player_faction(c.owner))
                } else if c.razing {
                    vec![raze_meter(c)]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let city_exposed = view.cities.iter().map(|c| exposed(view, c)).collect();

        let mut unit_by_tile: HashMap<Hex, Vec<usize>> =
            HashMap::with_capacity(standing.units.len());
        for (i, u) in standing.units.iter().enumerate() {
            unit_by_tile.entry(u.pos).or_default().push(i);
        }
        let unit_badge_of: HashMap<Hex, usize> =
            unit_by_tile.iter().map(|(&k, v)| (k, v[0])).collect();
        for v in unit_by_tile.values_mut() {
            if v.len() > 1 {
                v.sort_by(|&a, &b| {
                    let (ua, ub) = (&standing.units[a], &standing.units[b]);
                    ub.military.cmp(&ua.military).then(ua.id.0.cmp(&ub.id.0))
                });
            }
        }
        let mut unit_order: Vec<usize> = (0..standing.units.len()).collect();
        unit_order.sort_by_key(|&i| standing.units[i].pos.r);

        let mut wings_by_city: HashMap<legatum_core::types::CityId, (u32, bool)> = HashMap::new();
        for a in view.aircraft.iter().filter(|a| a.owner == view.me) {
            let e = wings_by_city.entry(a.city).or_default();
            e.0 += 1;
            e.1 |= legatum_core::data::is_fighter(a.kind);
        }

        ViewCache {
            besieged,
            wonder_tiles,
            city_hexes,
            player_era,
            city_specs,
            city_meters,
            city_exposed,
            unit_order,
            unit_by_tile,
            unit_badge_of,
            wings_by_city,
        }
    }
}

/// `bannerBlock`: a zoomed-in banner of `look` for the city whose hex centre is at (`px`, `py`) CSS px, its town
/// drawn at `scale`: the whole-px anchor, the block's cover (plate, damage bar and meters), and the plate rect.
fn banner_block(
    art: &PieceArt,
    look: &BannerLook,
    px: f64,
    py: f64,
    hex_px: f64,
    scale: f64,
) -> (f64, f64, Rect, Rect) {
    let meters_h = if look.meters.is_empty() { 0.0 } else { 17.0 };
    let damage_h = banners::damage_height(look);
    let y = py - banner_rise(scale) * hex_px / HEX_SIZE - meters_h - damage_h;
    // The web rounds the plate's corner (`bannerRect`: round(x - ax)), not the anchor: pick the whole-px anchor
    // that puts the plate where the web does.
    let (b, tax, tay) = banners::block_with_anchor(art, look);
    let (ax, ay) = (
        js_round(px - tax) - js_round(-tax),
        js_round(y - tay) - js_round(-tay),
    );
    (
        ax,
        ay,
        (ax + b.cover.0, ay + b.cover.1, b.cover.2, b.cover.3),
        b.plate,
    )
}

/// `cityBanners`: every city's banner (zoomed in) or seal and name (zoomed out) and what it covers. `cull` drops the
/// cities well off screen, as the web does; without it every city is placed (for the land chunks, which outlive
/// the camera).
#[allow(clippy::too_many_arguments)]
fn banner_items<'a>(
    view: &'a PlayerView,
    seats: &Seats,
    art: &PieceArt,
    towns: Option<&CityArt>,
    cam: CssCamera,
    cull: bool,
    fx: Option<&PieceFx>,
    cache: Option<&ViewCache>,
) -> Vec<BannerItem<'a>> {
    let hex_px = HEX_SIZE * cam.zoom;
    let far = hex_px < FAR_HEX_PX;
    let fs = js_round((hex_px * 0.42).clamp(11.0, 16.0) * 2.0) / 2.0;
    let (w, h) = (cam.w, cam.h);
    let mut banners: Vec<BannerItem> = Vec::new();
    let owned_siege;
    let siege: &[legatum_core::types::CityId] = match cache {
        Some(c) => &c.besieged,
        None => {
            owned_siege = besieged(view);
            &owned_siege
        }
    };
    for (index, c) in view.cities.iter().enumerate() {
        let (px, py) = cam.screen(crate::geom::hex_center(c.pos));
        let era = cache.map_or_else(|| era_of(view, c), |vc| vc.player_era[c.owner.0 as usize]);
        let scale = towns.map_or(1.0, |t| t.banner_scale(era, city_tier(c.population)));
        if cull && banner_off_screen(px, py, w, h, hex_px, scale) {
            continue;
        }
        let spec = cache.map_or_else(|| spec(view, seats, c), |vc| vc.city_specs[index].clone());
        let alpha = if c.visible { 1.0 } else { 0.85 };
        if far {
            let r = seal_radius(hex_px);
            let seal = SealLook {
                r2: js_round(r * 2.0) as u32,
                spec,
            };
            let half = banners::seal_half(&seal);
            let (sx, sy) = (px, py - hex_px * 0.1);
            let alarm = if siege.contains(&c.id) { 10.0 } else { 0.0 };
            banners.push(BannerItem {
                city: c,
                index,
                alarmed: alarm > 0.0,
                x: px,
                y: py,
                alpha,
                cover: (sx - half, sy - half, 2.0 * half, 2.0 * half + alarm),
                plate: None,
                far: Some((seal, sx, sy, half)),
                name: None,
                look: None,
            });
            continue;
        }
        let meters = if c.visible && hex_px >= 20.0 {
            match cache {
                Some(vc) => vc.city_meters[index].clone(),
                None => {
                    let mine = c.owner == view.me;
                    let faction = seats.player_faction(c.owner);
                    if mine {
                        banner_meters(c, faction)
                    } else if c.razing {
                        vec![raze_meter(c)]
                    } else {
                        Vec::new()
                    }
                }
            }
        } else {
            Vec::new()
        };
        let look = BannerLook {
            fs2: (fs * 2.0) as u32,
            spec,
            meters,
            bar: hurt_bar(c, fx),
            siege: siege.contains(&c.id),
        };
        let (ax, ay, cover, plate) = banner_block(art, &look, px, py, hex_px, scale);
        banners.push(BannerItem {
            city: c,
            index,
            alarmed: look.siege,
            x: ax,
            y: ay,
            alpha,
            cover,
            plate: Some(plate),
            far: None,
            name: None,
            look: Some(look),
        });
    }
    if far {
        place_far_names(&mut banners, art, view.me);
    }
    banners
}

/// The city's owner's era, 0-based.
fn era_of(view: &PlayerView, c: &CityView) -> usize {
    view.players
        .iter()
        .find(|p| p.id == c.owner)
        .map_or(1, |p| p.era)
        .max(1) as usize
        - 1
}

/// What the city banners cover at `zoom` CSS px per world px, in world units (min x, min y, max x, max y): what
/// improvements and resource medallions keep clear of, and zoomed out (`.0` true) the names too. A banner keeps its
/// screen size, so its world cover depends on the zoom alone, not on the pan (to a CSS px of rounding).
pub fn banner_covers(
    view: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    towns: Option<&CityArt>,
    zoom: f64,
) -> (bool, Vec<[f64; 4]>) {
    let cam = CssCamera {
        center: [0.0, 0.0],
        zoom,
        w: 0.0,
        h: 0.0,
    };
    let far = HEX_SIZE * zoom < FAR_HEX_PX;
    let covers = banner_items(view, seats, art, towns, cam, false, None, None)
        .iter()
        .map(|b| {
            let c = b.cover;
            [
                c.0 / zoom,
                c.1 / zoom,
                (c.0 + c.2) / zoom,
                (c.1 + c.3) / zoom,
            ]
        })
        .collect();
    (far, covers)
}

/// `referenceBannerCovers` without the town: city `c`'s banner block as it stands at `ref_zoom` (dpr 1, an own city
/// with its meters, nothing selected, alarmed when `siege`) with its town placed at `town_scale`, in world units. What a wonder's
/// footprint is chosen against, so the choice depends on neither the camera nor what is on screen.
pub fn reference_banner_cover(
    view: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    c: &CityView,
    siege: bool,
    town_scale: f64,
    ref_zoom: f64,
) -> [f64; 4] {
    let hex_px = HEX_SIZE * ref_zoom;
    let fs = js_round((hex_px * 0.42).clamp(11.0, 16.0) * 2.0) / 2.0;
    let [wx, wy] = crate::geom::hex_center(c.pos);
    let meters = if c.owner == view.me && c.visible {
        banner_meters(c, seats.player_faction(c.owner))
    } else {
        Vec::new()
    };
    let look = BannerLook {
        fs2: (fs * 2.0) as u32,
        spec: spec(view, seats, c),
        meters,
        bar: hurt_bar(c, None),
        siege,
    };
    let (px, py) = (wx as f64 * ref_zoom, wy as f64 * ref_zoom);
    let (_, _, cv, _) = banner_block(art, &look, px, py, hex_px, town_scale);
    [
        cv.0 / ref_zoom,
        cv.1 / ref_zoom,
        (cv.0 + cv.2) / ref_zoom,
        (cv.1 + cv.3) / ref_zoom,
    ]
}

/// Where the last layout put what damage figures go by (CSS px): where each token stands (a lunge aside), and what each city's banner block (or seal) covers.
#[derive(Default)]
pub struct Spots {
    units: HashMap<UnitId, Pt>,
    covers: Vec<(Hex, Rect)>,
}

impl Spots {
    /// The banners' covers (CSS px, `x, y, w, h`), for marks that keep clear of them.
    pub fn covers(&self) -> Vec<Rect> {
        self.covers.iter().map(|(_, r)| *r).collect()
    }

    /// Place `cues` (`cueSpot`, then `spreadCues`): figures `size` px tall that would cover one another step apart, a
    /// line at a time, away from what they are about. A city's own keeps its place. One that would step up into a
    /// banner goes below instead, and one below steps past a banner there. Pass every cue of the turn, shown or not:
    /// then none jumps when its neighbour appears or fades.
    pub fn place(&self, cues: &mut [Cue], size: f64, cam: &CssCamera) {
        let city = |c: &Cue| c.unit.is_none() && self.covers.iter().any(|(hex, _)| *hex == c.hex);
        let (first, rest): (Vec<_>, Vec<_>) = cues.iter_mut().partition(|c| city(c));
        let mut placed: Vec<(f64, Pt)> = Vec::new();
        for c in first.into_iter().chain(rest) {
            let half = c.text.chars().count() as f64 * size * 0.3;
            let (mut at, mut down, under) = self.of_cue(c, size, cam);
            for _ in 0..8 {
                let meets = |o: &&(f64, Pt)| {
                    (o.1.x - at.x).abs() < o.0 + half && (o.1.y - at.y).abs() < size
                };
                if let Some(hit) = placed.iter().find(meets) {
                    at.y = hit.1.y + if down { size } else { -size };
                } else if let Some(y) = under
                    && self.meets_banner(at, half, size)
                {
                    if down {
                        at = self.past_banner(at, half, size);
                    } else {
                        (at.y, down) = (y, true);
                    }
                } else {
                    break;
                }
            }
            placed.push((half, at));
            c.spot = Some(at);
        }
    }

    /// `meetsBanner`: whether a figure `half` as wide as its words, its middle at `p`, would meet a banner, drift and all.
    fn meets_banner(&self, p: Pt, half: f64, size: f64) -> bool {
        self.covers.iter().any(|&(_, b)| meets(b, p, half, size))
    }

    /// `pastBanner`: the nearest place clear of the banners for a figure that hangs below what it is about: under the
    /// one it meets or past its side, whichever is nearer.
    fn past_banner(&self, p: Pt, half: f64, size: f64) -> Pt {
        let far = |q: &Pt| (q.x - p.x).abs() + (q.y - p.y).abs();
        self.covers
            .iter()
            .map(|c| c.1)
            .filter(|&b| meets(b, p, half, size))
            .flat_map(|(bx, by, bw, bh)| {
                [
                    Pt::new(p.x, by + bh + size / 2.0 + CUE_DRIFT + CLEAR),
                    Pt::new(bx - half - CLEAR, p.y),
                    Pt::new(bx + bw + half + CLEAR, p.y),
                ]
            })
            .filter(|&q| !self.meets_banner(q, half, size))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(p)
    }

    /// `cueSpot`: the middle of a damage figure `size` px tall, before its drift, whether it hangs below what it is
    /// about, and how far down that is (None: a city's own, which never changes sides). Over the unit that lost the health,
    /// or above a city's whole banner, or over the tile where a unit fell. A figure over a unit or a tile that would
    /// meet a banner goes below instead, under the token there (the victor may hold the fallen's tile by now). Zoomed
    /// out, a city's goes below its seal: above it is the row of its attackers' own figures.
    fn of_cue(&self, c: &Cue, size: f64, cam: &CssCamera) -> (Pt, bool, Option<f64>) {
        let hex_px = HEX_SIZE * cam.zoom;
        let far = hex_px < FAR_HEX_PX;
        let reach = if far {
            PIP_HALF
        } else {
            token_half(hex_px) * 1.85 + 11.0
        };
        let unit = c.unit.and_then(|id| self.units.get(&id));
        let tile = cam.at(world(c.hex));
        let own = self.covers.iter().find(|(hex, _)| *hex == c.hex);
        if let (None, Some((_, own))) = (unit, own) {
            let y = if far {
                own.1 + own.3 + size / 2.0 + CUE_DRIFT
            } else {
                own.1 - size / 2.0 - 5.0
            };
            return (Pt::new(tile.x, y), far, None);
        }
        // Where a unit fell behind a banner, its token was drawn raised: the word goes over that.
        let p = unit.copied().unwrap_or_else(|| {
            let covers: Vec<Rect> = self.covers.iter().map(|c| c.1).collect();
            let up = banner_lift(tile.x, tile.y, token_half(hex_px), hex_px, &covers);
            Pt::new(tile.x, if far { tile.y } else { tile.y - up })
        });
        let y = p.y - hex_px * CUE_LIFT;
        let half = c.text.chars().count() as f64 * size * 0.3;
        let down = self.meets_banner(Pt::new(p.x, y), half, size);
        let under = p.y + reach + size / 2.0 + CUE_DRIFT;
        (
            Pt::new(p.x, if down { under } else { y }),
            down,
            Some(under),
        )
    }
}

/// Whether a figure `half` as wide as its words, its middle at `p`, would meet banner `b`, drift and all.
fn meets((bx, by, bw, bh): Rect, p: Pt, half: f64, size: f64) -> bool {
    p.x + half > bx
        && p.x - half < bx + bw
        && p.y + size / 2.0 > by
        && p.y - size / 2.0 - CUE_DRIFT < by + bh
}

/// The gap left beside a banner (px): exactly on its edge, rounding would sometimes count as touching, and the figure
/// would jump as the view pans.
const CLEAR: f64 = 0.5;
/// How far over a tile's or a unit's centre its damage figure is (hexes).
pub(crate) const CUE_LIFT: f64 = 0.95;

/// What the player has in hand: a banner over the selected or hovered unit fades further (`bannerUnitOverlapAlpha`);
/// own units wear their orders' badges, enemies the selected unit could attack their strength cue, and on the phone
/// its targets their tags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub selected_unit: Option<legatum_core::UnitId>,
    pub selected_city: Option<legatum_core::types::CityId>,
    /// The tile under the mouse.
    pub hover: Option<Hex>,
    /// A touch screen: no hover, and a unit merely behind a banner leaves it whole.
    pub touch: bool,
    /// This turn's order badges (`legatum_client::marks::order_marks`).
    pub badges: Vec<UnitMark>,
    /// The strength cue (`legatum_client::marks::strength_marks`).
    pub strength: Vec<StrengthMark>,
    /// The target tags.
    pub tags: Vec<TargetTag>,
}

impl Focus {
    /// The marks the pieces draw from a set of map marks (with nothing selected, hovered or touched).
    pub fn of_marks(marks: &crate::overlay::Marks) -> Focus {
        Focus {
            badges: marks.badges.clone(),
            strength: marks.strength.clone(),
            tags: marks.tags.clone(),
            ..Focus::default()
        }
    }
}

/// `BANNER_HEALTH_MIN_ALPHA`: a faded banner's bar (and a city's alarm) stays at least this opaque.
pub const BANNER_HEALTH_MIN_ALPHA: f32 = 0.78;

/// How opaque a banner's bar and alarm are (`healthAlpha` in `render.ts`): as the banner at rest (`base`), but a
/// banner faded over a unit behind it (`overlap` under 1) keeps them at least [`BANNER_HEALTH_MIN_ALPHA`].
pub fn health_alpha(base: f32, overlap: f32) -> f32 {
    base * if overlap < 1.0 {
        overlap.max(BANNER_HEALTH_MIN_ALPHA)
    } else {
        1.0
    }
}

impl Focus {
    /// Nothing in hand, on a touch screen.
    pub const TOUCH: Focus = Focus {
        selected_unit: None,
        selected_city: None,
        hover: None,
        touch: true,
        badges: Vec::new(),
        strength: Vec::new(),
        tags: Vec::new(),
    };
}

/// `BANNER_OVERLAP_ALPHA`: a zoomed-in banner with a unit of another tile behind it.
pub const BANNER_OVERLAP_ALPHA: f32 = 0.42;
/// `BANNER_FOCUS_ALPHA`: the unit behind it is selected or hovered.
pub const BANNER_FOCUS_ALPHA: f32 = 0.18;

/// A drawn unit's footprint (`DrawnUnitBox`).
#[derive(Clone, Copy, Debug)]
pub struct UnitBox {
    pub id: legatum_core::UnitId,
    pub pos: Hex,
    pub rect: Rect,
}

/// `unitOverlapRect`: a zoomed-in unit's footprint with its roundel, miniature drop, era plaque and health bar, in
/// CSS px, for token half-width `w` at (`x`, `y`).
pub fn unit_overlap_rect(
    x: f64,
    y: f64,
    w: f64,
    mini: bool,
    military: bool,
    wounded: bool,
) -> Rect {
    let left = (x - w).min(x - w * 0.9 - 10.0);
    let top = (y - w * 1.15).min(y - w * 0.85 - 10.0);
    let right = x + w * 1.35;
    let mut bottom = y + w * 1.3;
    if mini {
        let mut drop = w * 0.8;
        if military {
            let side = units::mini_side(w);
            let py = y + side * 0.4 + side * 0.09 * 0.55;
            drop = drop.max(py + units::plaque_height(w) / 2.0 + 1.5 - (y + w * 1.04 + 3.0));
        }
        bottom = bottom.max(y + w * 1.04 + 3.0 + drop + if wounded { 8.0 } else { 2.0 });
    } else if wounded {
        bottom = bottom.max(y + w * 1.04 + 11.0);
    }
    (left, top, right - left, bottom - top)
}

/// `bannerUnitOverlapAlpha`: how opaque a zoomed-in banner covering `cover` is with `units` drawn. A unit on the
/// city's own tile stands under the banner and never fades it.
pub fn banner_unit_overlap_alpha(
    cover: Rect,
    city_pos: Hex,
    city_selected: bool,
    units: &[UnitBox],
    focus: &Focus,
) -> f32 {
    let mut overlapped = false;
    for u in units.iter().filter(|u| u.pos != city_pos) {
        let r = u.rect;
        if r.0 + r.2 <= cover.0
            || r.0 >= cover.0 + cover.2
            || r.1 + r.3 <= cover.1
            || r.1 >= cover.1 + cover.3
        {
            continue;
        }
        overlapped = true;
        // A touch screen has no hover: only a selected unit behind the banner fades it.
        if Some(u.id) == focus.selected_unit || (!focus.touch && focus.hover == Some(u.pos)) {
            return BANNER_FOCUS_ALPHA;
        }
    }
    if !overlapped || city_selected || focus.touch {
        1.0
    } else {
        BANNER_OVERLAP_ALPHA
    }
}

/// Everything drawn for units, city banners and natural wonders' badges, in the web's order, for this camera, at a
/// moment of a playback (`fx`) or at rest, with what the player has in hand (`focus`); and where the units and
/// banners are. `standing` is the view the units are drawn from: `view`, or with the selected aircraft among them, who
/// is painted on its base but never garrisons it.
#[allow(clippy::too_many_arguments)]
pub fn layout(
    view: &PlayerView,
    standing: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    towns: Option<&CityArt>,
    cam: CssCamera,
    fx: Option<&PieceFx>,
    focus: &Focus,
    wings: &[(legatum_core::types::CityId, String)],
) -> (Vec<Placed>, Spots) {
    layout_inner(
        view, standing, seats, art, towns, cam, fx, focus, wings, None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_cached(
    view: &PlayerView,
    standing: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    towns: Option<&CityArt>,
    cam: CssCamera,
    fx: Option<&PieceFx>,
    focus: &Focus,
    wings: &[(legatum_core::types::CityId, String)],
    cache: &ViewCache,
) -> (Vec<Placed>, Spots) {
    layout_inner(
        view,
        standing,
        seats,
        art,
        towns,
        cam,
        fx,
        focus,
        wings,
        Some(cache),
    )
}

#[allow(clippy::too_many_arguments)]
fn layout_inner(
    view: &PlayerView,
    standing: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    towns: Option<&CityArt>,
    cam: CssCamera,
    fx: Option<&PieceFx>,
    focus: &Focus,
    wings: &[(legatum_core::types::CityId, String)],
    cache: Option<&ViewCache>,
) -> (Vec<Placed>, Spots) {
    let banners = banner_items(view, seats, art, towns, cam, true, fx, cache);
    let mut spots = Spots {
        covers: banners.iter().map(|b| (b.city.pos, b.cover)).collect(),
        ..Spots::default()
    };
    let covers: Vec<Rect> = banners.iter().map(|b| b.cover).collect();
    // The wonders' badges go under everything here, except those a unit would hide.
    let (mut out, badges_over) = wonders::place(
        view,
        art,
        towns,
        cam,
        &covers,
        fx,
        cache.map(|c| c.wonder_tiles.as_slice()),
    );
    let exposed_of = |b: &BannerItem| match cache {
        Some(vc) => vc.city_exposed[b.index],
        None => exposed(view, b.city),
    };
    for b in &banners {
        if let Some((seal, sx, sy, half)) = &b.far {
            out.push(Placed {
                piece: Piece::Seal(seal.clone()),
                x: *sx,
                y: *sy,
                alpha: b.alpha,
                snap_css: false,
            });
            // Under attack: the narrow siege bar under the seal.
            if b.alarmed {
                out.push(Placed {
                    piece: Piece::Bar(BarLook {
                        bar: city_bar(b.city, fx),
                        kind: BarKind::SealSiege,
                        w2: js_round(30f64.max(2.0 * half) * 2.0) as u32,
                        exposed: exposed_of(b),
                        walls_name: String::new(),
                    }),
                    x: *sx,
                    y: sy + half + 2.0,
                    alpha: 1.0,
                    snap_css: false,
                });
            }
        }
    }
    let lift_covers: Vec<Rect> = banners
        .iter()
        .filter(|b| b.far.is_none())
        .map(|b| b.cover)
        .collect();
    let units = &mut spots.units;
    let (drawn, locks) = units_into(
        &mut out,
        units,
        standing,
        seats,
        art,
        cam,
        &lift_covers,
        fx,
        focus,
        cache,
    );
    out.extend(badges_over);
    for b in &banners {
        if let Some((nx, ny)) = b.name {
            out.push(Placed {
                piece: Piece::Name(b.city.name.clone()),
                x: nx,
                y: ny,
                alpha: b.alpha,
                snap_css: false,
            });
        }
    }
    let hex_px = HEX_SIZE * cam.zoom;
    for b in &banners {
        if let Some((_, sx, sy, _)) = &b.far {
            if b.alarmed {
                out.push(Placed {
                    piece: Piece::Alarm(AlarmLook::Seal {
                        r2: js_round(seal_radius(hex_px) * 2.0) as u32,
                    }),
                    x: *sx,
                    y: *sy,
                    alpha: 1.0,
                    snap_css: false,
                });
            }
            continue;
        }
        let Some(look) = &b.look else { continue };
        let selected = focus.selected_city == Some(b.city.id);
        let overlap = banner_unit_overlap_alpha(b.cover, b.city.pos, selected, &drawn, focus);
        out.push(Placed {
            piece: Piece::Banner(look.clone()),
            x: b.x,
            y: b.y,
            alpha: b.alpha * overlap,
            snap_css: true,
        });
        let health = health_alpha(b.alpha, overlap);
        let bar_spot = b.plate.map_or_else(
            || banners::bar_spot(art, look),
            |p| banners::bar_spot_for_plate(p, look),
        );
        if let Some((kind, top, width)) = bar_spot {
            out.push(Placed {
                piece: Piece::Bar(BarLook {
                    bar: city_bar(b.city, fx),
                    kind,
                    w2: js_round(width * 2.0) as u32,
                    exposed: exposed_of(b),
                    walls_name: if kind == BarKind::Siege {
                        walls_name(view, b.city)
                    } else {
                        String::new()
                    },
                }),
                x: b.x,
                y: b.y + top,
                alpha: health,
                snap_css: true,
            });
        }
        if look.siege {
            let (cx, cy, cw, ch) = b.cover;
            out.push(Placed {
                piece: Piece::Alarm(AlarmLook::Banner {
                    w2: js_round(cw * 2.0) as u32,
                    h2: js_round(ch * 2.0) as u32,
                }),
                x: cx,
                y: cy,
                alpha: health,
                snap_css: true,
            });
        }
    }
    // The padlocks of units a rule holds in place, over the banners.
    out.extend(locks);
    wings_into(&mut out, view, seats, &banners, wings, cache);
    // The phone's target tags, over everything: above each target, or above its city's banner.
    tags_into(&mut out, art, cam, &banners, &focus.tags);
    (out, spots)
}

/// `placeTags`: where each tag goes: above its hex, or above a city's banner so the city's name stays readable;
/// when that spot is on another banner or a tag already placed, below the hex, then beside it, then just above or
/// below any banner one of those spots hit. (The phone shell's floating chrome, which the web also keeps clear of,
/// is not known here.)
fn tags_into(
    out: &mut Vec<Placed>,
    art: &PieceArt,
    cam: CssCamera,
    banners: &[BannerItem],
    tags: &[TargetTag],
) {
    let hex_px = HEX_SIZE * cam.zoom;
    let hgt = TAG_H;
    let boxes: Vec<(Hex, Rect)> = banners.iter().map(|b| (b.city.pos, b.cover)).collect();
    let rect = |x: f64, y: f64, w: f64| (x - w / 2.0, y - hgt / 2.0, w, hgt);
    let meet =
        |a: Rect, b: Rect| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
    let mut placed: Vec<Rect> = Vec::new();
    for t in tags {
        let look = TagLook {
            text: t.text.clone(),
            tone: t.tone,
        };
        let w = units::tag_width(art, &look);
        let (px, py) = cam.screen(crate::geom::hex_center(t.hex));
        let above = match boxes.iter().find(|(h, _)| *h == t.hex) {
            Some((_, b)) => (px, b.1 - hgt / 2.0 - 2.0),
            None => (px, py - 14f64.max(hex_px * 0.92)),
        };
        let mut spots = vec![
            above,
            (px, py + 14f64.max(hex_px * 0.62)),
            (px + hex_px * 0.95 + w / 2.0, py),
            (px - hex_px * 0.95 - w / 2.0, py),
        ];
        for s in spots.clone() {
            for (_, k) in &boxes {
                if meet(rect(s.0, s.1, w), *k) {
                    spots.push((s.0, k.1 - hgt / 2.0 - 2.0));
                    spots.push((s.0, k.1 + k.3 + hgt / 2.0 + 2.0));
                }
            }
        }
        let on_banner = |r: Rect| boxes.iter().any(|(_, k)| meet(r, *k));
        let spot = spots
            .iter()
            .find(|s| {
                let r = rect(s.0, s.1, w);
                !on_banner(r) && !placed.iter().any(|k| meet(r, *k))
            })
            .or_else(|| spots.iter().find(|s| !on_banner(rect(s.0, s.1, w))))
            .or(spots.first())
            .copied();
        let Some((x, y)) = spot else { continue };
        placed.push(rect(x, y, w));
        if x < -w || x > cam.w + w || y < -hgt || y > cam.h + hgt {
            continue;
        }
        out.push(Placed {
            piece: Piece::Tag(look),
            x,
            y,
            alpha: 1.0,
            snap_css: true,
        });
    }
}

/// Air-wing furniture on the banner edge, after the banners (`render.ts`, `ownAirByCity`): each own city with
/// aircraft gets its wing badge on the banner's right end, left of an original capital's seal, with its answer this
/// turn (`answers`: each city's badge icon, from `wingMarksFor`).
fn wings_into(
    out: &mut Vec<Placed>,
    view: &PlayerView,
    seats: &Seats,
    banners: &[BannerItem],
    answers: &[(legatum_core::types::CityId, String)],
    cache: Option<&ViewCache>,
) {
    let owned;
    let by_city = match cache {
        Some(vc) => &vc.wings_by_city,
        None => {
            let mut map: HashMap<legatum_core::types::CityId, (u32, bool)> = HashMap::new();
            for a in view.aircraft.iter().filter(|a| a.owner == view.me) {
                let e = map.entry(a.city).or_default();
                e.0 += 1;
                e.1 |= legatum_core::data::is_fighter(a.kind);
            }
            owned = map;
            &owned
        }
    };
    if by_city.is_empty() {
        return;
    }
    let rim = seats.color(view.me).rgb;
    for b in banners {
        let Some(&(count, fighter)) = by_city.get(&b.city.id) else {
            continue;
        };
        let (cx, cy, cw, _) = b.cover;
        let seal = match &b.look {
            Some(look) if look.spec.capital.is_some() => {
                2.0 * banners::capital_seal_radius(look.fs2 as f64 / 2.0) + 2.0
            }
            _ => 0.0,
        };
        out.push(Placed {
            piece: Piece::Wing(WingLook {
                rim,
                fighter,
                count,
                answer: answers
                    .iter()
                    .find(|(c, _)| *c == b.city.id)
                    .map(|(_, icon)| icon.clone()),
            }),
            x: cx + cw - 2.0 - seal,
            y: cy - 4.0,
            alpha: 1.0,
            snap_css: false,
        });
    }
}

/// `placeFarNames`: each name right of its seal, else left, below or above, where it prints over no other seal or
/// name; own and capital cities first.
fn place_far_names(items: &mut [BannerItem], art: &PieceArt, me: PlayerId) {
    let mut taken: Vec<Rect> = items.iter().map(|i| i.cover).collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        let (ca, cb) = (items[a].city, items[b].city);
        (cb.owner == me)
            .cmp(&(ca.owner == me))
            .then((cb.original_capital).cmp(&ca.original_capital))
            .then(cb.population.cmp(&ca.population))
            .then(ca.id.0.cmp(&cb.id.0))
    });
    for k in order {
        let Some((_, fx, fy, half)) = items[k].far else {
            continue;
        };
        let (nw, nh) = banners::name_size(art, &items[k].city.name);
        let (rx, ry) = (half - 3.0, half - 3.0);
        let spots = [
            (fx + rx + nw / 2.0 - 1.0, fy),
            (fx - rx - nw / 2.0 + 1.0, fy),
            (fx, fy + ry + nh / 2.0 - 1.0),
            (fx, fy - ry - nh / 2.0 + 1.0),
        ];
        let free = |r: Rect| {
            taken.iter().enumerate().all(|(j, t)| {
                j == k
                    || r.0 + r.2 + 2.0 <= t.0
                    || t.0 + t.2 + 2.0 <= r.0
                    || r.1 + r.3 + 1.0 <= t.1
                    || t.1 + t.3 + 1.0 <= r.1
            })
        };
        let Some(&(x, y)) = spots
            .iter()
            .find(|s| free((s.0 - nw / 2.0, s.1 - nh / 2.0, nw, nh)))
        else {
            continue;
        };
        items[k].name = Some((x, y));
        let rect = (x - nw / 2.0, y - nh / 2.0, nw, nh);
        taken.push(rect);
        let c = items[k].cover;
        let (x0, y0) = (c.0.min(rect.0), c.1.min(rect.1));
        items[k].cover = (
            x0,
            y0,
            (c.0 + c.2).max(rect.0 + rect.2) - x0,
            (c.1 + c.3).max(rect.1 + rect.3) - y0,
        );
    }
}

/// The unit loop of `draw`: tokens (or pips) by row, a stack fanned out side by side, units in a city below its
/// banner, tokens behind a banner raised so their heads show.
#[allow(clippy::too_many_arguments)]
fn units_into(
    out: &mut Vec<Placed>,
    spots: &mut HashMap<UnitId, Pt>,
    view: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    cam: CssCamera,
    lift_covers: &[Rect],
    fx: Option<&PieceFx>,
    focus: &Focus,
    cache: Option<&ViewCache>,
) -> (Vec<UnitBox>, Vec<Placed>) {
    let mut drawn = Vec::new();
    let mut locks = Vec::new();
    let mut strengths = Vec::new();
    let hex_px = HEX_SIZE * cam.zoom;
    let far = hex_px < FAR_HEX_PX;
    let tw = if far { PIP_HALF } else { token_half(hex_px) };
    let (owned_by_tile, owned_badge_of, owned_cities, owned_order);
    let (by_tile, badge_of, cities, order) = match cache {
        Some(vc) => (
            &vc.unit_by_tile,
            &vc.unit_badge_of,
            &vc.city_hexes,
            vc.unit_order.as_slice(),
        ),
        None => {
            let mut bt: HashMap<Hex, Vec<usize>> = HashMap::new();
            for (i, u) in view.units.iter().enumerate() {
                bt.entry(u.pos).or_default().push(i);
            }
            owned_badge_of = bt.iter().map(|(&k, v)| (k, v[0])).collect();
            for v in bt.values_mut() {
                v.sort_by(|&a, &b| {
                    let (ua, ub) = (&view.units[a], &view.units[b]);
                    ub.military.cmp(&ua.military).then(ua.id.0.cmp(&ub.id.0))
                });
            }
            owned_by_tile = bt;
            owned_cities = view.cities.iter().map(|c| c.pos).collect();
            let mut ord: Vec<usize> = (0..view.units.len()).collect();
            ord.sort_by_key(|&i| view.units[i].pos.r);
            owned_order = ord;
            (
                &owned_by_tile,
                &owned_badge_of,
                &owned_cities,
                owned_order.as_slice(),
            )
        }
    };
    for &i in order {
        let u = &view.units[i];
        let gliding = fx.and_then(|fx| fx.unit_at(u.id));
        let (mut x, mut y) = match gliding.map(|p| cam.at(p)) {
            Some(p) => (p.x, p.y),
            None => cam.screen(crate::geom::hex_center(u.pos)),
        };
        if x < -60.0 || x > cam.w + 60.0 || y < -60.0 || y > cam.h + 60.0 {
            continue;
        }
        let stack = &by_tile[&u.pos];
        if stack.len() > 1 && gliding.is_none() {
            let k = stack.iter().position(|&j| j == i).unwrap_or(0);
            x += if k == 0 { 1.0 } else { -1.0 } * tw * 1.16;
            y += if k == 0 { -1.0 } else { 1.0 } * tw * STACK_LIFT;
        }
        let in_city = cities.contains(&u.pos);
        if in_city {
            if far {
                x += seal_radius(hex_px) * 0.8;
                y += seal_radius(hex_px) * 0.7;
            } else {
                y += hex_px * CITY_UNIT_DROP;
            }
        }
        if !far && !in_city {
            y -= banner_lift(x, y, token_half(hex_px), hex_px, lift_covers);
        }
        spots.insert(u.id, Pt::new(x, y));
        if let Some(fx) = fx {
            let shift = fx.shift(u.id);
            x += shift.x * cam.zoom;
            y += shift.y * cam.zoom;
        }
        let hp = fx.and_then(|fx| fx.unit_hp(u.id)).unwrap_or(u.hp);
        let faction = seats.player_faction(u.owner);
        let strength = focus
            .strength
            .iter()
            .find(|m| m.unit == u.id)
            .map(|m| Chip {
                theirs: m.theirs,
                yours: m.yours,
                neutral: m.neutral,
            });
        if let Some(chip) = strength {
            let (sx, sy) = if far {
                (x + PIP_HALF + 6.0, y - PIP_HALF)
            } else {
                let w = js_round(tw * 2.0) / 2.0;
                (x + w * 0.95 + 5.0, y - w * 0.85 - 5.0)
            };
            strengths.push(Placed {
                piece: Piece::Strength(StrengthLook { chip, far }),
                x: sx,
                y: sy,
                alpha: 1.0,
                snap_css: false,
            });
        }
        if u.occupation_lock.is_some() {
            locks.push(Placed {
                piece: Piece::Lock(js_round(tw * 2.0) as u32),
                x,
                y,
                alpha: 1.0,
                snap_css: false,
            });
        }
        let barbarian = u.owner == PlayerId::BARBARIAN;
        let slug = units::figure_slug(art, u.kind, faction, barbarian);
        if !far {
            let rect = unit_overlap_rect(x, y, tw, slug.is_some(), u.military, u.hp < 100);
            drawn.push(UnitBox {
                id: u.id,
                pos: u.pos,
                rect,
            });
        }
        let color = if barbarian {
            super::ink::atlas::BARB_BLOOD
        } else {
            seats.color(u.owner)
        };
        let piece = if far {
            Piece::Pip(PipLook {
                slug: super::art::unit_art_slug(u.kind, if barbarian { None } else { faction }),
                color: color.rgb,
                ink: seats.ink(u.owner).rgb,
                faction,
                barbarian,
                military: u.military,
                rank: if u.military {
                    rank(u.level, faction)
                } else {
                    0
                },
                hp,
                has_strength: strength.is_some(),
            })
        } else {
            let mine = u.owner == view.me;
            let order = focus.badges.iter().find(|m| m.unit == u.id);
            let badge = if let Some(m) = order {
                Badge::Order(m.mark)
            } else if !mine {
                Badge::None
            } else if u.unsupplied.is_some() {
                Badge::Unsupplied
            } else if let Some(o) = u.standing_order {
                match o {
                    StandingOrder::Heal => Badge::Heal,
                    StandingOrder::AutoFire => Badge::AutoFire,
                    StandingOrder::Sleep => Badge::Sleep,
                }
            } else if u.goto.is_some() {
                Badge::Move
            } else {
                Badge::None
            };
            let tile = {
                let (c, r) = u.pos.to_offset();
                (c >= 0 && r >= 0 && c < view.width && r < view.height)
                    .then(|| view.tiles.get((r * view.width + c) as usize))
                    .flatten()
            };
            Piece::Unit(UnitLook {
                q2: js_round(tw * 2.0) as u32,
                slug,
                icon: unit_icon(u.kind, faction),
                color: if barbarian {
                    super::ink::atlas::BARB_INK.rgb
                } else {
                    color.rgb
                },
                ink: seats.ink(u.owner).rgb,
                faction,
                owner: u.owner.0,
                barbarian,
                military: u.military,
                era: unit_era_tier(u.kind),
                hp,
                rank: if u.military {
                    rank(u.level, faction)
                } else {
                    0
                },
                fortified: u.fortify > 0,
                badge,
                stack: if stack.len() > 2 && badge_of[&u.pos] == i {
                    stack.len().min(255) as u8
                } else {
                    0
                },
                embarked: tile
                    .is_some_and(|t| matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean))),
            })
        };
        out.push(Placed {
            piece,
            x,
            y,
            alpha: 1.0,
            snap_css: false,
        });
    }
    // Draw stronger/weaker marks after all unit roundels and miniatures so an adjacent unit to the right never covers them.
    out.extend(strengths);
    (drawn, locks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faded_banner_keeps_its_bar_at_least_78_percent_opaque() {
        assert_eq!(health_alpha(1.0, 1.0), 1.0);
        assert_eq!(health_alpha(1.0, BANNER_OVERLAP_ALPHA), 0.78);
        assert_eq!(health_alpha(1.0, BANNER_FOCUS_ALPHA), 0.78);
        // A city out of sight is drawn at 0.85: its bar fades with it.
        assert!((health_alpha(0.85, BANNER_FOCUS_ALPHA) - 0.85 * 0.78).abs() < 1e-6);
    }

    #[test]
    fn sizes_follow_the_web_grid() {
        // grid.ts: tokenHalf and sealRadius clamp; cityBannerRise never drops under 18.
        assert_eq!(token_half(10.0), 8.0);
        assert_eq!(token_half(36.0), 36.0 * 0.44);
        assert_eq!(token_half(80.0), 18.0);
        assert_eq!(seal_radius(5.0), 7.0);
        assert_eq!(seal_radius(40.0), 11.0);
        assert_eq!(banner_rise(0.1), 18.0);
        assert_eq!(banner_rise(1.0), 53.0);
    }

    /// A figure steps up from a neighbour's, unless a banner is there: then it goes below its unit. A neighbour that
    /// is not showing holds its place all the same.
    #[test]
    fn a_figure_that_would_step_up_into_a_banner_goes_below_its_unit() {
        let cam = CssCamera {
            center: [0.0, 0.0],
            zoom: 1.2,
            w: 800.0,
            h: 600.0,
        };
        let cue = |unit: u32, text: &str, alpha: f64| Cue {
            hex: Hex::new(0, 0),
            unit: Some(legatum_core::UnitId(unit)),
            text: text.into(),
            tone: legatum_client::combat_fx::Tone::Bad,
            alpha,
            rise: 0.0,
            air: false,
            spot: None,
        };
        let place = |covers: Vec<Rect>, alpha: f64| {
            let units = [(1, 300.0), (2, 320.0)];
            let spots = Spots {
                units: units
                    .map(|(id, x)| (legatum_core::UnitId(id), Pt::new(x, 300.0)))
                    .into(),
                covers: covers.into_iter().map(|r| (Hex::new(9, 9), r)).collect(),
            };
            let mut cues = [cue(1, "\u{2212}35", alpha), cue(2, "Destroyed", 1.0)];
            spots.place(&mut cues, 18.0, &cam);
            cues.map(|c| c.spot.unwrap().y)
        };
        let [first, second] = place(vec![], 1.0);
        assert_eq!(second, first - 18.0);
        assert_eq!(place(vec![], 0.0), [first, second], "nothing jumps");
        // Clear of the first figure, in the way of the second's step.
        let banner = (260.0, first - 70.0, 120.0, 50.0);
        let [kept, moved] = place(vec![banner], 1.0);
        assert_eq!(kept, first);
        assert!(moved > 300.0 + token_half(HEX_SIZE * 1.2), "{moved}");
    }

    /// `cues.test.ts`: whatever fractions of a pixel a banner lies at, a figure below its unit goes the same way,
    /// under it or past the side it is nearer: it never jumps as the view pans.
    #[test]
    fn a_figure_past_a_banner_does_not_jump_as_the_view_pans() {
        let (size, half) = (13.0, 9.0 * 13.0 * 0.3);
        for i in 0..4000 {
            let (x, y) = (385.3 + i as f64 * 0.0371, 380.7 + i as f64 * 0.0259);
            let spots = Spots {
                covers: vec![(Hex::new(9, 9), (x, y, 151.4, 40.3))],
                ..Spots::default()
            };
            for (way, dx, dy) in [(0.0, 60.0, 45.0), (-1.0, -25.0, 20.0), (1.0, 176.0, 20.0)] {
                let from = Pt::new(x + dx, y + dy);
                let at = spots.past_banner(from, half, size);
                let went = if (at.x - from.x).abs() < 1.0 {
                    0.0
                } else {
                    (at.x - from.x).signum()
                };
                assert_eq!(went, way, "{i}: {dx}, {dy}");
            }
        }
    }

    /// Zoomed right in, a big town's banner stands so high that it is on screen while its city is far below.
    #[test]
    fn a_banner_stays_while_any_of_it_is_on_screen() {
        let (w, h) = (390.0, 844.0);
        for zoom in [0.62, 1.0, 2.4] {
            for scale in [0.5, 1.0] {
                let hex_px = HEX_SIZE * zoom;
                let rise = banner_rise(scale) * hex_px / HEX_SIZE;
                // The banner's lower edge is just inside the screen's.
                let py = h + rise - 1.0;
                assert!(!banner_off_screen(200.0, py, w, h, hex_px, scale));
                assert!(banner_off_screen(200.0, py + 200.0, w, h, hex_px, scale));
            }
        }
        // Where the fixed 120 px dropped it.
        assert!(banner_rise(1.0) * 2.4 > 120.0);
    }

    #[test]
    fn a_token_behind_a_banner_rises_only_as_far_as_the_web_lets_it() {
        let banner = (90.0, 80.0, 60.0, 30.0);
        // Under the banner: lifted to its top, capped at 0.8 of a hex.
        assert_eq!(banner_lift(100.0, 100.0, 15.0, 43.2, &[banner]), 20.0);
        assert_eq!(banner_lift(100.0, 100.0, 15.0, 20.0, &[banner]), 16.0);
        // Clear of it, beside or below: no lift.
        assert_eq!(banner_lift(200.0, 100.0, 15.0, 43.2, &[banner]), 0.0);
        assert_eq!(banner_lift(100.0, 120.0, 15.0, 43.2, &[banner]), 0.0);
    }

    #[test]
    fn a_banner_fades_over_a_unit_behind_it_as_on_the_web() {
        // bannerOrder.test.ts's cases for bannerUnitOverlapAlpha.
        let cover = (100.0, 100.0, 80.0, 30.0);
        let city = Hex::from_offset(5, 5);
        let behind = UnitBox {
            id: legatum_core::UnitId(7),
            pos: Hex::from_offset(5, 4),
            rect: (120.0, 110.0, 30.0, 30.0),
        };
        let mouse = Focus::default();
        let touch = Focus {
            touch: true,
            ..mouse.clone()
        };
        let alpha = |units: &[UnitBox], selected: bool, focus: &Focus| {
            banner_unit_overlap_alpha(cover, city, selected, units, focus)
        };
        assert_eq!(alpha(&[], false, &mouse), 1.0);
        assert_eq!(alpha(&[behind], false, &mouse), BANNER_OVERLAP_ALPHA);
        // The city itself selected keeps its banner whole; so does a touch screen with nothing in hand.
        assert_eq!(alpha(&[behind], true, &mouse), 1.0);
        assert_eq!(alpha(&[behind], false, &touch), 1.0);
        // The unit hovered (never on a touch screen) or selected fades it further.
        let hovered = Focus {
            hover: Some(behind.pos),
            ..mouse.clone()
        };
        assert_eq!(alpha(&[behind], false, &hovered), BANNER_FOCUS_ALPHA);
        let hovered_touch = Focus {
            touch: true,
            ..hovered.clone()
        };
        assert_eq!(alpha(&[behind], false, &hovered_touch), 1.0);
        let selected = Focus {
            selected_unit: Some(behind.id),
            ..touch.clone()
        };
        assert_eq!(alpha(&[behind], false, &selected), BANNER_FOCUS_ALPHA);
        // A unit on the city's own tile, or clear of the cover, never fades it.
        let garrison = UnitBox {
            pos: city,
            ..behind
        };
        let beside = UnitBox {
            rect: (190.0, 100.0, 20.0, 20.0),
            ..behind
        };
        assert_eq!(alpha(&[garrison, beside], false, &hovered), 1.0);
    }

    #[test]
    fn a_units_footprint_reaches_down_to_its_plaque() {
        // unitOverlapRect: a plain token, a wounded one, and a military miniature with its era plaque.
        assert_eq!(
            unit_overlap_rect(100.0, 100.0, 10.0, false, false, false),
            (81.0, 81.5, 32.5, 31.5)
        );
        let wounded = unit_overlap_rect(100.0, 100.0, 10.0, false, false, true).3;
        assert!((wounded - 39.9).abs() < 1e-9);
        let (_, _, _, h) = unit_overlap_rect(100.0, 100.0, 10.0, true, true, false);
        assert!(h > wounded);
    }

    #[test]
    fn ranks_six_only_for_sparta() {
        assert_eq!(rank(3, None), 3);
        assert_eq!(rank(6, Some(Faction::Sparta)), 6);
        assert_eq!(rank(6, Some(Faction::Rome)), 0);
        assert_eq!(rank(0, None), 0);
    }
}
