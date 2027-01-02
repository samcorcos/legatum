//! The tabletop: one seat's known land as a real board, seen from wherever the player looks.
//!
//! The host sends rows of what the seat sees (`packets`), the paintings and the packs of solid models, and asks for
//! frames. Of a hex the seat has not explored it knows only a built wonder the seat is told of, so nothing drawn
//! can tell of the land there.

mod afloat;
mod bridges;
mod campfire;
mod caravans;
pub mod cast;
mod cliff;
mod close;
mod close_units;
mod crops;
mod deposits;
mod dust;
mod finish;
mod fish;
mod flags;
mod flight;
mod gpu;
mod ground;
mod growth;
mod idle;
mod kinds;
mod land;
mod landmarks;
mod lean;
mod light;
mod lone;
mod march;
mod models;
pub mod pack;
pub mod packets;
mod pages;
pub mod peaks;
mod plan;
mod relief;
mod rings;
pub mod scatter;
mod settling;
mod shoreline;
mod spray;
pub mod towns;
mod unveil;
mod walls;
mod warm;
#[cfg(test)]
mod warmed;
mod wind;
mod windows;
mod wonders;
pub mod works;

use crate::{forest, geom, noise, view::View};
use glam::Mat4;
use landmarks::{Landmark, Place};
use legatum_core::data::unit_class;
use legatum_core::types::{ImprovementKind, PlayerId, Terrain, UnitClass, UnitKind};
use models::{Crowd, Models, Stand};
use packets::{City, Improvement, Sight, Site, Unit};
use scatter::Tree;
use settling::{Kind, Settling};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::FRAC_PI_3;
use std::sync::LazyLock;
use wgpu::{
    BindGroup, BindingResource, BufferUsages, Color, CommandEncoder, Device, LoadOp, Operations,
    Queue, StoreOp, TextureFormat, TextureUsages, TextureView,
};

/// The sides a hex's road leaves by, a bit for each, and how far it strays from the middle ([`scatter::strays`]).
type Way = (u8, [f32; 2]);
/// A work's model, whether its hex was sea, its roads, the borders it minds ([`works::swings`]) and its river sides.
/// Then the towns next door with their size then, and how it stands.
type Turned = (
    (&'static str, bool, Way, u8, u8),
    Vec<(u32, f32)>,
    works::Placed,
);

/// How far from its middle a hex may colour the ground, to each side: the hexes that `grounds_at` in ground.wgsl weighs lie
/// up to 62.4 units off, the edges wander by 13, and a stroke takes its colour from up to 8.5 units aside.
const GROUND_REACH: f32 = 85.;
/// The middle tone of the fog of war (`fog` in ground_shared.wgsl), past the end of its floor.
const FOG: Color = Color {
    r: 0.85,
    g: 0.81,
    b: 0.73,
    a: 0.,
};

/// Added to the clip of an aircraft that has left its stand ([`Pose::read`]).
const ALOFT: f32 = 8.;
/// Numbers in a row of [`Board::pose_units`].
pub const POSE: usize = 17;

/// `Board` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    view: [f32; 16],
    sun_view: [f32; 16],
    back: [f32; 16],
    eye: [f32; 3],
    seconds: f32,
    sun: [f32; 3],
    shadow_texel: f32,
    reach: [f32; 4],
    marks: [f32; 4],
    empire: [f32; 4],
    near: [f32; 4],
    windows: [[f32; 4]; windows::MOST],
}

struct Light {
    uniform: wgpu::Buffer,
    /// With the sun's picture, and without it, for the pass that makes it.
    lit: BindGroup,
    blind: BindGroup,
    shadow: wgpu::Texture,
    dark: TextureView,
    casters: light::Casters,
    lit_layout: wgpu::BindGroupLayout,
    blind_layout: wgpu::BindGroupLayout,
    low: bool,
}

pub struct Board {
    land: land::Land,
    pages: pages::Pages,
    ground: ground::Ground,
    models: Models,
    finish: finish::Finish,
    fish: fish::Fish,
    flags: flags::Flags,
    afloat: afloat::Afloat,
    rings: rings::Rings,
    spray: spray::Spray,
    /// The waterfalls in view, for their spray.
    falls: Vec<spray::Falls>,
    /// The windows that tall towns open for the pieces they would hide.
    windows: windows::Windows,
    /// The turning propellers in view.
    discs: flight::Discs,
    campfires: campfire::Campfires,
    /// The fires of the Barbarian Camps in view and in sight.
    fires: Vec<campfire::Fire>,
    light: Light,
    view: Option<View>,
    /// Left, top, width and height of the page's marks.
    marks: [f32; 4],
    /// Pages of marks painted ahead of the zoom that shows them, each with its place, and the one whose parts are coming in.
    kept_pages: [Option<([wgpu::Texture; 2], [f32; 4])>; 2],
    coming_page: Option<wgpu::Texture>,
    /// How far the map has gone over to the Empire map ([`Self::set_empire`]).
    empire: [f32; 4],
    cities: Vec<City>,
    /// Only the replacements of standing towns whose new pack is still on its way.
    waiting_towns: Vec<WaitingTown>,
    improvements: Vec<Improvement>,
    /// What each hex is tilled for: 0 nothing, 1 a farm, 2 a watered farm, 3 grazing.
    fields: Vec<u8>,
    /// Where a work lies pillaged.
    burnt: BTreeSet<u32>,
    sites: Vec<Site>,
    landmarks: Vec<Landmark>,
    /// Where a piece stands on each built wonder whose pack is here.
    places: BTreeMap<String, Place>,
    /// The six road edges of each hex.
    roads: Vec<u8>,
    borders: Vec<u8>,
    units: Vec<Unit>,
    poses: Vec<Pose>,
    /// Peak displacement from rest and snapped hex attack direction of each ground unit while off its rest, plus strike
    /// heading tracking, so neither a mid-lunge blow nor an easing heading can flip a co-located partner's passing side
    /// (`Board::feet`).
    lunged: BTreeMap<u32, Lunge>,
    caravans: caravans::Caravans,
    /// The clock at the last frame.
    drawn: f32,
    /// Highest idle frame rate requested by a visible model. Rebuilt during each draw.
    ambient: u8,
    /// What has just been built and still has its dust, that dust, and whether the last frame showed any of it.
    settling: Settling,
    /// The towns laid out for a near view (`close.rs`).
    closeups: BTreeMap<u32, close::Closeup>,
    /// Towns that come near are laid out a step a frame, so that none of them holds up a picture. Off, all are there at once.
    pub spread: bool,
    /// The one that is under way, whether more are to come, and what the last frame did for them.
    coming: Option<close::Coming>,
    more_to_come: bool,
    pub close_work: close::Work,
    /// A pack came in since the last frame, which is work enough for the next.
    took_in: bool,
    /// A marks page finished uploading since the last frame, which already submitted mipmap passes.
    marks_uploaded: bool,
    /// The units seen from close by and the finer packs of all that has one (`close_units.rs`), and whether anything may show from close
    /// by. Off, those packs are neither fetched nor drawn.
    pub close_ups: bool,
    /// Opt-in Beta setting: render infantry and cavalry as multi-figure squads (`set_unit_squads`). Default off.
    unit_squads: bool,
    close_units: close_units::CloseUnits,
    dust: Vec<dust::Cloud>,
    /// The towns that have changed and the works that were there before, which show until the dust hides them.
    outgrown: BTreeSet<u32>,
    /// Streets under the old Medieval town until its buildings change under the dust.
    old_yards: BTreeMap<u32, OldYard>,
    replaced: BTreeMap<u32, Option<(Work, f32)>>,
    rising: bool,
    /// What grows on each hex, and the hexes that have to be planted again.
    growth: Vec<Growth>,
    bare: BTreeSet<u32>,
    /// The ground the land works cover, once their pack is here.
    feet: Option<works::Feet>,
    /// The ground round each kind of land work: the same all game.
    trodden: Vec<[u8; 4]>,
    works: BTreeMap<u32, Work>,
    /// Cached ground height for each standing work, cleared whenever works or ground heights change.
    work_z: BTreeMap<u32, f32>,
    /// Cached center and slope factor of every known hill and mountain tile for `wanted_pages`.
    steep: Vec<([f32; 2], f32)>,
    /// How a work is laid out and which way it faces on a hex with these roads. The rivers by it count too, so new ones empty its
    /// place.
    turns: BTreeMap<u32, Turned>,
    /// The lots of each town pack that is here.
    lots: BTreeMap<String, Vec<plan::Lot>>,
    /// How each town is laid out. New water by it empties its place, as with `turns`.
    towns: BTreeMap<u32, Town>,
    /// Every place there is for an early town on its hex. Growth, roads and Walls only choose from it, so it is kept until the shore by
    /// it changes.
    layouts: BTreeMap<u32, plan::village::Layout>,
    /// The towns to put together once the land lies still: laid out anew, or with other ground under their feet.
    unbuilt: BTreeSet<u32>,
    /// The ground that pieces take of each large town, and which of its places make way for them.
    taken: BTreeMap<u32, Vec<plan::Taken>>,
    cleared: BTreeMap<u32, Vec<usize>>,
    /// Whether the ground under a town is worn in other places than what was sent.
    worn_anew: bool,
    bridges: Vec<bridges::Bridge>,
    bridges_changed: bool,
    /// Until all the ground in sight of a new map has been painted once. The player waits for that, so it is painted faster.
    opening: bool,
    /// Whether what stands on the land has changed since [`Self::settle`].
    unsettled: bool,
    /// Whether this seat's land is still to be drawn for the first time.
    unseen: bool,
    hexes_changed: bool,
    /// What the shader is told of each hex, and which of them still come out of the fog.
    hexes: Vec<[u16; 4]>,
    unveil: unveil::Unveil,
    deposits_tried: bool,
    shown: [ground::Shown; 2],
    crowds: [Crowd; 2],
}

/// The solid land work on a hex.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Work {
    model: &'static str,
    turn: f32,
    over: [f32; 2],
    mirrored: bool,
    pillaged: bool,
}

impl Work {
    fn placed(&self) -> works::Placed {
        (self.model, self.turn, self.over)
    }
}

struct WaitingTown {
    city: City,
    /// This change was already there in the turn we went back to.
    quiet: bool,
}

/// The yard layer carries a signed distance to the edge of Medieval paving.
const COBBLES: u16 = 128;
/// `SIGHT_EDGE` in ground_shared.wgsl: set on a known hex whose live-vision state differs from any known neighbour.
const SIGHT_EDGE: u16 = 256;
type OldYard = (usize, Vec<[u8; 4]>);

/// One town as it is laid out: what that follows from, the plan, and the map of its ground (`works::yard`).
struct Town {
    of: Look,
    /// The land under it has changed since.
    stale: bool,
    plan: plan::Plan,
    furniture: Vec<(&'static str, plan::Place)>,
    roofs: Vec<[f32; 3]>,
    yard: Vec<[u8; 4]>,
}

/// What a town's plan goes by: its look, age, size, Walls, roads, the sides that are shut, and its people if it is an early one.
type Look = (String, usize, u8, u8, u8, u8, Option<u8>);

/// Whether only the height of its Walls, or how far they have come, sets two towns apart. Both are laid out alike.
fn same_but_walls(a: &Look, b: &Look) -> bool {
    (a.3 > 0) == (b.3 > 0) && (&a.0, a.1, a.2, a.4, a.5, a.6) == (&b.0, b.1, b.2, b.4, b.5, b.6)
}

/// Where the page puts the first of two in a town, from the middle; the other stands opposite (`townStack` in grid.ts). The widest
/// base and a walker's have room there.
const PAIR: [f32; 2] = [13.6, -7.85];
/// Half as wide as the ground one on foot takes there.
const ON_FOOT: f32 = 10.9;
/// And as wide as one on horseback does.
const ON_HORSE: f32 = 15.7;
/// Where it puts the aircraft shown over a town in which one unit stands, who has the second of those two places then, and where
/// if two stand there (`townStack`).
const AIR_BESIDE: [f32; 2] = [20.59, -11.89];
const AIR_BESIDE_HEADING: f32 = 1.52; // AIR_BESIDE_HEADING in grid.ts.
const AIR_BEHIND: [f32; 2] = [-27.6, -24.5];
const APART: f32 = 15.7;
/// Where it rests siege gear in a town, for one alone and for the first of two (`gearSpot` in unitPoses.ts).
const GEAR_ALONE: [f32; 2] = [22.5, 12.];
const GEAR_PAIRED: [f32; 2] = [2., 24.5];
/// How far a lunge goes on foot (`lungeAmount` in combatFx.ts), and how much room whoever shares a town leaves it.
const LUNGE: f32 = 25.;
const PASS: f32 = 18.;
/// How far from its owner gear stands before a small town: clear of a rider's base.
const GEAR_OFF: f32 = 26.;

/// How far behind the middle of a small town it stands while the units stand before the houses.
const AIR_BACK: f32 = 14.;
/// The same on open ground (`pieceOffset` in grid.ts and `gearSpot` in unitPoses.ts).
const OPEN_PAIR: [f32; 2] = [16.7, -4.32];
const OPEN_GEAR_ALONE: [[f32; 2]; 2] = [[20., 5.], [23., 6.]];
const OPEN_GEAR_PAIRED: [[f32; 2]; 2] = [[14., 17.], [5., 21.]];
/// A War Elephant with siege gear stands aside for it (`ELEPHANT_ASIDE` and `ELEPHANT_GEAR`). Only a base so wide is one.
const ELEPHANT: f32 = 18.5;
const ELEPHANT_ASIDE: [f32; 2] = [-6., -4.];
const ELEPHANT_GEAR: [f32; 2] = [23., 13.2];
/// Half as wide as siege gear, and the room a piece on open ground has to the nearest building.
const GEAR_WIDE: f32 = 11.5;
/// The widest base of a unit, and that of an aircraft.
const WIDEST: f32 = 20.;
const AIR_WIDE: f32 = 13.;
const BERTH: f32 = 1.5;

/// Who stands in a large town, or on a hex beside one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Garrison {
    /// How many there are, without the aircraft shown over a town.
    units: u32,
    /// Their widest base.
    base: f32,
    /// The base of that aircraft.
    air: Option<f32>,
    wings: Option<plan::Wings>,
    gear: bool,
}

impl Garrison {
    /// The ground it takes: the middle of the town, and whatever it needs past that.
    fn takes(&self) -> Vec<plan::Taken> {
        let [x, y] = PAIR;
        let mut all = match (self.units, self.air) {
            (0, _) => vec![],
            (1, None) => vec![plan::Taken::ground([0.; 2], self.base)],
            (1, Some(_)) => vec![plan::Taken::ground([-x, -y], self.base)],
            _ => vec![
                plan::Taken::ground(PAIR, self.base),
                plan::Taken::ground([-x, -y], self.base),
            ],
        };
        if let Some(air) = self.air {
            let at = match self.units {
                0 => [0.; 2],
                1 => AIR_BESIDE,
                _ => AIR_BEHIND,
            };
            // Reserve the final outline throughout the turn so towers stay put.
            let mut wings = self.wings;
            if self.units == 1
                && let Some(w) = &mut wings
            {
                w.heading = AIR_BESIDE_HEADING;
            }
            all.push(plan::Taken::aircraft(at, air, wings));
        }
        if !all.is_empty() {
            all.push(plan::Taken::ground([0.; 2], plan::PARADE));
        }
        if self.gear {
            let alone = self.units < 2 && self.air.is_none();
            let at = if alone { GEAR_ALONE } else { GEAR_PAIRED };
            all.push(plan::Taken::ground(at, GEAR_WIDE));
        }
        all
    }

    /// All the ground that anybody in a large town may ever take, and all that those on the hexes round it may, each with how
    /// many of them need it.
    fn ever_takes() -> &'static [Vec<(plan::Taken, f32)>; 2] {
        static ALL: LazyLock<[Vec<(plan::Taken, f32)>; 2]> = LazyLock::new(|| {
            let airs = [None, Some(AIR_WIDE)];
            let all = (0..3).flat_map(|units| airs.map(|air| (units, air)));
            let all = all.flat_map(|(units, air)| {
                [false, true].map(|gear| Garrison {
                    units,
                    base: WIDEST,
                    air,
                    wings: None,
                    gear,
                })
            });
            let beside = |g: Garrison| {
                (0..6).flat_map(move |e| {
                    let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                    g.takes_beside([geom::HEX_W * cos, geom::HEX_W * sin])
                })
            };
            let all: Vec<_> = all.filter(|g| g.units > 0 || g.air.is_some()).collect();
            let own: Vec<_> = all.iter().flat_map(|g| g.takes()).collect();
            let land = all.iter().filter(|g| g.air.is_none());
            let beside: Vec<_> = land.flat_map(|g| beside(*g)).collect();
            [own, beside].map(|all| {
                let mut each: Vec<(plan::Taken, f32)> = vec![];
                for taken in all {
                    match each.iter_mut().find(|(t, _)| *t == taken) {
                        Some((_, times)) => *times += 1.,
                        None => each.push((taken, 1.)),
                    }
                }
                each
            })
        });
        &ALL
    }

    /// The ground it takes on an open hex, whose middle is `from` the town's.
    fn takes_beside(&self, from: [f32; 2]) -> Vec<plan::Taken> {
        let mut all = vec![];
        let mut take = |[x, y]: [f32; 2], wide| {
            all.push(plan::Taken::ground(
                [from[0] + x, from[1] + y],
                wide + BERTH,
            ));
        };
        let two = self.units > 1;
        if two {
            take(OPEN_PAIR, self.base);
            take(OPEN_PAIR.map(|v| -v), self.base);
        } else if self.units == 1 {
            take([0.; 2], self.base);
        }
        if self.gear {
            let spots = if two {
                OPEN_GEAR_PAIRED
            } else {
                OPEN_GEAR_ALONE
            };
            spots.into_iter().for_each(|at| take(at, GEAR_WIDE));
            if !two && self.base > ELEPHANT {
                take(ELEPHANT_ASIDE, self.base);
                take(ELEPHANT_GEAR, GEAR_WIDE);
            }
        }
        all
    }
}

/// The pack that a town, once put together, has to itself.
fn built_town(tile: u32) -> String {
    format!("city-{tile}")
}

/// What a town looked like before it changed, while the dust does not hide it yet.
fn old_town(tile: u32) -> String {
    format!("old-town-{tile}")
}

/// The same for the rings round it that come from `towns::WORKS`.
fn built_walls(tile: u32) -> String {
    format!("walls-{tile}")
}

/// Those rings before the town changed.
fn old_walls(tile: u32) -> String {
    format!("old-walls-{tile}")
}

/// Nearest of the six hex-side unit directions.
fn snap_hex([e, s]: [f32; 2]) -> [f32; 2] {
    let (sin, cos) = ((s.atan2(e) / FRAC_PI_3).round() * FRAC_PI_3).sin_cos();
    [cos, sin]
}

/// Per-unit displacement and strike-heading state tracked by [`Board::track_lunges`].
#[derive(Clone, Copy)]
struct Lunge {
    /// Peak displacement from rest and snapped hex direction while displaced (`far > 0.01`).
    held: Option<(f32, [f32; 2])>,
    /// Last `strike` frame's `(share, heading, settled)` so an easing heading is not trusted before it settles.
    strike: Option<(f32, f32, bool)>,
}

/// Squares of land that [`Board::get_ready`] works out at a time, and after them hexes that it plants.
const STEP: [usize; 2] = [400, 32];

/// Batches of ground painted for one picture while a new map opens and its view stands still.
const OPENING: usize = 3;

/// Where one unit stands in a frame, and what it is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    unit: usize,
    home: u32,
    at: [f32; 2],
    heading: f32,
    turned: f32,
    clip: Option<&'static str>,
    share: f32,
    /// Units it has walked since it set off.
    rolled: f32,
    /// After a win the page counts individual steps, even for a pack taking two per hex.
    advancing: bool,
    /// Milliseconds left until a blow interrupts this road.
    closing: Option<f32>,
    /// Number of steps on this road.
    steps: f32,
    fade: f32,
    /// How much further it has gone on its road than its steps show, in hexes: a crew bends and gets up in its own time.
    ahead: f32,
    /// Where its siege gear stands, if it has any.
    gear: [f32; 2],
    /// Its place without the lunge it makes or the blow it takes, but with any step aside for another.
    rest: [f32; 2],
    /// Of an aircraft that has left its stand.
    air: Option<flight::Air>,
    /// How far it leans east and south for each unit of its height, from a blow, a shot of its own or a turn.
    lean: [f32; 2],
}

impl Pose {
    /// Unit, tile, place, heading, share of the turn to it, clip, how far through, of how much, distance rolled, fade, the
    /// place of its siege gear, its own without a lunge or a blow, and how it leans.
    ///
    /// An aircraft in the air has [`ALOFT`] more for its clip. It covers no ground, so of how much says how high its stand would
    /// be, and the distance rolled how far it banks. It doesn't lean. A march has [`Pose::ahead`] in place of the fade, unless its
    /// clip is below zero: then it fades, as it does for whoever goes aboard a boat and for the boat itself.
    fn read(row: &[f32; POSE]) -> Option<Self> {
        let &[
            unit,
            home,
            x,
            y,
            heading,
            turned,
            clip,
            done,
            total,
            rolled,
            fade,
            gear_x,
            gear_y,
            rest_x,
            rest_y,
            lean_x,
            lean_y,
        ] = row;
        let whole = |v: f32| v >= 0. && v.fract() == 0.;
        if !row.iter().all(|v| v.is_finite()) || !whole(unit) || !whole(home) {
            return None;
        }
        let boards = clip < 0.;
        let clip = clip.abs();
        let air = (clip >= ALOFT).then_some(flight::Air {
            height: total.clamp(-100., 400.),
            roll: rolled,
            shown: 1. - fade.clamp(0., 1.),
        });
        let clip = if air.is_some() { clip - ALOFT } else { clip };
        let advancing = clip == 6.; // 5 is also a strike. Air clips start at 8.
        let closing = (clip == 7.).then_some(rolled);
        let (clip, share) = match clip {
            0. => (None, 0.),
            1. | 6. | 7. if total > 0. && air.is_none() => (Some("march"), done / total),
            2. | 5. => (Some("strike"), done),
            3. => (Some("hit"), done),
            4. => (Some("fall"), done),
            _ => return None,
        };
        let marches = clip == Some("march");
        if boards && !marches {
            return None;
        }
        Some(Self {
            unit: unit as usize,
            home: home as u32,
            at: [x, y],
            heading,
            turned: turned.clamp(0., 1.),
            clip,
            share: share.clamp(0., 1.),
            rolled: if closing.is_some() { 0. } else { rolled },
            advancing,
            closing,
            steps: total,
            fade: if marches && !boards {
                0.
            } else {
                fade.clamp(0., 1.)
            },
            ahead: if marches && !boards { fade } else { 0. },
            gear: [gear_x, gear_y],
            rest: [rest_x, rest_y],
            air,
            lean: [lean_x, lean_y].map(|v| v.clamp(-0.5, 0.5)),
        })
    }

    /// Match the road clock before computing either the bridge lift or the pose shared by the figure and its shadow.
    fn for_gait(mut self, gait: Option<&march::Gait>) -> Self {
        if !gait.is_some_and(|g| g.feet.first().is_some_and(|f| f.twice)) {
            self.closing = None;
        } else if self.advancing {
            self.steps *= 0.5;
        }
        self
    }

    /// How far a lost boat or siege gear so high, on a base so wide, has gone down into the sea or the ground: slowly at first, so
    /// that it is seen to lie there, and at last out of sight on a slope too. Every other piece fades where it lies, all of it at
    /// once: sunk by degrees, its stand goes first, and legs, shields and spears stick out last.
    fn sunk(&self, high: f32, base: f32) -> f32 {
        if self.clip != Some("fall") {
            return 0.;
        }
        self.fade * self.fade * (high + base / 2.)
    }

    /// How much of it shows. A lost boat or siege gear (`heavy`) stays whole and goes down. One that only goes out of sight fades.
    fn shows(&self, heavy: bool) -> u8 {
        if heavy && self.clip == Some("fall") {
            u8::MAX
        } else {
            models::shows(1. - self.fade)
        }
    }

    /// How much of a bridge's lift it takes. A river may wander close to where a wide piece rests: there it stands on the
    /// ground, and is lifted only as it sets off, or as it lunges or is struck well away from every place to rest.
    fn lifted(&self, width: i32) -> f32 {
        if self.clip == Some("march") {
            let gone = self.share * self.steps + self.ahead;
            // One that has arrived may still be getting up.
            if self.ahead == 0. || gone < self.steps - 1e-3 {
                return relief::smooth(0., 0.15, gone.min(self.steps - gone));
            }
        }
        let [a, b] = geom::center(self.home as i32 % width, self.home as i32 / width);
        relief::smooth(20., 26., (self.at[0] - a).hypot(self.at[1] - b))
    }

    /// Which way it faces, the short way round from how it rests.
    fn turn(&self, rest: f32) -> f32 {
        use std::f32::consts::{PI, TAU};
        rest + ((self.heading - rest + PI).rem_euclid(TAU) - PI) * self.turned
    }
}

impl Light {
    fn new(
        d: &Device,
        uniform: wgpu::Buffer,
        lit: wgpu::BindGroupLayout,
        blind: wgpu::BindGroupLayout,
        low: bool,
    ) -> Self {
        let side = light::shadow_side(low);
        let picture = gpu::Picture {
            label: "sun",
            size: [side, side, 1],
            mips: 1,
            samples: 1,
            format: gpu::DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        };
        let shadow = picture.make(d);
        let dark = shadow.create_view(&Default::default());
        let casters = light::Casters::new(d, &blind, &dark, side);
        let whole = uniform.as_entire_binding();
        let resources = [
            whole.clone(),
            BindingResource::TextureView(&dark),
            BindingResource::Sampler(&gpu::comparing(d)),
            BindingResource::TextureView(&casters.maps[1]),
            BindingResource::Sampler(&gpu::sampler(d, wgpu::AddressMode::ClampToEdge, 1)),
        ];
        Self {
            lit: gpu::bind(d, &lit, &resources),
            blind: gpu::bind(d, &blind, &[whole]),
            uniform,
            shadow,
            dark,
            casters,
            lit_layout: lit,
            blind_layout: blind,
            low,
        }
    }
}

impl Board {
    pub fn new(d: &Device, format: TextureFormat) -> Self {
        Self::with_quality(d, format, false)
    }

    /// Start at the saved quality without first allocating a full-size shadow map on Low.
    pub fn with_quality(d: &Device, format: TextureFormat, low: bool) -> Self {
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("board"),
            size: size_of::<Uniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let board = gpu::uniform(uniform.size());
        let flat = wgpu::TextureViewDimension::D2;
        let sun = gpu::texture(wgpu::TextureSampleType::Depth, flat, false);
        let lit = gpu::layout(
            d,
            &[board, sun, gpu::COMPARING, gpu::float(flat), gpu::FILTERING],
        );
        let blind = gpu::layout(d, &[board]);
        let ground = ground::Ground::new(d, &lit, &blind);
        Self {
            models: Models::new(d, &lit, &blind, &ground.layouts),
            fish: fish::Fish::new(d, &lit, &ground.layouts),
            flags: flags::Flags::new(d, &lit),
            afloat: afloat::Afloat::new(&lit, &ground.layouts),
            rings: rings::Rings::new(&lit, &ground.layouts),
            ground,
            finish: finish::Finish::new(d, &lit, format),
            spray: spray::Spray::new(d, &lit),
            discs: flight::Discs::new(d, &lit),
            falls: vec![],
            windows: Default::default(),
            campfires: campfire::Campfires::new(d, &lit),
            fires: vec![],
            light: Light::new(d, uniform, lit, blind, low),
            land: Default::default(),
            pages: Default::default(),
            view: None,
            marks: [0.; 4],
            kept_pages: [None, None],
            coming_page: None,
            empire: [0.; 4],
            cities: vec![],
            waiting_towns: vec![],
            improvements: vec![],
            fields: vec![],
            burnt: BTreeSet::new(),
            sites: vec![],
            landmarks: vec![],
            places: BTreeMap::new(),
            roads: vec![],
            borders: vec![],
            units: vec![],
            poses: vec![],
            lunged: BTreeMap::new(),
            caravans: Default::default(),
            drawn: 0.,
            ambient: 0,
            settling: Settling::default(),
            closeups: BTreeMap::new(),
            spread: false,
            coming: None,
            more_to_come: false,
            close_work: Default::default(),
            took_in: false,
            marks_uploaded: false,
            close_ups: true,
            unit_squads: false,
            close_units: Default::default(),
            dust: Vec::new(),
            outgrown: BTreeSet::new(),
            old_yards: BTreeMap::new(),
            replaced: BTreeMap::new(),
            rising: false,
            growth: vec![],
            bare: BTreeSet::new(),
            feet: None,
            trodden: vec![[255, 0, 255, 0]; works::YARDS * (works::YARD * works::YARD) as usize],
            works: BTreeMap::new(),
            work_z: BTreeMap::new(),
            steep: vec![],
            turns: BTreeMap::new(),
            lots: BTreeMap::new(),
            towns: BTreeMap::new(),
            layouts: BTreeMap::new(),
            unbuilt: BTreeSet::new(),
            taken: BTreeMap::new(),
            cleared: BTreeMap::new(),
            worn_anew: false,
            bridges: vec![],
            bridges_changed: false,
            opening: true,
            unsettled: false,
            unseen: true,
            hexes_changed: false,
            hexes: vec![],
            unveil: Default::default(),
            deposits_tried: false,
            shown: Default::default(),
            crowds: Default::default(),
        }
    }

    /// Exact combined `[ground, models, casters, halve, finish]` WGSL sources for off-thread WebGPU async pre-compilation.
    pub fn heavy_shader_sources() -> [String; 5] {
        [
            ground::wgsl(),
            models::wgsl(),
            light::casters_wgsl(),
            gpu::halve_wgsl(),
            finish::wgsl(),
        ]
    }

    fn size(&self) -> [i32; 2] {
        self.land.sight.as_ref().map_or([0; 2], |s| s.size)
    }

    fn sight(&self) -> Result<&Sight, String> {
        self.land.sight.as_ref().ok_or_else(|| "No land yet".into())
    }

    // ---- what the seat sees

    /// The seat's land. Another map or seat starts the board over.
    pub fn update(&mut self, d: &Device, json: &str) -> Result<(), String> {
        let sight = Sight::read(json)?;
        let size = sight.size;
        let known = |s: &Sight| s.tiles.iter().map(Option::is_some).collect::<Vec<_>>();
        let before = self.land.sight.as_ref().map(known);
        // A wood, a hill or a mountain beside new land may take another ground, and shows it as far as any other hex does.
        let tiles = 0..sight.tiles.len() as u32;
        let turned: Vec<u32> = match &self.land.sight {
            Some(old) if (old.seat, old.size) == (sight.seat, size) => tiles
                .filter(|&t| land::open_ground(old, t) != land::open_ground(&sight, t))
                .collect(),
            _ => vec![],
        };
        let (changed, another) = self.land.see(sight);
        if let (false, Some(before), Some(sight)) = (another, before, &self.land.sight) {
            self.unveil.see(&before, &sight.tiles);
        }
        if another {
            self.unseen = true;
            self.settling.look_away();
            self.waiting_towns.clear();
            self.unveil.clear();
            self.pages.clear();
            self.ground.resize(d, &self.land, size);
            // The last seat's borders are not this one's to see, and the page lays its own anew.
            self.marks = [0.; 4];
            let kept = std::mem::take(&mut self.kept_pages).into_iter().flatten();
            let kept = kept
                .flat_map(|(page, _)| page)
                .chain(self.coming_page.take());
            self.ground.let_go(kept);
            (self.cities, self.improvements, self.sites) = Default::default();
            (self.units, self.poses, self.growth) = Default::default();
            // Nor may a finer pack be asked for because of whom the last seat saw.
            self.close_units.look_away();
            self.lunged.clear();
            self.roads = vec![0; (size[0] * size[1]) as usize];
            self.fields = self.roads.clone();
            self.borders = self.roads.clone();
            self.growth.resize_with(self.roads.len(), Growth::default);
            self.works.clear();
            self.work_z.clear();
            self.turns.clear();
            self.layouts.clear();
            self.old_yards.clear();
            let gone = std::mem::take(&mut self.towns).into_keys();
            for tile in gone.chain(std::mem::take(&mut self.unbuilt)) {
                self.models.raze(d, &built_town(tile));
                self.models.raze(d, &built_walls(tile));
            }
            self.coming = None;
            for tile in std::mem::take(&mut self.closeups).into_keys() {
                self.models.raze(d, &close::built_ring(tile));
            }
            for tile in std::mem::take(&mut self.outgrown) {
                self.models.raze(d, &old_town(tile));
                self.models.raze(d, &old_walls(tile));
            }
            self.replaced.clear();
            self.burnt.clear();
            self.landmarks.clear();
            self.fish.clear();
            self.flags.clear();
            self.caravans = Default::default();
            self.bare.clear();
            // Without known land no ground is laid, and nothing would set the bridges out again.
            (self.bridges, self.bridges_changed) = Default::default();
            self.opening = true;
        }
        self.hexes_changed |= another || !changed.is_empty();
        if another || !changed.is_empty() {
            self.steep.clear();
            if let Some(sight) = &self.land.sight {
                let [w, h] = sight.size;
                for i in 0..w * h {
                    let more = match sight.tile(i as u32).map(|t| t.0) {
                        Some(Terrain::Mountains) => 2.2,
                        Some(Terrain::Hills) => 0.8,
                        _ => continue,
                    };
                    self.steep.push((geom::center(i % w, i / w), more));
                }
            }
        }
        let moved: Vec<_> = self.land.reruns.iter().map(|run| run.0).collect();
        moved.into_iter().for_each(|part| self.shored(part));
        for tile in turned {
            let part = land::around(tile, size[0], GROUND_REACH);
            self.pages.change(part);
        }
        for (tile, new) in changed {
            let reach = if new { 100. } else { SIGHT_REACH };
            self.pages.change(land::around(tile, size[0], reach));
            if new {
                self.replant(tile, forest::REACH);
            }
        }
        self.repaint();
        self.unsettled = true;
        Ok(())
    }

    /// A range the seat has learned more of may prove to be a high one. Turn one that the last picture did not show, and say
    /// whether there was one: then the board has land to work out, as after a turn of the game.
    pub fn turn_range(&mut self) -> bool {
        let sees = self.view.filter(|_| !self.unseen).map(|v| v.sees());
        let seen = |[x, y]: [f32; 2], reach| sees.as_ref().is_some_and(|s| s([x, y, 0.], reach));
        let turned = self.land.turn(seen);
        if turned {
            (self.hexes_changed, self.unsettled) = (true, true);
            self.repaint();
        }
        turned
    }

    /// Paint again wherever hills and mountains were made anew.
    fn repaint(&mut self) {
        for part in reshaped(&mut self.land) {
            self.pages.change(part);
        }
    }

    /// Plant this hex again, and those so many hexes about it.
    fn replant(&mut self, tile: u32, rings: usize) {
        let reach = rings as f32 * geom::HEX_W + 1.;
        self.replant_in(land::around(tile, self.size()[0], reach));
    }

    /// Plant every hex again whose middle lies in a part of the map.
    fn replant_in(&mut self, [x0, y0, x1, y1]: land::Rect) {
        let [w, h] = self.size();
        for row in ((y0 / geom::ROW_H) as i32).max(0)..=((y1 / geom::ROW_H) as i32).min(h - 1) {
            for col in
                ((x0 / geom::HEX_W) as i32 - 1).max(0)..=((x1 / geom::HEX_W) as i32).min(w - 1)
            {
                let [x, y] = geom::center(col, row);
                if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                    self.bare.insert((row * w + col) as u32);
                }
            }
        }
    }

    /// One rectangle of the painted map's shores and rivers.
    pub fn update_shores(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        place: [u32; 4],
        texels: &[u8],
    ) -> Result<(), &'static str> {
        let run = self.land.shores(size, place, texels)?;
        self.shored(run.0);
        self.land.reruns.push(run);
        self.send_shores(d, q);
        self.unsettled = true;
        Ok(())
    }

    /// Send what of the shoreline is new to the graphics chip, oldest first.
    fn send_shores(&mut self, d: &Device, q: &Queue) {
        let size = self.land.shore_size();
        for (_, place, texels) in self.land.reruns.drain(..) {
            (self.ground).write_shore(d, q, size, place, bytemuck::cast_slice(&texels));
        }
    }

    /// The shores of a part of the map are new.
    fn shored(&mut self, part: land::Rect) {
        self.pages.change(seen_from(part));
        // A work stands clear of the water and never reaches out of its hex. A large town does.
        let width = self.size()[0];
        let away = |tile: u32, reach: f32| {
            let [x0, y0, x1, y1] = land::around(tile, width, reach);
            x0 > part[2] || x1 < part[0] || y0 > part[3] || y1 < part[1]
        };
        self.turns.retain(|&tile, _| away(tile, geom::HEX_SIZE));
        self.layouts.retain(|&tile, _| away(tile, TOWN));
        for (&tile, town) in &mut self.towns {
            if !away(tile, TOWN) {
                town.stale = true;
            }
        }
    }

    pub fn update_cities(&mut self, json: &str) -> Result<(), String> {
        let cities = packets::rows(json, self.sight()?, |c: &City| c.tile)?;
        self.set_cities(cities);
        Ok(())
    }

    fn set_cities(&mut self, mut cities: Vec<City>) {
        // Keep a standing town until we can build its replacement. Once the wait starts, even a
        // remembered town needs its old mesh when another city changes or another pack arrives.
        let waiting = std::mem::take(&mut self.waiting_towns);
        let pending = |tile| {
            waiting
                .binary_search_by_key(&tile, |w| w.city.tile)
                .ok()
                .map(|i| &waiting[i])
        };
        let quiet = |city: &City| {
            pending(city.tile).is_some_and(|w| {
                w.quiet
                    && (w.city.id, w.city.faction, w.city.era, w.city.tier)
                        == (city.id, city.faction, city.era, city.tier)
            })
        };
        for city in &mut cities {
            if !self.settling.was_seen(city.tile) && pending(city.tile).is_none() {
                continue;
            }
            if self.lots.contains_key(&town(city)) {
                continue;
            }
            if let Ok(i) = self.cities.binary_search_by_key(&city.tile, |c| c.tile) {
                let old = &self.cities[i];
                if (old.id, old.faction) == (city.id, city.faction)
                    && self.towns.contains_key(&city.tile)
                {
                    self.waiting_towns.push(WaitingTown {
                        city: city.clone(),
                        quiet: quiet(city),
                    });
                    (city.era, city.tier, city.walls) = (old.era, old.tier, old.walls);
                }
            }
        }
        if cities != self.cities {
            // A new age that leaves a town its pack ends no dust: its houses stay, or a few change under it.
            let one = |c: &City| (c.tile, c.id, c.faction, c.tier, growth_stage(c), town(c));
            let look = |c: &[City]| c.iter().map(one).collect::<Vec<_>>();
            let other = changed(&look(&self.cities), &look(&cities), |c| c.0);
            self.settling.end(Kind::Town, other);
            for city in &cities {
                if self.settling.town(city.tile).is_some() || quiet(city) {
                    continue;
                }
                if let Some(came) = settling::grown(&self.cities, city, town) {
                    (self.settling).add(&self.land.sight, Kind::Town, city.tile, came);
                }
            }
            // The ground shows only where a town stands, how large, and whether its roads draw in to gates.
            let one = |c: &City| (c.tile, c.tier, c.walls > 0);
            let shown = |c: &[City]| c.iter().map(one).collect::<Vec<_>>();
            for tile in changed(&shown(&self.cities), &shown(&cities), |c| c.0) {
                self.pages.change(land::around(tile, self.size()[0], TOWN));
                self.replant(tile, 1);
                (self.hexes_changed, self.bridges_changed) = (true, true);
            }
            self.cities = cities;
            self.unsettled = true;
        }
    }

    /// The hexes where something solid that is not a land improvement stands.
    fn taken(&self) -> BTreeSet<u32> {
        let sites = self.sites.iter().filter(|s| works::site(s.kind).is_some());
        let cities = self.cities.iter().map(|c| c.tile);
        let sites = sites.map(|s| s.tile);
        cities.chain(self.landmarks()).chain(sites).collect()
    }

    /// The model of the land work, camp or ruin on each hex.
    fn standing(&self) -> BTreeMap<u32, (&'static str, bool)> {
        let (Some(sight), Some(_)) = (&self.land.sight, &self.feet) else {
            return BTreeMap::new();
        };
        // Irrigation still waters the plots inland. Only a riverside yard has a lifting wheel.
        let improved = self.improvements.iter().filter_map(|i| {
            let (_, _, rivers) = sight.tile(i.tile)?;
            let model = works::model(i.kind, i.upgraded, rivers);
            let model = match model {
                "aquaculture" => works::pens(i.tile, sight.size[0] as u32),
                "fishing-boats" => works::boats(i.tile, sight.size[0] as u32),
                _ => model,
            };
            Some((i.tile, (model, i.pillaged)))
        });
        let sites = self.sites.iter();
        let sites = sites.filter_map(|s| Some((s.tile, (works::site(s.kind)?, false))));
        // A town or a wonder has the hex to itself, and so has a site named before the work.
        let mut taken: BTreeSet<u32> = self.cities.iter().map(|c| c.tile).collect();
        taken.extend(self.landmarks());
        let free = |(tile, _): &(u32, _)| sight.tile(*tile).is_some() && taken.insert(*tile);
        sites.chain(improved).filter(free).collect()
    }

    /// Set out the land works, and level the ground under them and the towns. The first step of the next frame does it once
    /// for all the packets that came before it.
    fn settle(&mut self, most: usize) {
        // A work with something else on its hex is hidden, and does not wait for a pack.
        self.settling.end(Kind::Work, self.taken());
        let Some(sight) = &self.land.sight else {
            return;
        };
        let w = sight.size[0];
        let mut yards: BTreeMap<_, _> = self
            .cities
            .iter()
            .map(|c| (c.tile, land::Yard::town(c.tile, w)))
            .collect();
        for l in self.landmarks.iter().filter(|l| self.solid(l)) {
            if let Some((terrain, ..)) = sight.tile(l.0) {
                yards.insert(l.0, land::Yard::wonder(l.0, w, terrain));
            }
        }
        let works = self.standing();
        let before = std::mem::take(&mut self.works);
        let stood = std::mem::take(&mut self.work_z);
        for (tile, (model, pillaged)) in works {
            let (Some(feet), Some((terrain, _, rivers))) = (&self.feet, sight.tile(tile)) else {
                continue;
            };
            let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
            // New land moves the road's bend too.
            let way = (self.roads[tile as usize], self.strays(tile as usize));
            let beside: Vec<u32> = (0..6).filter_map(|e| self.beside(tile, e)).collect();
            let next_door = self.cities.iter().filter(|c| beside.contains(&c.tile));
            let towns: Vec<_> = next_door.map(|c| (c.tile, reach(c))).collect();
            let colour = works::colour(tile, w as u32);
            let afloat = matches!(terrain, Terrain::Ocean | Terrain::Coast);
            let edge = match works::swings(model, colour) || works::dug(model) {
                true => self.borders[tile as usize],
                false => 0,
            };
            let same = (model, afloat, way, edge, rivers);
            let placed = match self.turns.get(&tile) {
                Some((of, near, placed)) if *of == same && *near == towns => *placed,
                _ => {
                    // Off the water and off a town beside it, and with room for that as large as it may ever grow.
                    let taken = |[a, b]: [f32; 2]| {
                        let [x, y] = [x + a, y + b];
                        // The sea is shallow for a little way out, and boulders lie in it. Nothing stands within 2.5 units of
                        // the shore. Leave nine where possible for the surf and the skiff moving along the pens.
                        let water = match afloat {
                            true => {
                                let out = -self.land.inland(x, y);
                                [self.land.river_from(x, y).min(out + 0.7), out - 5.8]
                            }
                            false => [self.land.dry(x, y), f32::MAX],
                        };
                        towns.iter().fold(water, |[now, later], t| {
                            let [c, d] = geom::center(t.0 as i32 % w, t.0 as i32 / w);
                            let far = (x - c).hypot(y - d);
                            [now.min(far - t.1), later.min(far - towns::MOST)]
                        })
                    };
                    let placed =
                        feet.place(model, (tile as usize, colour), way, edge, rivers, taken);
                    self.turns.insert(tile, (same, towns, placed));
                    placed
                }
            };
            let work = Work {
                model: placed.0,
                turn: placed.1,
                over: placed.2,
                mirrored: works::mirrored(placed.0, tile, colour, placed.1),
                pillaged,
            };
            self.works.insert(tile, work);
            if !afloat {
                let middles = feet.turned(placed).map(|[a, b]| [x + a, y + b]).collect();
                yards.insert(
                    tile,
                    land::Yard {
                        middles,
                        reach: [3., 11.],
                        least: 0.,
                        clear: Some([x, y]),
                    },
                );
            }
        }
        let parts = self.land.settle(yards);
        for part in parts {
            self.pages.change(seen_from(part));
        }
        // Also when nothing stood there: another packet during the dust must not take the new work for the old one.
        for &tile in self.works.keys() {
            if self.settling.came(Kind::Work, tile).is_some() {
                let old = || before.get(&tile).copied().zip(stood.get(&tile).copied());
                self.replaced.entry(tile).or_insert_with(old);
            }
        }
        let either = before.keys().chain(self.works.keys());
        let moved: Vec<u32> = either
            .filter(|t| before.get(t) != self.works.get(t))
            .copied()
            .collect();
        for &tile in &moved {
            self.pages.change(land::around(tile, w, 40.));
            // The wood on the next hexes keeps from before a ruin too, so it follows the way the ruin faces.
            let ruin =
                |works: &BTreeMap<u32, Work>| works.get(&tile).is_some_and(|w| w.model == "ruin");
            if ruin(&before) || ruin(&self.works) {
                self.replant(tile, 1);
            }
        }
        self.hexes_changed |= !moved.is_empty();
        self.bare.extend(moved);
        self.lay_out(most);
    }

    /// Lay out the towns whose pack is here and that have changed, at most so many of them. The others stay as they are until the
    /// next step.
    fn lay_out(&mut self, most: usize) {
        let w = self.size()[0];
        let mut before = std::mem::take(&mut self.towns);
        let mut layouts = std::mem::take(&mut self.layouts);
        let (mut anew, mut placed) = (BTreeSet::new(), 0);
        for city in &self.cities {
            let look = town(city);
            let Some(lots) = self.lots.get(&look) else {
                continue;
            };
            let roads = self.roads[city.tile as usize];
            let shut = self.shut(city);
            let size = (city.tier.min(3), growth_stage(city));
            let of = (look, age(city), size.0, city.walls, roads, shut, size.1);
            let old = before.remove(&city.tile);
            let keeps = |old: &Town| !old.stale && (old.of == of || same_but_walls(&old.of, &of));
            let knows = |l: &plan::village::Layout| l.knows(roads, shut, city.walls > 0);
            // One that has outgrown its early days has no use for the places it had then.
            let early = size.1.and_then(|_| layouts.get(&city.tile));
            let known = old.as_ref().is_some_and(keeps) || early.is_some_and(knows);
            if !known {
                if placed == most {
                    self.unsettled = true;
                    self.towns.extend(old.map(|old| (city.tile, old)));
                    continue;
                }
                placed += 1;
            }
            let [x, y] = geom::center(city.tile as i32 % w, city.tile as i32 / w);
            let dry = |[a, b]: [f32; 2]| self.land.dry(x + a, y + b);
            let site = |city: &City| plan::Site {
                tile: city.tile as usize,
                scale: plan::scale(lots, towns::houses(&of.0)),
                roads,
                walls: (city.walls > 0).then(|| towns::walls(&of.0)),
                room: plan::Room {
                    reach: reach(city),
                    shut,
                    dry: &dry,
                },
            };
            if village(city).is_none() {
                layouts.remove(&city.tile);
            }
            let layout = village(city).map(|_| {
                let new = || plan::village::Layout::new(lots, &site(city));
                &*layouts.entry(city.tile).or_insert_with(new)
            });
            let plan = |city: &City| {
                let site = site(city);
                if classical_city(city) {
                    return plan::classical::plan(lots, growth_stage(city).unwrap(), &site);
                }
                if let (Some(people), Some(layout)) = (village(city), layout) {
                    return layout.show(lots, people, towns::ground(age(city)), &site);
                }
                if age(city) == towns::MEDIEVAL {
                    return plan::medieval::plan(lots, &site, city.tier as usize);
                }
                let chosen = towns::chosen(lots, age(city), population(city));
                plan::plan(lots, &chosen, &site)
            };
            // What stood there, or would have, had its pack been here.
            let had = self.settling.grew(city.tile).map(|was| {
                let laid = old.as_ref().filter(|o| o.of.0 == of.0);
                match laid {
                    Some(old) => old.plan.numbers().into_iter().collect(),
                    None => plan(was).numbers().into_iter().collect(),
                }
            });
            let new = match old {
                Some(old) if old.of == of && !old.stale => old,
                // Walls that are done stand as they did while they went up.
                Some(old) if !old.stale && same_but_walls(&old.of, &of) => {
                    anew.insert(city.tile);
                    Town {
                        of,
                        roofs: Vec::new(),
                        ..old
                    }
                }
                old => {
                    let plan = plan(city);
                    // A road that meets no house still opens a gate.
                    let same = old.as_ref().is_some_and(|o| {
                        let paved = of.1 == towns::MEDIEVAL || classical_city(city);
                        let walls = o.of.3 == of.3 && ((!paved && of.3 == 0) || o.of.4 == of.4);
                        walls && !o.stale && (&o.plan, &o.of.0, o.of.1) == (&plan, &of.0, of.1)
                    });
                    match old {
                        Some(old) if same => Town { of, ..old },
                        previous => {
                            // Further packets can change the destination while the first
                            // town is still visible. Keep the original ground with it.
                            if let Some(previous) = previous
                                && age(city) == towns::MEDIEVAL
                                && self.settling.town(city.tile).is_some()
                            {
                                self.old_yards
                                    .entry(city.tile)
                                    .or_insert((previous.of.1, previous.yard));
                            }
                            anew.insert(city.tile);
                            let ground_plan = if plan::wide(reach(city)) {
                                let mut trimmed = plan.clone();
                                trimmed.clear_beyond(self.beyond_roads(city.tile));
                                Some(trimmed)
                            } else {
                                None
                            };
                            let ground_plan = ground_plan.as_ref().unwrap_or(&plan);
                            let walls = ground_plan.walls.as_ref();
                            let yard = match &ground_plan.village {
                                Some(own) => works::map(works::TOWN, |at| {
                                    ground_plan.village_ground(own, at)
                                }),
                                None if classical_city(city) => {
                                    plan::classical::yard(ground_plan, city.tile as _)
                                }
                                None if village(city).is_some() && walls.is_some() => {
                                    let (walls, dark) =
                                        (ground_plan.walls.as_ref(), towns::ground(age(city)));
                                    let at =
                                        |at| ground_plan.walled_ground(walls.unwrap(), dark, at);
                                    works::map(works::TOWN, at)
                                }
                                None if age(city) == towns::MEDIEVAL => {
                                    ground_plan.cobbles(lots, &site(city))
                                }
                                None => works::yard(
                                    works::TOWN,
                                    towns::ground(age(city)),
                                    |at| ground_plan.distance(at),
                                    |at| walls.map_or(f32::MAX, |w| w.outside(at)),
                                    |at| ground_plan.paved(at),
                                ),
                            };
                            let furniture = if classical_city(city) {
                                plan::classical::furnish(&plan, size.1.unwrap(), &site(city))
                            } else {
                                vec![]
                            };
                            Town {
                                furniture,
                                of,
                                stale: false,
                                plan,
                                roofs: Vec::new(),
                                yard,
                            }
                        }
                    }
                }
            };
            if let Some(had) = had {
                let has = new.plan.numbers();
                self.settling.keep(city.tile, had, has);
            }
            self.towns.insert(city.tile, new);
        }
        layouts.retain(|tile, _| self.towns.contains_key(tile));
        self.layouts = layouts;
        anew.extend(before.into_keys());
        for &tile in &anew {
            self.pages.change(land::around(tile, w, TOWN));
            self.bare.insert(tile);
            // What grows beside it makes room.
            let beside: Vec<u32> = (0..6).filter_map(|e| self.beside(tile, e)).collect();
            self.bare.extend(beside);
            self.hexes_changed = true;
        }
        self.worn_anew |= !anew.is_empty();
        self.unbuilt.extend(anew);
    }

    /// The hex across a side, if the map goes on there.
    fn beside(&self, tile: u32, side: usize) -> Option<u32> {
        let [w, h] = self.size();
        noise::neighbor_index(tile as usize, side, w, h).map(|t| t as u32)
    }

    /// The sides of its hex that a town may not pass, a bit for each: to land the seat does not know, to mountains, water or
    /// another town, and to a hex with a wonder, a camp, a ruin or a tomb, which wants its own ground.
    fn shut(&self, city: &City) -> u8 {
        let w = self.size()[0];
        let [x, y] = geom::center(city.tile as i32 % w, city.tile as i32 / w);
        let shut = |e: &usize| {
            let Some(next) = self.beside(city.tile, *e) else {
                return true;
            };
            let Some((terrain, ..)) = self.land.sight.as_ref().and_then(|s| s.tile(next)) else {
                return true;
            };
            let wet = || {
                // All along the side, a little before it and past it.
                let (sin, cos) = (*e as f32 * FRAC_PI_3).sin_cos();
                (0..15).any(|k| {
                    let (out, along) = (28. + 3. * (k % 3) as f32, 7. * (k / 3) as f32 - 14.);
                    let at = [x + out * cos - along * sin, y + out * sin + along * cos];
                    self.land.dry(at[0], at[1]) < 1.5
                })
            };
            matches!(
                terrain,
                Terrain::Ocean | Terrain::Coast | Terrain::Mountains
            ) || self.land.mountainous(next)
                || (self.land.sight.iter()).any(|s| s.wonders.iter().any(|w| w.0 == next))
                || self.landmarks.iter().any(|l| l.0 == next)
                || self.sites.iter().any(|s| s.tile == next)
                || self.cities.iter().any(|c| c.tile == next)
                || wet()
        };
        (0..6).filter(shut).fold(0, |bits, e| bits | 1 << e)
    }

    /// How far a place lies from the houses and Walls of every town that may reach the hex it is on, 0 or less on them.
    fn off_towns(&self, tile: u32) -> impl Fn([f32; 2]) -> f32 + '_ {
        let w = self.size()[0];
        let near = (0..6).filter_map(|e| self.towns.get_key_value(&self.beside(tile, e)?));
        let near: Vec<_> = near
            .map(|(&t, town)| (geom::center(t as i32 % w, t as i32 / w), &town.plan))
            .collect();
        move |[x, y]| {
            let far = near.iter().map(|([a, b], plan)| {
                let at = [x - a, y - b];
                match at[0].hypot(at[1]) - towns::MOST {
                    out if out > 6. => out,
                    _ => plan.distance(at),
                }
            });
            far.fold(f32::MAX, f32::min)
        }
    }

    /// Make a town's meshes, or let go of them if it is gone.
    fn put_together(&mut self, d: &Device, tile: u32) {
        self.start_over(tile);
        let city = self.cities.iter().find(|c| c.tile == tile);
        match self.closeups.get_mut(&tile) {
            Some(own) if city.is_some() => own.stale = true,
            Some(_) => {
                self.closeups.remove(&tile);
                self.models.raze(d, &close::built_ring(tile));
            }
            None => {}
        }
        let name = built_town(tile);
        let rings = built_walls(tile);
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let middle = self.land.at(x, y);
        let ground = |[a, b]: [f32; 2]| self.land.at(x + a, y + b) - middle;
        if let (Some(_), Some(own)) = (city, self.towns.get_mut(&tile)) {
            // The pack its places are from, and all else they go by. The city may have another already, and wait for its step.
            let (from, age, tier, walled, roads, ..) = own.of.clone();
            let lots = &self.lots[&from];
            let cleared = self.cleared.get(&tile).map_or(&[][..], |c| c);
            let places = own.plan.places.iter().enumerate();
            let places = places.filter(|(k, _)| !cleared.contains(k));
            let mut houses: Vec<_> = places.map(|(_, p)| (&lots[p.lot].model[..], *p)).collect();
            let built = houses.len();
            if age == 1 && tier >= 2 {
                for (name, p) in &mut houses {
                    *name = plan::classical::roof(name, p);
                }
                houses.extend(
                    own.furniture
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| !cleared.contains(&(own.plan.places.len() + k)))
                        .map(|(_, piece)| *piece),
                );
            }
            let walls = |pieces| own.plan.walls.as_ref().map(|w| (w, pieces));
            let ring = walls(towns::ring(walled, roads).collect());
            let scale = plan::scale(lots, towns::houses(&from));
            let came = self.settling.town(tile).is_some();
            if came && self.outgrown.insert(tile) {
                self.models.set_aside(&name, &old_town(tile));
                self.models.set_aside(&rings, &old_walls(tile));
                self.flags.set_aside(tile);
            }
            let mesh = (self.models).build(d, &name, &from, &houses, ring, scale, &ground);
            houses.truncate(built);
            let ringed = (own.plan.walls.as_ref()).filter(|_| towns::walled(walled));
            let many = tier >= flags::CITY;
            let spots = flags::spots(tile, &from, &houses, ringed, (scale, many), &mesh);
            self.flags.set(tile, spots);
            own.roofs = towns::roofs(&houses, lots, scale, &ground);
            let more: Vec<_> = towns::works_at(tile, age, walled, roads).collect();
            if more.is_empty() {
                self.models.raze(d, &rings);
            } else {
                (self.models).build(d, &rings, towns::WORKS, &[], walls(more), scale, &ground);
            }
        } else {
            self.flags.set(tile, vec![]);
            for name in [name, rings] {
                self.models.raze(d, &name);
            }
        }
    }

    /// What the pieces in each large town and on the hexes beside it take of its ground. It goes by the hex a piece belongs to and
    /// never by where it is on its way, so nothing is built again while one moves.
    fn takes(&self) -> BTreeMap<u32, Vec<plan::Taken>> {
        let wide: Vec<_> = (self.cities.iter())
            .filter(|c| plan::wide(reach(c)))
            .map(|c| (c.tile, [0, 1, 2, 3, 4, 5].map(|e| self.beside(c.tile, e))))
            .collect();
        let near = wide
            .iter()
            .flat_map(|(t, beside)| beside.iter().flatten().chain([t]));
        let mut there: BTreeMap<u32, Garrison> = near.map(|&t| (t, Default::default())).collect();
        let stands = |p: &&Pose| p.fade < 1. && p.air.is_none();
        for p in self.poses.iter().filter(stands) {
            if let Some(own) = there.get_mut(&p.home) {
                let loaded = self.models.find(&self.piece(p).0);
                let base = loaded.and_then(|m| m.1.base).map_or(0., |b| b.radius);
                if self.flies(p) {
                    own.air = Some(base);
                    own.wings = loaded.and_then(|(_, m)| m.wings);
                    continue;
                }
                own.units += 1;
                own.base = base.max(own.base);
                own.gear |= self.units[p.unit].gear.is_some();
            }
        }
        let who = |t: &u32| there.get(t).copied();
        let all = wide.iter().map(|(tile, beside)| {
            let mut all = who(tile).map_or(vec![], |own| own.takes());
            for (e, next) in beside.iter().enumerate() {
                if let Some(own) = next.as_ref().and_then(who) {
                    let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                    all.extend(own.takes_beside([geom::HEX_W * cos, geom::HEX_W * sin]));
                }
            }
            (*tile, all)
        });
        let mut all: BTreeMap<_, _> = all.filter(|(_, all)| !all.is_empty()).collect();
        // In a small town only the aircraft stands among the houses. As the view turns they make way anew.
        let small = |t: u32| (self.cities.iter()).any(|c| c.tile == t && !plan::wide(reach(c)));
        for p in self
            .poses
            .iter()
            .filter(|p| self.flies(p) && p.air.is_none() && small(p.home))
        {
            let base = self.models.find(&self.piece(p).0).and_then(|m| m.1.base);
            let ([x, y], width) = (self.feet(p), self.land.width());
            let [a, b] = geom::center(p.home as i32 % width, p.home as i32 / width);
            let at = [x - a, y - b];
            all.insert(
                p.home,
                vec![plan::Taken::ground(at, base.map_or(0., |b| b.radius))],
            );
        }
        for (tile, [x, y], turn) in self.caravans.gates() {
            let width = self.land.width();
            let [a, b] = geom::center(tile as i32 % width, tile as i32 / width);
            let city = self.cities.iter().find(|c| c.tile == tile);
            let large = city.map_or(1., houses);
            let under = plan::under_gateway([x - a, y - b], turn, large);
            all.entry(tile).or_default().extend(under);
        }
        all
    }

    /// Whether it is an aircraft, which stands on its rod over its own town.
    fn flies(&self, p: &Pose) -> bool {
        unit_class(self.units[p.unit].kind) == Some(UnitClass::Air)
    }

    /// Have the buildings make way for whoever has come, and come back where he has left. Only a town in which that changes a
    /// building is put together again.
    fn make_way(&mut self) {
        let taken = self.takes();
        let either: BTreeSet<u32> = self
            .taken
            .keys()
            .chain(taken.keys())
            .chain(self.unbuilt.iter())
            .copied()
            .collect();
        for tile in either {
            if taken.get(&tile) == self.taken.get(&tile) && !self.unbuilt.contains(&tile) {
                continue;
            }
            let town = self.towns.get(&tile);
            let places = town.map_or(&[][..], |t| &t.plan.places);
            let room = taken.get(&tile).map_or(&[][..], |r| r.as_slice());
            let beyond = self
                .cities
                .iter()
                .any(|c| c.tile == tile && plan::wide(reach(c)))
                .then(|| self.beyond_roads(tile));
            let under = |p: &plan::Place| {
                beyond.as_ref().is_some_and(|off| !p.clear_of(off))
                    || town.is_some_and(|city| {
                        let lots = &self.lots[&city.of.0];
                        room.iter().any(|t| p.under_piece(t, lots))
                    })
            };
            let mut now: Vec<_> = (0..places.len()).filter(|&k| under(&places[k])).collect();
            if let Some(town) = town {
                for (i, (_, p)) in town.furniture.iter().enumerate() {
                    if beyond.as_ref().is_some_and(|off| !p.clear_of(off))
                        || room.iter().any(|t| p.under(t))
                    {
                        now.push(places.len() + i);
                    }
                }
            }
            if self.cleared.get(&tile).map_or(&[][..], |c| c) != now {
                self.unbuilt.insert(tile);
                self.cleared.insert(tile, now);
            }
        }
        self.taken = taken;
    }

    /// The ground round each kind of land work, then under each town.
    fn send_yards(&mut self, d: &Device, q: &Queue) {
        let mut maps = self.trodden.clone();
        let towns = self.towns.iter().take(MOST_YARDS);
        maps.extend(
            towns.flat_map(|(tile, t)| self.old_yards.get(tile).map_or(&t.yard, |(_, yard)| yard)),
        );
        self.ground.yards(d, q, &maps);
    }

    /// The tiles whose town stands as a solid piece. The page draws the rest: their pack is still to come.
    pub fn towns(&self) -> Vec<u32> {
        let solid = |c: &&City| self.models.find(&town(c)).is_some();
        self.cities.iter().filter(solid).map(|c| c.tile).collect()
    }

    /// The tiles whose land work, camp or ruin stands as a solid piece.
    pub fn works(&self) -> Vec<u32> {
        self.standing().into_keys().collect()
    }

    /// The side of its hex each of them stands on, for a mark to keep to the other: its tile, the middle of its ground from
    /// the hex's own, and how far it goes from there.
    pub fn work_sides(&self) -> Vec<[f32; 4]> {
        let side = |(tile, work): (&u32, &Work)| {
            let ground: Vec<_> = self.feet.as_ref()?.turned(work.placed()).collect();
            let sum = ground
                .iter()
                .fold([0.; 2], |s, g| [s[0] + g[0], s[1] + g[1]]);
            let [x, y] = sum.map(|s| s / ground.len().max(1) as f32);
            let far = ground.iter().map(|g| (g[0] - x).hypot(g[1] - y));
            let far = far.fold(0., f32::max);
            // A work that faces the player bends round the free middle. A circle round all of it would take the far side of the hex too, so
            // this one ends at the middle.
            let most = match works::faces_player(work.model) {
                true => x.hypot(y),
                false => f32::MAX,
            };
            Some([*tile as f32, x, y, far.min(most)])
        };
        self.works.iter().filter_map(side).collect()
    }

    /// Where the bushes of the hedges between farms' plots stand.
    pub fn hedges(&self) -> Vec<[f32; 2]> {
        let bushes = self.growth.iter().flat_map(|g| &g.bushes);
        bushes.map(|b| b.2.at).collect()
    }

    /// The tiles whose natural wonder has ground of its own.
    pub fn wonders(&self) -> Vec<u32> {
        let sight = self.land.sight.iter();
        sight
            .flat_map(|s| self.land.wonders.all(s))
            .map(|w| w.0)
            .collect()
    }

    /// Whether the pack of a built wonder, or of its building site, is here.
    fn solid(&self, landmark: &Landmark) -> bool {
        self.places.contains_key(&landmark.pack())
    }

    /// The tiles whose built wonder, finished or begun, stands as a solid piece.
    pub fn landmarks(&self) -> Vec<u32> {
        let solid = self.landmarks.iter().filter(|l| self.solid(l));
        solid.map(|l| l.0).collect()
    }

    /// The wonders built and begun that this seat is told of, also on land it has not explored.
    pub fn update_landmarks(&mut self, json: &str) -> Result<(), String> {
        let landmarks = landmarks::read(json, self.sight()?)?;
        if landmarks != self.landmarks {
            let moved = changed(&self.landmarks, &landmarks, |l| l.0);
            self.settling.end(Kind::Wonder, moved.iter().copied());
            for mark in &landmarks {
                if let Some(came) = settling::raised(&self.landmarks, mark) {
                    (self.settling).add(&self.land.sight, Kind::Wonder, mark.0, came);
                }
            }
            self.landmarks = landmarks;
            self.found(moved);
        }
        Ok(())
    }

    /// Built wonders have come to these hexes, or gone.
    fn found(&mut self, tiles: Vec<u32>) {
        for &tile in &tiles {
            self.pages.change(land::around(tile, self.size()[0], 40.));
            self.replant(tile, 1);
        }
        self.hexes_changed = true;
        self.unsettled = true;
    }

    pub fn update_improvements(&mut self, json: &str) -> Result<(), String> {
        let improvements = packets::rows(json, self.sight()?, |i: &Improvement| i.tile)?;
        if improvements != self.improvements {
            let one = |i: &Improvement| (i.tile, i.kind);
            let kinds = |i: &[Improvement]| i.iter().map(one).collect::<Vec<_>>();
            let other = changed(&kinds(&self.improvements), &kinds(&improvements), |i| i.0);
            for tile in &other {
                self.replaced.remove(tile);
            }
            self.settling.end(Kind::Work, other);
            for new in &improvements {
                if let Some(came) = settling::worked(&self.improvements, &self.sites, new) {
                    (self.settling).add(&self.land.sight, Kind::Work, new.tile, came);
                }
            }
            let field = |i: &Improvement| match (i.kind, i.upgraded) {
                (ImprovementKind::Farm, false) => 1,
                (ImprovementKind::Farm, true) => 2,
                (ImprovementKind::Pasture, _) => 3,
                _ => 0,
            };
            let mut fields = vec![0; self.fields.len()];
            improvements
                .iter()
                .for_each(|i| fields[i.tile as usize] = field(i));
            let repaint: Vec<_> = (0..fields.len())
                .filter(|&i| fields[i] != self.fields[i])
                .collect();
            for tile in repaint {
                // Plots and hedges run on from farm to farm, so a new field changes the farms beside it as well.
                self.pages
                    .change(land::around(tile as u32, self.size()[0], 90.));
                self.replant(tile as u32, 1);
            }
            let burnt = burnt(&improvements);
            for &tile in burnt.symmetric_difference(&self.burnt) {
                self.pages.change(land::around(tile, self.size()[0], 40.));
            }
            self.burnt = burnt;
            let moved = changed(&self.improvements, &improvements, |i| i.tile);
            self.bare.extend(moved);
            (self.improvements, self.fields) = (improvements, fields);
            self.hexes_changed = true;
            self.unsettled = true;
        }
        Ok(())
    }

    pub fn update_sites(&mut self, json: &str) -> Result<(), String> {
        let sites = packets::rows(json, self.sight()?, |s: &Site| s.tile)?;
        if sites != self.sites {
            for tile in changed(&self.sites, &sites, |s| s.tile) {
                self.replant(tile, 1);
            }
            self.sites = sites;
            self.unsettled = true;
        }
        Ok(())
    }

    /// The hexes in sight where the seat sees Fish, `[seat, [tile, ...]]`, in order.
    pub fn update_fish(&mut self, json: &str) -> Result<(), String> {
        let tiles = packets::rows(json, self.sight()?, |t: &u32| *t)?;
        self.fish.set(tiles);
        Ok(())
    }

    /// Where the seat's road traffic travels this turn, and the hexes nobody goes to: `[seat, [{path, load, era}, ...], [tile, ...]]`.
    /// After the roads.
    pub fn update_caravans(&mut self, json: &str) -> Result<(), String> {
        let sight = self.land.sight.as_ref().ok_or("No land yet")?;
        let (routes, shut) = caravans::read(json, sight)?;
        self.caravans.set(routes, shut);
        Ok(())
    }

    /// The six edges each hex's road leaves by, a bit for each, from the east clockwise. Trees keep clear of them.
    pub fn update_roads(&mut self, edges: &[u8]) -> Result<(), String> {
        let sight = self.sight()?;
        let known = |(i, e): (usize, &u8)| *e == 0 || sight.tile(i as u32).is_some();
        if edges.len() != sight.tiles.len() || !edges.iter().enumerate().all(known) {
            return Err("Roads off the known land".into());
        }
        if edges != self.roads {
            for tile in (0..edges.len())
                .filter(|&i| edges[i] != self.roads[i])
                .collect::<Vec<_>>()
            {
                self.replant(tile as u32, 1);
                self.pages
                    .change(land::around(tile as u32, self.size()[0], 40.));
                // A large town reaches into the next hexes, and what fills its gaps keeps off their roads.
                for e in 0..6 {
                    let beside = self.beside(tile as u32, e);
                    let Some(beside) = beside else { continue };
                    self.start_over(beside);
                    if self
                        .cities
                        .iter()
                        .any(|c| c.tile == beside && plan::wide(reach(c)))
                        && let Some(town) = self.towns.get_mut(&beside)
                    {
                        town.stale = true;
                        self.unbuilt.insert(beside);
                    }
                    if let Some(own) = self.closeups.get_mut(&beside) {
                        own.stale = true;
                    }
                }
            }
            (self.hexes_changed, self.bridges_changed) = (true, true);
            self.land.pave(edges);
            self.roads = edges.to_vec();
            self.unsettled = true;
        }
        Ok(())
    }

    /// Take the sides of each hex along which its owner has a line on the marks page.
    pub fn update_borders(&mut self, sides: &[u8]) -> Result<(), String> {
        let sight = self.sight()?;
        let known = |(i, e): (usize, &u8)| *e == 0 || sight.tile(i as u32).is_some();
        if sides.len() != sight.tiles.len() || !sides.iter().enumerate().all(known) {
            return Err("Borders off the known land".into());
        }
        let wide = sight.size[0] as u32;
        let old = std::mem::replace(&mut self.borders, sides.to_vec());
        for tile in (0..sides.len()).filter(|&i| sides[i] != old[i]) {
            self.replant(tile as u32, 1);
            // A work may stand in the line's way.
            let colour = works::colour(tile as u32, wide);
            let minds = |t: &Turned| works::swings(t.0.0, colour) || works::dug(t.0.0);
            self.unsettled |= self.turns.get(&(tile as u32)).is_some_and(minds);
        }
        Ok(())
    }

    /// Name everyone the coming frames may show.
    pub fn update_units(&mut self, json: &str) -> Result<(), String> {
        let (seat, units): (PlayerId, Vec<Unit>) =
            serde_json::from_str(json).map_err(|e| e.to_string())?;
        if seat != self.sight()?.seat {
            return Err("Another seat's units".into());
        }
        self.poses.clear();
        self.units = units;
        Ok(())
    }

    /// Place the named units until the next call, [`POSE`] numbers each. One who goes aboard has a second row, for the boat.
    /// Returns the ids of those that stand as solid pieces. The page draws the rest: their pack is still to come, or their
    /// land is not known.
    pub fn pose_units(&mut self, rows: &[f32]) -> Vec<u32> {
        let mut seen = BTreeSet::new();
        self.poses = (rows.as_chunks().0.iter())
            .filter_map(Pose::read)
            .filter(|p| {
                p.unit < self.units.len()
                    && seen.insert((p.unit, self.wet(p.home)))
                    && self.sees(p.home)
            })
            .collect();
        self.track_lunges();
        let solid = |p: &&Pose| {
            let found = self.models.find(&self.piece(p).0);
            found.is_some_and(|(_, loaded)| p.air.is_none() || loaded.aloft.is_some())
        };
        let mut first = BTreeSet::new();
        self.poses
            .iter()
            .filter(|p| solid(p) && first.insert(p.unit))
            .map(|p| self.units[p.unit].id)
            .collect()
    }

    /// The pack and the model of a posed unit. A land unit crossing water is a boat.
    fn piece(&self, p: &Pose) -> (String, &'static str) {
        let unit = &self.units[p.unit];
        piece(
            unit,
            self.wet(p.home) && !legatum_core::data::is_aircraft(unit.kind),
        )
    }

    fn wet(&self, tile: u32) -> bool {
        let tile = self.land.sight.as_ref().and_then(|s| s.tile(tile));
        matches!(tile, Some((Terrain::Coast | Terrain::Ocean, ..)))
    }

    fn sees(&self, tile: u32) -> bool {
        self.land
            .sight
            .as_ref()
            .and_then(|s| s.tile(tile))
            .is_some_and(|t| t.1)
    }

    // ---- paintings and models

    /// One of the 2D map's painted grounds, 1024 texels square.
    pub fn install_ground(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        copy: impl FnOnce(wgpu::TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        self.ground.install(d, q, name, copy)?;
        self.pages.change([f32::MIN, f32::MIN, f32::MAX, f32::MAX]);
        Ok(())
    }

    /// Lay the page's marks over a rectangle of the board. `copy` puts the picture, of `texels`, in the place it is given.
    pub fn install_page(
        &mut self,
        d: &Device,
        q: &Queue,
        texels: [u32; 2],
        [left, top]: [f32; 2],
        [width, height]: [f32; 2],
        copy: impl FnOnce(wgpu::TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        let limit = d.limits().max_texture_dimension_2d;
        let marks = [left, top, width, height];
        let sound = marks.iter().all(|v| v.is_finite()) && width > 0. && height > 0.;
        if !sound || texels.iter().any(|t| !(1..=limit).contains(t)) {
            return Err("Invalid page");
        }
        self.ground
            .mark(d, q, texels, width / texels[0] as f32, copy);
        self.marks = marks;
        self.marks_uploaded = true;
        Ok(())
    }

    /// A page of marks that comes in parts, for [`Self::finish_page`]. The one that shows stays until then.
    pub fn begin_page(&mut self, d: &Device, texels: [u32; 2]) -> Result<(), &'static str> {
        let limit = d.limits().max_texture_dimension_2d;
        if texels.iter().any(|t| !(1..=limit).contains(t)) {
            return Err("Invalid page");
        }
        let page = ground::Ground::blank_marks(d, texels);
        // Let go at once: a browser holds on to a page's memory until it next tidies up, which then takes long.
        if let Some(old) = self.coming_page.replace(page) {
            old.destroy();
        }
        Ok(())
    }

    /// Put one part of it, of `size` texels, with its corner at `at`.
    pub fn page_part(
        &mut self,
        at: [u32; 2],
        size: [u32; 2],
        copy: impl FnOnce(wgpu::TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        let page = self.coming_page.as_ref().ok_or("No page")?;
        let ends = [0, 1].map(|i| at[i].checked_add(size[i]));
        if ends[0].is_none_or(|v| v > page.width()) || ends[1].is_none_or(|v| v > page.height()) {
            return Err("Invalid part");
        }
        let mut to = page.as_image_copy();
        (to.origin.x, to.origin.y) = (at[0], at[1]);
        copy(to);
        Ok(())
    }

    /// All its parts are in: lay the coming page on the board in place of the one that shows,
    /// without keeping it in a slot so later same-size [`Self::install_page`] updates reuse its texture.
    pub fn take_page(
        &mut self,
        d: &Device,
        q: &Queue,
        marks: [f32; 4],
    ) -> Result<(), &'static str> {
        let sound = marks.iter().all(|v| v.is_finite()) && marks[2] > 0. && marks[3] > 0.;
        if !sound {
            return Err("Invalid page");
        }
        let page = self.coming_page.take().ok_or("No page")?;
        let texel = marks[2] / page.width() as f32;
        self.ground.take_marks(d, q, page, texel);
        self.marks = marks;
        self.marks_uploaded = true;
        Ok(())
    }

    /// All its parts are in: it is kept as `slot`, for this rectangle of the board. With `show` it lies there from the
    /// next frame on; otherwise the one that shows stays.
    pub fn finish_page(
        &mut self,
        d: &Device,
        q: &Queue,
        slot: usize,
        marks: [f32; 4],
        show: bool,
    ) -> Result<(), &'static str> {
        let sound = marks.iter().all(|v| v.is_finite()) && marks[2] > 0. && marks[3] > 0.;
        if !sound || slot >= self.kept_pages.len() {
            return Err("Invalid page");
        }
        let page = self.coming_page.take().ok_or("No page")?;
        let texel = marks[2] / page.width() as f32;
        let shown = (!show).then(|| (self.ground.keep_marks(), self.marks));
        self.ground.take_marks(d, q, page, texel);
        self.marks = marks;
        self.marks_uploaded = true;
        self.keep_page(slot);
        if let Some((page, marks)) = shown {
            self.ground.lay_marks(page);
            self.marks = marks;
        }
        Ok(())
    }

    /// Keep the page that shows as `slot`, for [`Self::show_page`].
    pub fn keep_page(&mut self, slot: usize) {
        let page = self.ground.keep_marks();
        let Some(kept) = self.kept_pages.get_mut(slot) else {
            return;
        };
        let old = kept.replace((page.clone(), self.marks));
        let still = |t: &wgpu::Texture| {
            let mut all = self.kept_pages.iter().flatten().flat_map(|(kept, _)| kept);
            all.any(|kept| kept == t)
        };
        for t in old.iter().flat_map(|(old, _)| old) {
            if !still(t) {
                t.destroy();
            }
        }
    }

    pub fn show_page(&mut self, slot: usize) {
        if let Some(Some((page, marks))) = self.kept_pages.get(slot) {
            self.ground.lay_marks(page.clone());
            self.marks = *marks;
        }
    }

    /// The packs this board needs and has not got, by folder name.
    pub fn packs_wanted(&self) -> Vec<String> {
        let mut towns = self
            .cities
            .iter()
            .chain(self.waiting_towns.iter().map(|w| &w.city));
        let mut names: BTreeSet<String> = towns.clone().map(town).collect();
        if towns.any(|c| c.walls > 4) {
            names.insert(towns::WORKS.into());
        }
        names.extend(self.units.iter().map(|u| piece(u, false).0));
        if self.units.iter().any(|u| u.gear.is_some()) {
            names.insert(GEAR.into());
        }
        let known = || {
            self.land
                .sight
                .iter()
                .flat_map(|s| s.tiles.iter().flatten())
        };
        let sea = |t: &packets::Known| matches!(t.0, Terrain::Ocean | Terrain::Coast);
        if known().any(|t| !sea(t)) {
            // The works come with the first land, before the seat knows any: it may find a ruin or a camp on any march, and
            // the page would show its 2D painting until the pack is here.
            names.extend(["trees", "tufts", "works"].map(String::from));
        }
        // A march can reach known water before another cast. Request only the
        // transports of this seat's visible land units, once per design.
        if known().any(sea) {
            let afloat = |u: &&Unit| !legatum_core::data::is_aircraft(u.kind);
            names.extend(self.units.iter().filter(afloat).map(|u| piece(u, true).0));
        }
        if !self.improvements.is_empty() || self.sites.iter().any(|s| works::site(s.kind).is_some())
        {
            names.insert("works".into());
        }
        let crossed = |i: usize| {
            let river = self.land.sight.as_ref().and_then(|s| s.tile(i as u32));
            let wonder = self.land.wonder(i as u32);
            self.roads[i] & river.map_or(0, |t| t.2) != 0
                || wonder.is_some_and(|k| wonders::crossing(k, self.roads[i]).is_some())
        };
        if (0..self.roads.len()).any(crossed) {
            names.insert("bridge".into());
        }
        if self.land.sight.iter().any(|s| !s.wonders.is_empty()) {
            names.insert("wonders".into());
        }
        if !self.caravans.is_empty() {
            names.extend([caravans::PACK, caravans::GATES].map(String::from));
        }
        names.extend(self.landmarks.iter().map(Landmark::pack));
        names.retain(|n| self.models.find(n).is_none());
        if !self.land.cliff && self.land.ranges()[1] {
            names.insert(cliff::PACK.into());
        }
        names.into_iter().collect()
    }

    /// The packs that what the seat knows already makes likely, for the page to fetch while it has nothing else to do:
    /// each known town a size up and an age on, and the finished wonder for each one being built.
    pub fn packs_ahead(&self) -> Vec<String> {
        let mut names: BTreeSet<String> = (self.cities.iter())
            .flat_map(|c| {
                let (tier, era) = (c.tier.saturating_add(1), c.era.saturating_add(1));
                [City { tier, ..c.clone() }, City { era, ..c.clone() }]
            })
            .map(|c| town(&c))
            .collect();
        names.extend(self.landmarks.iter().map(|l| Landmark(l.0, l.1, 0).pack()));
        // Any range may turn out to be a high one.
        if !self.land.cliff && self.land.ranges()[0] {
            names.insert(cliff::PACK.into());
        }
        let wanted = self.packs_wanted();
        names.retain(|n| self.models.find(n).is_none() && !wanted.contains(n));
        names.into_iter().collect()
    }

    pub fn install_pack(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        files: &BTreeMap<String, Vec<u8>>,
        pictures: pack::Pictures,
    ) -> Result<(), String> {
        if name == cliff::PACK {
            self.ground.cliff(d, q, pictures)?;
            self.land.cliff = true;
            // Before the first picture there is nothing to keep as it was.
            while self.unseen && self.turn_range() {}
            return Ok(());
        }
        let pack = pack::Pack::named(name, files).map_err(|e| format!("{name}: {e}"))?;
        if name == "trees" {
            scatter::check(&pack)?;
        }
        let feet = if name == "works" {
            self.work_z.clear();
            Some(works::Feet::read(&pack)?)
        } else {
            None
        };
        if name == "wonders" {
            self.work_z.clear();
            let shapes = wonders::Shapes::read(&pack, files)?;
            self.ground.wonders(d, q, pictures)?;
            for tile in self.land.shape(shapes) {
                self.pages
                    .change(seen_from(land::around(tile, self.size()[0], 44.)));
                self.replant(tile, 1);
            }
            self.repaint();
            (self.hexes_changed, self.unsettled) = (true, true);
        }
        // Read before the models go in: a pack without its place is no pack, and stays wanted.
        let place = if name.starts_with("landmark-") {
            let place = pack.manifest.get("place").cloned().unwrap_or_default();
            Some(serde_json::from_value(place).map_err(|e| format!("{name}: {e}"))?)
        } else {
            None
        };
        let lots = if name.starts_with("town-") && name != towns::WORKS && !close::is(name) {
            Some(plan::lots(&pack).map_err(|e| format!("{name}: {e}"))?)
        } else {
            None
        };
        if close::is(name) || close_units::light(name).is_some() {
            return self.install_close(d, q, name, pack, pictures);
        }
        self.models.install(d, q, name, pack, pictures)?;
        self.took_in = true;
        self.warm_pack(d, q, name);
        if name == towns::WORKS {
            let ringed = self.cities.iter().filter(|c| c.walls > 4);
            self.unbuilt.extend(ringed.map(|c| c.tile));
        }
        if let Some(lots) = lots {
            self.lots.insert(name.into(), lots);
            if self.waiting_towns.iter().any(|w| town(&w.city) == name) {
                let mut cities = self.cities.clone();
                for w in &self.waiting_towns {
                    let i = cities
                        .binary_search_by_key(&w.city.tile, |c| c.tile)
                        .unwrap();
                    cities[i] = w.city.clone();
                }
                self.set_cities(cities);
            }
            self.unsettled = true;
        }
        if let Some(place) = place {
            self.places.insert(name.into(), place);
            let here = self.landmarks.iter().filter(|l| l.pack() == name);
            self.found(here.map(|l| l.0).collect());
        }
        if let Some(feet) = feet {
            self.trodden = feet.yards();
            self.feet = Some(feet);
            self.send_yards(d, q);
            self.turns.clear();
            self.unsettled = true;
        }
        Ok(())
    }

    // ---- the view

    /// Use the same choice when requesting optional packs and when drawing their detail.
    pub fn high_quality(&self) -> bool {
        !self.light.low
    }

    /// Keep the camera, seat and loaded models. Only the shadow textures need a new size.
    pub fn set_low_quality(&mut self, d: &Device, low: bool) {
        let light = &self.light;
        if light.low != low {
            light.shadow.destroy();
            self.light = Light::new(
                d,
                light.uniform.clone(),
                light.lit_layout.clone(),
                light.blind_layout.clone(),
                low,
            );
        }
    }

    /// Whether infantry and cavalry render as multi-figure squads (opt-in Beta setting).
    pub fn unit_squads(&self) -> bool {
        self.unit_squads
    }

    /// Toggle opt-in multi-figure unit squads without rebuilding the board or reloading packs.
    pub fn set_unit_squads(&mut self, enabled: bool) {
        self.unit_squads = enabled;
    }

    /// Leave contact shade out of the picture from now on, for a test that measures what lies under it.
    pub fn without_contact_shade(&mut self) {
        self.finish.contact = false;
    }

    /// How far the map has gone over to the Empire map, each from 0, as it is, to 1: the land pressed flat, what stands on it
    /// sunk into it, its paint given way to paper, and its units shrunk into the marks the page draws. The next
    /// [`Self::set_view`] sees it so.
    pub fn set_empire(&mut self, flat: f32, sunk: f32, paper: f32, units: f32) {
        let share = |v: f32| if v.is_finite() { v.clamp(0., 1.) } else { 0. };
        self.empire = [flat, sunk, paper, units].map(share);
    }

    /// Where the next frames are seen from. None, and nothing changed, for numbers no view can have.
    pub fn set_view(
        &mut self,
        aim: [f32; 2],
        zoom: f32,
        lean: f32,
        turn: f32,
        size: [f32; 2],
    ) -> Option<Mat4> {
        let view = View::new(aim, zoom, lean, turn, size)?.flattened(self.empire[0]);
        self.view = Some(view);
        Some(view.matrix())
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    /// The height of the drawn ground. Land this seat does not know lies under the fog of war, at 0.
    pub fn ground(&self, x: f32, y: f32) -> f32 {
        self.land.at(x, y)
    }

    /// The first ground under a point of the screen, and its tile, row by row.
    pub fn pick(&self, screen: [f32; 2]) -> Option<([f32; 2], u32)> {
        let size = self.size();
        let pick = self.view?.pick(screen, size, |x, y| self.ground(x, y))?;
        let [col, row] = pick.tile;
        Some((pick.at, (row * size[0] + col) as u32))
    }

    /// Where a piece posed at a place stands. A garrison steps out to the side of its town that faces the viewer, so
    /// neither hides the other, and walks back as it leaves. Two stand beside each other there. A town that goes past its own hex
    /// has its middle make way for them instead, or they would stand in the next hex. The page hangs its badge and ring there.
    pub fn stand(&self, at: [f32; 2]) -> [f32; 2] {
        let posed = self.poses.iter().find(|p| p.at == at);
        posed.map_or_else(|| self.place(at), |p| self.feet(p))
    }

    /// Where a posed piece stands. Before a small town a lunge starts from where it is drawn and ends as far on as the page has it,
    /// in a straight line, and whoever shares the town makes way for it.
    fn feet(&self, p: &Pose) -> [f32; 2] {
        // What flies steps aside for nobody: the page drops its bombs on its own line.
        if p.air.is_some() {
            return p.at;
        }
        let small = |c: &&City| c.tile == p.home && !plan::wide(reach(c));
        let Some(town) = self.cities.iter().find(small) else {
            return self.place(p.at);
        };
        let shares = |o: &&Pose| o.home == p.home && !self.flies(o);
        if self.flies(p) && self.poses.iter().any(|o| shares(&o)) {
            // The units stand before the houses, so it stands behind the middle, whichever way the view is turned.
            let width = self.land.width();
            let [a, b] = geom::center(p.home as i32 % width, p.home as i32 / width);
            let (sin, cos) = self.view.map_or(0., |v| v.turn).to_radians().sin_cos();
            let near = 1. - relief::smooth(37., 50., (p.at[0] - a).hypot(p.at[1] - b));
            let to = [a + AIR_BACK * sin, b - AIR_BACK * cos];
            return [0, 1].map(|k| p.at[k] + near * (to[k] - p.at[k]));
        }
        let off = |p: &Pose| [p.at[0] - p.rest[0], p.at[1] - p.rest[1]];
        let far = |p: &Pose| off(p)[0].hypot(off(p)[1]);
        let peak = |p: &Pose| {
            let cur = far(p);
            let best = self
                .units
                .get(p.unit)
                .and_then(|u| self.lunged.get(&u.id))
                .and_then(|l| l.held)
                .map_or(cur, |(was, _)| was);
            (best, cur)
        };
        // Where it rests, which way it lunges, and how far.
        let lunge = |p: &Pose| {
            let (from, long) = (self.place(p.rest), far(p));
            let [e, s] = off(p).map(|v| v / long.max(1e-3));
            let ahead = (from[0] - p.rest[0]) * e + (from[1] - p.rest[1]) * s;
            (from, [e, s], long * (1. - ahead / LUNGE).clamp(0.3, 2.2))
        };
        let ([mut x, mut y], [e, s], long) = lunge(p);
        (x, y) = (x + e * long, y + s * long);
        for other in &self.poses {
            if other.home != p.home
                || self.flies(other)
                || far(other) == 0.
                || peak(other) <= peak(p)
            {
                continue;
            }
            let ([a, b], [e, s], long) = lunge(other);
            let [u, v] = self.lunge_dir(other, [e, s]);
            let (dx, dy) = (e * long, s * long);
            let (along, cross) = ((dx * u + dy * v).max(0.), dy * u - dx * v);
            let (ahead, beside) = ((x - a) * u + (y - b) * v, (y - b) * u - (x - a) * v);
            let side = self.passes(town, other, [u, v]);
            let clear = |room: f32| (room - side * (beside - cross)).max(0.);
            // One in the way steps aside as the lunge comes, and stays there until it has gone back.
            let steps = (along / ahead.max(8.)).min(1.) * (ahead / 8.).clamp(0., 1.);
            let near = PASS * (1. - ((ahead - along) / PASS).powi(2));
            let aside = side * clear(near).max(clear(PASS) * steps);
            (x, y) = (x - v * aside, y + u * aside);
        }
        [x, y]
    }

    /// Remember each ground unit's attack direction and peak offset from rest until it returns, so neither a blow taken
    /// mid-lunge nor an easing strike heading can rotate the passing line across a hex-side boundary.
    fn track_lunges(&mut self) {
        /// Share of a strike clip at contact (`CONTACT` in `unitPoses.ts`), where `heading` is guaranteed on target.
        const CONTACT: f32 = 0.35;
        let mut live = BTreeSet::new();
        for p in &self.poses {
            if p.air.is_some() || self.flies(p) {
                continue;
            }
            let id = self.units[p.unit].id;
            let off = [p.at[0] - p.rest[0], p.at[1] - p.rest[1]];
            let far = off[0].hypot(off[1]);
            let prev = self.lunged.get(&id).copied();
            let strike = (p.clip == Some("strike") && p.turned > 0.).then(|| {
                let settled = p.share >= CONTACT
                    || match prev.and_then(|l| l.strike) {
                        Some((was_share, was_head, _)) if p.share > was_share => {
                            let d = p.heading - was_head;
                            d.sin().atan2(d.cos()).abs() <= 0.1 * (p.share - was_share)
                        }
                        Some((was_share, _, was_settled)) if p.share == was_share => was_settled,
                        _ => false,
                    };
                (p.share, p.heading, settled)
            });
            let settled_dir = strike
                .filter(|&(_, _, settled)| settled)
                .map(|(_, head, _)| snap_hex([-head.sin(), head.cos()]));
            let held = if far <= 0.01 {
                None
            } else if let Some(dir) = settled_dir {
                let peak = prev
                    .and_then(|l| l.held)
                    .map_or(far, |(was, _)| was.max(far));
                Some((peak, dir))
            } else {
                let dir = || snap_hex([off[0] / far, off[1] / far]);
                match prev.and_then(|l| l.held) {
                    Some((peak, _)) if strike.is_some() && far > peak => Some((far, dir())),
                    Some((peak, was_dir)) => Some((peak.max(far), was_dir)),
                    None => Some((far, dir())),
                }
            };
            if held.is_none() && strike.is_none() {
                continue;
            }
            live.insert(id);
            self.lunged.insert(id, Lunge { held, strike });
        }
        self.lunged.retain(|id, _| live.contains(id));
    }

    /// The snapped hex direction a unit before a small town is lunging along.
    fn lunge_dir(&self, p: &Pose, way: [f32; 2]) -> [f32; 2] {
        self.units
            .get(p.unit)
            .and_then(|u| self.lunged.get(&u.id))
            .and_then(|l| l.held)
            .map_or_else(|| snap_hex(way), |(_, dir)| dir)
    }

    /// To which side of a lunge along `[cos, sin]` the other of two before a small town makes way. It goes by their two places
    /// and the side of the hex attacked, so it stays the same all through, whatever blows they take.
    fn passes(&self, town: &City, lunges: &Pose, [cos, sin]: [f32; 2]) -> f32 {
        let width = self.land.width();
        let [a, b] = geom::center(town.tile as i32 % width, town.tile as i32 / width);
        let first = (lunges.rest[0] - a) * PAIR[0] + (lunges.rest[1] - b) * PAIR[1] >= 0.;
        let k = if first { 1. } else { -1. };
        let [own, other] = [k, -k].map(|k| self.place([a + k * PAIR[0], b + k * PAIR[1]]));
        let beside = (other[1] - own[1]) * cos - (other[0] - own[0]) * sin;
        // One right in its way always goes to the same side.
        if beside > -0.5 { 1. } else { -1. }
    }

    /// Where a place on the page lies on the board.
    fn place(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let width = self.land.width();
        let [mut dx, mut dy] = [0.; 2];
        for c in self.cities.iter().filter(|c| !plan::wide(reach(c))) {
            let [a, b] = geom::center(c.tile as i32 % width, c.tile as i32 / width);
            let from = [x - a, y - b];
            let near = 1. - relief::smooth(16., 43., from[0].hypot(from[1]));
            if near == 0. {
                continue;
            }
            // Moved as far as its nearest place in a garrison is, so whoever walks past another there stays beside him.
            let side = ((from[0] * PAIR[0] + from[1] * PAIR[1]) / APART / APART).clamp(-1., 1.);
            let [to_x, to_y] = self.before(c, self.aside(c, side)).0;
            (dx, dy) = (
                dx + near * (to_x - side * PAIR[0]),
                dy + near * (to_y - side * PAIR[1]),
            );
        }
        // On a wonder there is one place to stand, and a piece walks to it and from it.
        for (tile, Place([e, s], _)) in self.places() {
            let [a, b] = geom::center(tile as i32 % width, tile as i32 / width);
            let near = 1. - relief::smooth(0., 31., (a - x).hypot(b - y));
            (dx, dy) = (dx + e * near, dy + s * near);
        }
        [x + dx, y + dy]
    }

    /// Where siege gear stands whose place on the page is this: before a small town with its owner, on his right.
    fn gear(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let width = self.land.width();
        let small = (self.cities.iter()).filter(|c| !plan::wide(reach(c)));
        let [mut dx, mut dy] = [0.; 2];
        for c in small {
            let [a, b] = geom::center(c.tile as i32 % width, c.tile as i32 / width);
            let from = [x - a - GEAR_ALONE[0], y - b - GEAR_ALONE[1]];
            let way = [0, 1].map(|i| GEAR_PAIRED[i] - GEAR_ALONE[i]);
            let along = (from[0] * way[0] + from[1] * way[1]) / (way[0] * way[0] + way[1] * way[1]);
            let side = along.clamp(0., 1.);
            let off = (from[0] - side * way[0]).hypot(from[1] - side * way[1]);
            let near = 1. - relief::smooth(0., 43., off);
            if near == 0. {
                continue;
            }
            let own = self.aside(c, side);
            let (_, front) = self.before(c, own);
            let mut turn = own;
            let mut out = front;
            for _ in 0..6 {
                turn = own + 2. * (GEAR_OFF / 2. / front.min(out)).min(1.).asin();
                out = self.before(c, turn).1;
            }
            let [to_x, to_y] = self.before(c, turn).0;
            (dx, dy) = (dx + near * (a + to_x - x), dy + near * (b + to_y - y));
        }
        [x + dx, y + dy]
    }

    /// How far round a small town from the side that faces the viewer a piece stands: `side` is 1 for the right one of two and -1
    /// for the left. The town reaches out differently on every side, so the turn that sets two apart is found in steps.
    fn aside(&self, c: &City, side: f32) -> f32 {
        (0..6).fold(0., |turn, _| {
            side * (APART / self.before(c, turn).1).min(1.).asin()
        })
    }

    /// Where a piece stands before the houses or Walls of a small town, so far round it from the viewer's side, and how far from
    /// the middle that is. It is on the town's own hex: its badge would name the next one if it stood there.
    fn before(&self, c: &City, turn: f32) -> ([f32; 2], f32) {
        let (sin, cos) = (turn - self.view.map_or(0., |v| v.turn).to_radians()).sin_cos();
        let way = [sin, cos];
        let walls = self.towns.get(&c.tile).and_then(|t| t.plan.walls.as_ref());
        let far = walls.map_or(0.95 * reach(c), |w| w.reach(way));
        let edge = (0..6).map(|e| (e as f32 * FRAC_PI_3).sin_cos());
        let edge = edge.map(|(sin, cos)| cos * way[0] + sin * way[1]);
        let out = (3. + far).min(geom::HEX_W / 2. / edge.fold(0., f32::max) - 1.);
        (way.map(|v| v * out), out)
    }

    /// Where a piece stands on each wonder, natural or built.
    fn places(&self) -> impl Iterator<Item = (u32, Place)> {
        let sight = self.land.sight.iter();
        let natural = sight.flat_map(|s| self.land.wonders.all(s));
        let natural = natural.map(|(t, k)| (t, Place(wonders::stand(k), wonders::sunk(k))));
        let built = self.landmarks.iter();
        natural.chain(built.filter_map(|l| {
            let place = *self.places.get(&l.pack())?;
            let turn = if l.2 == 0 {
                self.land.landmark_turn(l.0)
            } else {
                0.
            };
            Some((l.0, place.turned(turn)))
        }))
    }

    // ---- a frame

    /// Frames per second requested by visible models on the shared idle clock.
    pub fn ambient(&self) -> u8 {
        self.ambient
    }

    /// The strokes and triangles of the solid pieces in the last frame, for the picture and for the shadows.
    pub fn work(&self) -> [[usize; 2]; 2] {
        [0, 1].map(|k| self.crowds[k].work())
    }

    /// Whether the last frame showed dust round something just built, or a unit's finer copy that came late and still grows, so that
    /// another should follow at once.
    pub fn rising(&self) -> bool {
        self.rising
    }

    /// The host shows another moment of the game, not the next one: what differs in it was there before.
    pub fn look_away(&mut self) {
        self.settling.look_away();
        // A rewind need not resend an identical packet. Keep the standing buildings until
        // their replacements arrive, but don't play the construction again.
        for w in &mut self.waiting_towns {
            w.quiet = true;
        }
        self.lunged.clear();
        self.close_units.look_away();
        self.caravans.look_away();
    }

    /// Whether the last frame left ground to paint, or land that still comes out of the fog, so that another should follow though nothing moves.
    pub fn painting(&self) -> bool {
        self.pages.waiting() || self.unveil.busy()
    }

    /// Do a small part of what the next frame would have to do first, and say whether it is all done. A whole new map is too
    /// much for one frame, so the host asks until it is, before it shows the board.
    pub fn get_ready(&mut self, d: &Device, q: &Queue) -> bool {
        self.lay(d, q, STEP[0]);
        self.land.raised() && {
            self.follow(q, STEP[1]);
            self.bare.is_empty() && !self.unsettled
        }
    }

    fn lay(&mut self, d: &Device, q: &Queue, most: usize) {
        if !self.deposits_tried
            && self
                .land
                .sight
                .as_ref()
                .is_some_and(|s| s.resources.iter().any(|&(_, r)| r.mineral().is_some()))
        {
            self.deposits_tried = true;
            if let Err(err) = deposits::install(d, q, &mut self.models) {
                eprintln!("legatum-render: failed to install deposits pack: {err}");
            }
        }
        // The line first, and then the bays that are cut into it.
        self.send_shores(d, q);
        if std::mem::take(&mut self.unsettled) {
            let mut cuts = self.land.open_bays();
            cuts.extend(self.land.open_channels(&self.landmarks));
            for (place, texels) in cuts {
                let size = self.land.shore_size();
                let bytes = texels.as_flattened();
                self.ground.write_shore(d, q, size, place, bytes);
                self.shored(land::shore_part(place.map(|v| v as usize)));
            }
            // One town a step, so that the browser is never held up for long.
            self.settle(if most == usize::MAX { most } else { 1 });
            self.fish.stale = true;
        }
        // All of them are sent at once, so after the last town.
        if !self.unsettled && std::mem::take(&mut self.worn_anew) {
            self.send_yards(d, q);
        }
        for [x0, y0, x1, y1] in self.ground.lay(d, q, &mut self.land, most) {
            self.bridges_changed = true;
            self.work_z.clear();
            // Whatever is on a hex stands, or swims, within this of its middle.
            let near = [x0 - 40., y0 - 40., x1 + 40., y1 + 40.];
            self.replant_in(near);
            let w = self.size()[0];
            self.fish.moved(near, w);
            let on = |tile: &&u32| {
                let [a, b, c, d] = land::around(**tile, w, TOWN);
                a < x1 && c > x0 && b < y1 && d > y0
            };
            self.unbuilt.extend(self.towns.keys().filter(on));
        }
        if let Some(sight) = (self.land.sight.as_ref()).filter(|_| self.bridges_changed) {
            let town = |i: usize| self.cities.iter().any(|c| c.tile as usize == i);
            let square = |i| town(i).then(|| plan::square(i));
            self.bridges =
                bridges::bridges(sight, &self.land, &self.roads, square, |i| self.strays(i));
        }
        // The gateways of the caravans go by the bridges, and take ground in the towns.
        if std::mem::take(&mut self.bridges_changed) || self.hexes_changed {
            self.caravans.stir();
        }
        // They follow the lie of the land, so a whole new map needs them only after its last step.
        if self.land.raised() && !self.unsettled {
            self.send_out();
        }
        self.make_way();
        // A whole new map takes many steps, and a town needs only the last. One that still waits for its places has those of its old
        // pack, which the new one may not even have.
        if self.land.raised() && !self.unsettled {
            for tile in std::mem::take(&mut self.unbuilt) {
                self.put_together(d, tile);
            }
        }
    }

    /// Settle everything the packets have changed. A frame does it too, and so does whoever asks for heights first.
    pub fn prepare(&mut self, d: &Device, q: &Queue) {
        self.lay(d, q, usize::MAX);
        self.follow(q, usize::MAX);
        let work = |tile| self.works.get(&tile).map(Work::placed);
        self.fish.settle(&self.land, self.feet.as_ref(), work);
    }

    /// How far a hex's road strays from its middle. A town's roads lead to its square instead.
    fn strays(&self, i: usize) -> [f32; 2] {
        let hill = |s: &Sight| matches!(s.tiles[i], Some((Terrain::Hills, ..)));
        match self.roads[i] == 0 || self.cities.iter().any(|c| c.tile as usize == i) {
            true => [0.; 2],
            false => scatter::strays(i, self.roads[i], self.land.sight.as_ref().is_some_and(hill)),
        }
    }

    /// Settle what stands on the land, planting at most so many hexes.
    fn follow(&mut self, q: &Queue, most: usize) {
        let Some(sight) = &self.land.sight else {
            return;
        };
        if std::mem::take(&mut self.hexes_changed) {
            // `TOWN` and `WALLED` in ground.wgsl with the place of its yard among the towns', from 1.
            let bits = |c: &City| if c.walls > 0 { 192 } else { 64 };
            let yard = |c: &City| {
                let place = self.towns.keys().position(|&t| t == c.tile);
                place
                    .filter(|&k| k < MOST_YARDS)
                    .map_or(0, |k| k as u16 + 1)
            };
            let town = |c: &City| (c.tile as usize, bits(c) | yard(c) << 8);
            // `EARLY` there.
            let early = |c: &&City| village(c).is_some();
            let early: BTreeSet<_> = (self.cities.iter().filter(early).map(|c| c.tile)).collect();
            let towns: BTreeMap<usize, u16> = self.cities.iter().map(town).collect();
            let built: BTreeSet<u32> = self.landmarks().into_iter().collect();
            let worked: BTreeSet<u32> = self.improvements.iter().map(|w| w.tile).collect();
            let hex = |i: usize| match sight.tiles[i] {
                Some((terrain, live, _)) => {
                    let ground = land::open_ground(sight, i as u32).map_or(255, |k| k as u16);
                    let wonder = self.land.wonders.on(sight, i as u32);
                    let kind = match terrain {
                        _ if wonder.is_some() => 0,
                        Terrain::Forest => 1,
                        Terrain::Hills => 2,
                        Terrain::Mountains => 3,
                        _ => 0,
                    };
                    let wonder = match wonder {
                        Some(k) => k as u16 + 1,
                        None if built.contains(&(i as u32)) => landmarks::GROUND.into(),
                        None => 0,
                    };
                    let kind = kind + 4 * u16::from(self.fields[i]) + 16 * wonder;
                    let town = towns.get(&i).copied().unwrap_or(0);
                    // `BURNT` in ground.wgsl.
                    let burnt = 4 * u16::from(self.burnt.contains(&(i as u32)));
                    // `EDGE` there.
                    let edge = 8 * u16::from(sight.open(i as u32).next().is_some());
                    let work = self.works.get(&(i as u32));
                    // `BARE_SEA` there.
                    let sea = matches!(terrain, Terrain::Coast | Terrain::Ocean);
                    let bare = 16 * u16::from(sea && wonder == 0 && !worked.contains(&(i as u32)));
                    let early = 32 * u16::from(early.contains(&(i as u32)));
                    // `RANGE` there.
                    let range = 64 * u16::from(self.land.high(i as u32));
                    // COBBLES in ground.wgsl. Read the age of the installed plan.
                    let tile = i as u32;
                    let paving = COBBLES
                        * u16::from(
                            town != 0
                                && self.towns.get(&tile).is_some_and(|t| {
                                    self.old_yards.get(&tile).map_or(t.of.1, |old| old.0)
                                        == towns::MEDIEVAL
                                }),
                        );
                    let sight_edge = SIGHT_EDGE
                        * u16::from((0..6).any(|e| {
                            noise::neighbor_index(i, e, sight.size[0], sight.size[1])
                                .and_then(|j| sight.tiles[j])
                                .is_some_and(|(_, other_live, _)| other_live != live)
                        }));
                    let seen = 1
                        + u16::from(live)
                        + burnt
                        + edge
                        + bare
                        + early
                        + range
                        + paving
                        + sight_edge;
                    let yard = work.map_or(0, |w| works::worn(w.model, w.turn));
                    let roads = u16::from(self.roads[i] & 63);
                    let square = match town {
                        0 => scatter::strays_byte(self.strays(i)),
                        _ => plan::square_byte(i),
                    };
                    [seen, ground | square << 8, kind, roads | town | yard << 8]
                }
                None => [0, 255, 0, 0],
            };
            self.hexes = (0..sight.tiles.len()).map(hex).collect();
            self.ground.write_hexes(q, &self.hexes);
        }
        let next = self.bare.iter().nth(most).copied();
        let rest = next.map(|t| self.bare.split_off(&t)).unwrap_or_default();
        let bare = std::mem::replace(&mut self.bare, rest);
        for (tile, growth) in self.plant(sight, &bare) {
            self.growth[tile as usize] = growth;
        }
    }

    /// Set the caravans on their roads.
    fn send_out(&mut self) {
        if self.caravans.is_empty() {
            return;
        }
        let mut caravans = std::mem::take(&mut self.caravans);
        caravans.bridges = self.bridges.iter().map(|b| (b.at, b.long())).collect();
        let [w, h] = self.size();
        let town = |i: usize| self.cities.iter().any(|c| c.tile as usize == i);
        caravans.lay(
            |tile, before, after| {
                let i = tile as usize;
                let bits = self.roads[i] & 63;
                let side = |to: u32| {
                    (0..6).find(|&e| noise::neighbor_index(i, e, w, h) == Some(to as usize))
                };
                let way = |e: usize| {
                    if town(i) {
                        // Straight, so that one is in line with its gateway before it shows.
                        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
                        let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                        let far = geom::HEX_W / 2.;
                        return vec![[x + far * cos, y + far * sin], [x, y]];
                    }
                    bridges::course(i, w, bits, e, None, self.strays(i))
                };
                let mut whole = before.and_then(side).map(way).unwrap_or_default();
                // A road with only two sides is one bend, which that already followed to its end.
                let bend = !town(i) && bits.count_ones() == 2 && before.is_some();
                if let Some(out) = after.and_then(side).filter(|_| !bend) {
                    whole.extend(way(out).into_iter().rev());
                }
                whole
            },
            |tile, at| {
                let city = self.cities.iter().find(|c| c.tile == tile)?;
                let large = houses(city);
                let lift = bridges::lift(&self.bridges, at, 1.);
                let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
                let at = [at[0] - x, at[1] - y];
                let Some(town) = self.towns.get(&tile) else {
                    if lift > 0. {
                        return Some([-1., large]);
                    }
                    return Some([(reach(city) - at[0].hypot(at[1])).max(0.), large]);
                };
                Some([town.plan.edge(at, lift, large), large])
            },
            // Nobody is seen in the fog, nor on a natural wonder, where the road has a way of its own.
            |tile| {
                let there = self.land.sight.as_ref().and_then(|s| s.tile(tile));
                there.is_some_and(|t| t.1) && self.land.wonder(tile).is_none()
            },
        );
        self.caravans = caravans;
    }

    /// The hexes with something on them that no tree beside it may hide, each with how far from its middle that reaches.
    /// A ruin is not among them: trees stand close about it, and only keep from before it ([`works::Feet::before`]).
    fn shown(&self) -> BTreeMap<usize, f32> {
        use packets::SiteKind::*;
        let front = |s: &&Site| !matches!(s.kind, Camp | Ruin);
        let fronts = self.sites.iter().filter(front).map(|s| s.tile);
        let wonders = (self.land.sight.iter()).flat_map(|s| self.land.wonders.all(s));
        let courts = fronts.chain(wonders.map(|w| w.0)).map(|t| (t, COURT));
        let built = self.landmarks().into_iter().map(|t| (t, LANDMARK));
        let ring = |c: &City| match c.walls {
            0 => reach(c),
            _ => reach(c) + 1.,
        };
        let towns = self.cities.iter().map(|c| (c.tile, ring(c)));
        courts
            .chain(built)
            .chain(towns)
            .map(|(t, r)| (t as usize, r))
            .collect()
    }

    /// What grows on these hexes.
    fn plant(&self, sight: &Sight, tiles: &BTreeSet<u32>) -> BTreeMap<u32, Growth> {
        let towns: BTreeSet<usize> = self.cities.iter().map(|c| c.tile as usize).collect();
        // On a wonder grows only what is its own, and no wood spills over from it.
        let built = self.landmarks();
        let wonder = |i: usize| {
            let i = i as u32;
            self.land.wonder(i).is_some() || built.binary_search(&i).is_ok()
        };
        let kinds: BTreeMap<usize, ImprovementKind> = self
            .improvements
            .iter()
            .map(|i| (i.tile as usize, i.kind))
            .collect();
        let known: Vec<usize> = tiles
            .iter()
            .map(|&t| t as usize)
            .filter(|&i| sight.tiles[i].is_some())
            .collect();
        let near: BTreeMap<usize, _> = (known.iter())
            .map(|&i| (i, self.off_towns(i as u32)))
            .collect();
        // From the land work on a hex, or a town that comes over from the next.
        let from_work = |i: usize, at: [f32; 2]| {
            let work = self.works.get(&(i as u32)).zip(self.feet.as_ref());
            let own = work.map_or(f32::MAX, |(w, feet)| feet.distance(w.placed(), at));
            let [x, y] = geom::center(i as i32 % sight.size[0], i as i32 / sight.size[0]);
            near.get(&i)
                .map_or(own, |far| own.min(far([x + at[0], y + at[1]])))
        };
        let river = |[x, y]: [f32; 2]| self.land.river_from(x, y);
        let water = |[x, y]: [f32; 2]| self.land.dry(x, y);
        let tile_outcrops: BTreeMap<usize, Vec<deposits::Outcrop>> = known
            .iter()
            .filter_map(|&i| {
                let list = deposits::outcrops(
                    sight,
                    i as u32,
                    towns.contains(&i),
                    wonder(i),
                    (self.roads[i], self.strays(i)),
                    |at| from_work(i, at),
                    water,
                );
                (!list.is_empty()).then_some((i, list))
            })
            .collect();
        let from_deposit = |i: usize, at: [f32; 2]| {
            let [mx, my] = geom::center(i as i32 % sight.size[0], i as i32 / sight.size[0]);
            tile_outcrops.get(&i).map_or(f32::MAX, |list| {
                list.iter()
                    .map(|o| (mx + at[0] - o.at[0]).hypot(my + at[1] - o.at[1]) - o.radius)
                    .fold(f32::MAX, f32::min)
            })
        };
        let shown = self.shown();
        // A ruin the seat only remembers opens the wood as well: a changed wood would tell that it was claimed.
        let before_ruin = |i: usize, at| {
            let work = self.works.get(&(i as u32)).zip(self.feet.as_ref());
            let ruin = work.filter(|(w, _)| w.model == "ruin");
            ruin.map_or(f32::MAX, |(w, feet)| feet.before(w.placed(), at))
        };
        let land = scatter::Land {
            size: sight.size,
            terrain: &|i| {
                let known = sight.tile(i as u32).map(|t| t.0);
                known.map(|t| if wonder(i) { Terrain::Mountains } else { t })
            },
            town: &|i| towns.contains(&i),
            shown: &|i, at| {
                let round = shown.get(&i).map_or(f32::MAX, |r| at[0].hypot(at[1]) - r);
                round.min(before_ruin(i, at))
            },
            road: &|i| self.roads[i],
            strays: &|i| self.strays(i),
            border: &|i| self.borders[i],
            works: &|i, at| {
                let work = self.works.get(&(i as u32)).zip(self.feet.as_ref());
                let floor = work.map_or(f32::MAX, |(w, feet)| feet.from_floor(w.placed(), at));
                let from = from_work(i, at).min(floor).min(from_deposit(i, at));
                // No tree stands in a field, inside a stockade or before a tomb. A ruin's wood comes close up to it, or its
                // hex would look like open grass.
                let site = |s: &Site| s.tile as usize == i && s.kind != packets::SiteKind::Ruin;
                let site = self.sites.iter().any(site);
                let open = site || kinds.get(&i) == Some(&ImprovementKind::Farm);
                if open {
                    from.min(at[0].hypot(at[1]) - 27.)
                } else {
                    from
                }
            },
            mill: &|i| kinds.get(&i) == Some(&ImprovementKind::LumberMill),
            water: &water,
        };
        let foot = |at: [f32; 2]| self.land.at(at[0], at[1]);
        let mut out: BTreeMap<u32, Growth> =
            tiles.iter().map(|&t| (t, Growth::default())).collect();
        for tree in scatter::trees(&known, &land) {
            out.entry(tree.tile)
                .or_default()
                .trees
                .push((foot(tree.at), tree));
        }
        for i in known {
            let (col, row) = (i as i32 % sight.size[0], i as i32 / sight.size[0]);
            let [mx, my] = geom::center(col, row);
            let own = out.entry(i as u32).or_default();
            if let Some(list) = tile_outcrops.get(&i) {
                own.deposits
                    .extend(list.iter().copied().map(|o| (foot(o.at), o)));
            }
            let farm = |i: usize| matches!(self.fields[i], 1 | 2) && sight.tiles[i].is_some();
            let tilled = farm(i);
            let burnt = self.burnt.contains(&(i as u32));
            if tilled {
                // A hedge stops at a road, at the sand of a beach, at a river and at a border's line.
                let strays = self.strays(i);
                let sandy = |i: usize| sight.tile(i as u32).is_some_and(|t| t.0 == Terrain::Desert);
                let next = |e| noise::neighbor_index(i, e, sight.size[0], sight.size[1]);
                let desert = sandy(i) || (0..6).filter_map(next).any(sandy);
                let open = |at: [f32; 2]| {
                    let own = [at[0] - mx, at[1] - my];
                    from_work(i, own) > 1.
                        && scatter::from_road(own, self.roads[i], strays) > scatter::ROAD + 1.5
                        && scatter::from_border(own, self.borders[i]) > 1.
                        && self.land.river_from(at[0], at[1]) > 2.5
                        && self.land.off_sand(at[0], at[1], desert) > 1.5
                };
                let beside = |e: &usize| {
                    noise::neighbor_index(i, *e, sight.size[0], sight.size[1]).is_some_and(farm)
                };
                let farms = (0..6).filter(beside).fold(0, |bits, e| bits | 1 << e);
                let mut bushes = growth::bushes(col, row, farms, self.fields[i] == 2, open);
                if burnt {
                    bushes.iter_mut().for_each(|b| b.shade *= 0.35);
                }
                let bushes = bushes.into_iter();
                own.bushes.extend(bushes.map(|b| (foot(b.at), i as u32, b)));
            }
            if let Some((work, feet)) = self.works.get(&(i as u32)).zip(self.feet.as_ref()) {
                let strays = self.strays(i);
                let open = |own: [f32; 2], room: f32| {
                    let [x, y] = [mx + own[0], my + own[1]];
                    from_work(i, own) > room
                        && scatter::from_road(own, self.roads[i], strays) > scatter::ROAD + room
                        && scatter::from_border(own, self.borders[i]) > 0.5
                        && self.land.river_from(x, y) > 2. + room
                        && self.land.inland(x, y) > 2. + room
                };
                let fence = feet.fence(work.placed(), i as u32, self.roads[i], |at| open(at, 0.8));
                let herd = feet.herd(work.placed(), i as u32, open);
                own.loose
                    .extend(fence.into_iter().chain(herd).map(|(model, [a, b], turn)| {
                        let at = [mx + a, my + b];
                        (foot(at), i as u32, (model, at, turn))
                    }));
            }
            let bare = tilled || burnt || wonder(i);
            let road = |at| match towns.contains(&i) {
                true => plan::from_roads(at, plan::square(i), self.roads[i]),
                false => scatter::from_road(at, self.roads[i], self.strays(i)),
            };
            let clear = |[x, y]: [f32; 2]| {
                let at = [x - mx, y - my];
                let town = match self.towns.get(&(i as u32)) {
                    Some(town) => town.plan.distance(at) < 3.,
                    None => towns.contains(&i) && at[0].hypot(at[1]) < 32.,
                };
                self.land.grassy(x, y)
                    && !bare
                    && !town
                    && (land.works)(i, at) > 2.
                    && road(at) > scatter::ROAD + 1.
            };
            // Only hills on plains or desert have exposed ledges.
            let ledges = matches!(sight.tile(i as u32), Some((Terrain::Hills, ..)))
                && matches!(land::open_ground(sight, i as u32), Some(0 | 2));
            let tufts = growth::tufts(sight, i as u32, clear)
                .into_iter()
                .filter(|t| {
                    if !ledges {
                        return true;
                    }
                    let [x, y] = t.at;
                    let dx = self.land.at(x + 1., y) - self.land.at(x - 1., y);
                    let dy = self.land.at(x, y + 1.) - self.land.at(x, y - 1.);
                    dx * dx + dy * dy < 1.1 * 1.1
                });
            let reeds = growth::reeds(sight, i as u32, river).into_iter();
            // A river runs on into the sea, and its reeds do not.
            let open = |t: &growth::Tuft| {
                road([t.at[0] - mx, t.at[1] - my]) > scatter::ROAD + 1.
                    && self.land.inland(t.at[0], t.at[1]) > 4.
            };
            own.tufts
                .extend(tufts.chain(reeds.filter(open)).map(|t| (foot(t.at), t)));
            let ores = tile_outcrops.contains_key(&i);
            let off_line = |at: [f32; 2]| {
                clear(at) && scatter::from_border([at[0] - mx, at[1] - my], self.borders[i]) > 1.5
            };
            let wild = growth::wild(sight, i as u32, ores, river, off_line).into_iter();
            own.wild.extend(wild.map(|t| (foot(t.at), t)));
        }
        out.values_mut().for_each(Growth::enclose);
        out
    }

    fn view_uniform(&self, view: &View, sun: &light::Sun, density: f32, seconds: f32) -> Uniform {
        Uniform {
            view: view.matrix().to_cols_array(),
            sun_view: sun.view.to_cols_array(),
            back: view.matrix().inverse().to_cols_array(),
            eye: view.eye_at(),
            seconds,
            sun: light::SUN.into(),
            shadow_texel: sun.texel(light::shadow_side(self.light.low)),
            reach: [
                1. / sun.reach.x,
                1. / sun.reach.y,
                sun.reach.z,
                view.depth() * density,
            ],
            marks: self.marks,
            empire: self.empire,
            near: [
                if self.shows_close() { view.zoom } else { 0. },
                density,
                0.,
                0.,
            ],
            windows: self.windows.rows(),
        }
    }

    /// Paint one batch of pending ground pages for the current view without running the
    /// shadow, model, or final color passes. Returns `true` while more pages remain to paint.
    pub fn paint_ground(&mut self, d: &Device, q: &Queue, size: [u32; 2], seconds: f32) -> bool {
        let Some(view) = self.view else { return false };
        self.prepare(d, q);
        self.ground.bind(d);
        let low = !self.high_quality();
        let size = finish::scene_size(size, view.size, low);
        let density = size[0] as f32 / view.size[0];
        let [w, h] = self.size();
        let bounds = [
            -40.,
            -44.,
            geom::HEX_W * w as f32 + 8.,
            geom::ROW_H * h as f32 - 10.,
        ];
        let sun = light::Sun::over(&view, bounds);
        let list = self.wanted_pages(&view, density, bounds, pages::EACH);
        let all = self.pages.moved().then(|| self.pages.places());
        if !list.is_empty() || all.is_some() {
            let uniform = self.view_uniform(&view, &sun, density, seconds);
            q.write_buffer(&self.light.uniform, 0, bytemuck::bytes_of(&uniform));
            let mut encoder = d.create_command_encoder(&Default::default());
            self.ground
                .paint(d, q, &mut encoder, &self.light.blind, &list, all);
            q.submit([encoder.finish()]);
        }
        self.pages.waiting()
    }

    /// Draw one frame, `size` device pixels across and down, seen as [`Self::set_view`] last said.
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        screen: &TextureView,
        size: [u32; 2],
        seconds: f32,
    ) {
        let Some(view) = self.view else { return };
        self.unseen = false;
        self.prepare(d, q);
        self.ground.bind(d);
        let low = !self.high_quality();
        let size = finish::scene_size(size, view.size, low);
        let density = size[0] as f32 / view.size[0];
        let [w, h] = self.size();
        let bounds = [
            -40.,
            -44.,
            geom::HEX_W * w as f32 + 8.,
            geom::ROW_H * h as f32 - 10.,
        ];
        let (sees, sun) = (view.sees(), light::Sun::over(&view, bounds));
        self.drawn = seconds;
        let sight = self.land.sight.as_ref();
        self.settling
            .start(seconds, sight, |kind, tile| match kind {
                Kind::Work => self.works.contains_key(&tile),
                Kind::Town => self.towns.contains_key(&tile),
                Kind::Wonder => self
                    .landmarks
                    .iter()
                    .any(|l| l.0 == tile && self.places.contains_key(&l.pack())),
            });
        let hidden = |kind, tile: u32| self.settling.hidden(kind, tile, seconds);
        let settling = &self.settling;
        (self.replaced).retain(|&tile, _| settling.came(Kind::Work, tile).is_some());
        let over = |t: &u32| !hidden(Kind::Town, *t);
        // Use the buildings' clock, including when motion is off or the town
        // has left sight. Replace only this layer of the ground texture.
        let mut changed_surface = false;
        for (tile, (age, _)) in self.old_yards.extract_if(.., |t, _| over(t)) {
            if let Some((index, (_, town))) = self
                .towns
                .iter()
                .take(MOST_YARDS)
                .enumerate()
                .find(|(_, (t, _))| **t == tile)
            {
                if (age == towns::MEDIEVAL) != (town.of.1 == towns::MEDIEVAL) {
                    self.hexes[tile as usize][0] ^= COBBLES;
                    changed_surface = true;
                }
                self.ground.write_yard(q, index, &town.yard);
                self.pages.change(land::around(tile, w, TOWN));
            }
        }
        for tile in self.outgrown.extract_if(.., over) {
            self.models.raze(d, &old_town(tile));
            self.models.raze(d, &old_walls(tile));
            self.flags.forget(tile);
        }
        let units = self.poses.iter().map(|p| p.at);
        let seen = |[x, y]: [f32; 2]| sees([x, y, 12.], 60.);
        let unveiled = (self.unveil).frame(&self.hexes, [w, h], seconds, units, seen);
        if let Some(hexes) = unveiled {
            self.ground.write_hexes(q, &hexes);
        } else if changed_surface {
            self.ground.write_hexes(q, &self.hexes);
        }
        self.caravans.go(seconds);
        self.close_units(d, &view, density, &sees);
        let took = self.took_in;
        self.close_up(d);
        // Flat land has no shadows, so nothing casts one.
        let lights = sun.sees();
        let [flat, sunk, paper, _] = self.empire;
        let sunlit = |p: [f32; 3], radius: f32| flat < 1. && lights(p, radius);
        self.crowd(&view, density, &sees, &sunlit);
        self.crowds.iter_mut().for_each(|c| c.send(d, q));
        let stirs = |v: f32| v < 1. && seconds > 0.;
        if paper < 1. && self.fish.swim(d, q, seconds, &sees, scale(&view, 1.)) && stirs(paper) {
            self.ambient = self.ambient.max(8);
        }
        self.afloat.send(d, q);
        self.rings.send(d, q);
        let near = scale(&view, 1.);
        let windows = &self.windows;
        if (self.flags).fly(d, q, &self.cities, &self.land, &sees, near, windows) && stirs(sunk) {
            self.ambient = self.ambient.max(8);
        }
        self.discs.send(d, q);
        self.campfires.light(d, q, &mut self.fires, &view);
        self.hexes(d, q, &view, density, &sees, &sunlit);
        (self.spray).rise(d, q, &self.falls, &self.dust, seconds);
        let uniform = self.view_uniform(&view, &sun, density, seconds);
        q.write_buffer(&self.light.uniform, 0, bytemuck::bytes_of(&uniform));
        self.warm_close(d, q);
        let marks = std::mem::take(&mut self.marks_uploaded);
        let heavy_upload = took || marks;
        let mut most = if heavy_upload {
            0
        } else if self.pages.zooming_view(&view, density) {
            pages::zooming(density)
        } else {
            pages::shown(density)
        };
        if self.opening {
            most = pages::EACH;
            // The first picture comes as soon as it can, with one batch.
            let more = if self.pages.still(&view, density) {
                OPENING - 1
            } else {
                0
            };
            for _ in 0..more {
                let list = self.wanted_pages(&view, density, bounds, most);
                if list.is_empty() {
                    break;
                }
                let all = self.pages.moved().then(|| self.pages.places());
                let mut encoder = d.create_command_encoder(&Default::default());
                self.ground
                    .paint(d, q, &mut encoder, &self.light.blind, &list, all);
                q.submit([encoder.finish()]);
            }
        }
        let mut encoder = d.create_command_encoder(&Default::default());
        let list = self.wanted_pages(&view, density, bounds, most);
        self.opening &= self.pages.waiting();
        let all = self.pages.moved().then(|| self.pages.places());
        self.ground
            .paint(d, q, &mut encoder, &self.light.blind, &list, all);
        self.run_passes(d, &mut encoder, screen, size);
        q.submit([encoder.finish()]);
        self.pictured();
    }

    /// Every pass of a frame, once its rows are sent and its pages painted. [`Self::warm`] runs them too, ahead of the first frame.
    fn run_passes(
        &mut self,
        d: &Device,
        encoder: &mut CommandEncoder,
        to: &TextureView,
        size: [u32; 2],
    ) {
        let Some(groups) = &self.ground.groups else {
            return;
        };
        let low = !self.high_quality();
        self.models.prepare(d, &self.crowds);
        let targets = self.finish.targets(d, size, low);
        let [flat, sunk, paper, _] = self.empire;
        for sun in [true, false] {
            if sun && flat >= 1. {
                continue;
            }
            let color = wgpu::RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(&targets.picture),
                ops: Operations {
                    load: LoadOp::Clear(FOG),
                    store: StoreOp::Discard,
                },
            };
            let colors = [Some(color)];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if sun { "sun" } else { "board" }),
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: if sun {
                        &self.light.dark
                    } else {
                        &targets.depth
                    },
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: if low && !sun {
                            StoreOp::Discard
                        } else {
                            StoreOp::Store
                        },
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(
                0,
                if sun {
                    &self.light.blind
                } else {
                    &self.light.lit
                },
                &[],
            );
            self.models
                .draw(&mut pass, &self.crowds[usize::from(sun)], sun, groups);
            self.ground
                .draw(&mut pass, &self.shown[usize::from(sun)], sun);
            if let Some((own, nobody)) = &self.close_units.warms {
                self.models
                    .warm_growing(&mut pass, own, nobody, groups, sun);
            }
            if !sun {
                if sunk < 1. {
                    self.flags.draw(&mut pass);
                }
                if paper < 1. {
                    self.fish.draw(&mut pass, groups);
                }
                self.afloat.draw(&mut pass, groups);
                self.rings.draw(&mut pass, groups);
                self.models.draw_fading(&mut pass, &self.crowds[0], groups);
                self.discs.draw(&mut pass);
                self.spray.draw(&mut pass);
                self.campfires.draw(&mut pass);
            }
            drop(pass);
            if sun {
                self.light.casters.find(encoder, &self.light.blind);
            }
        }
        self.finish.draw(encoder, &self.light.lit, to);
    }

    fn wanted_pages(
        &mut self,
        view: &View,
        density: f32,
        bounds: land::Rect,
        most: usize,
    ) -> Vec<(pages::Key, u32)> {
        let Some(sight) = &self.land.sight else {
            return vec![];
        };
        let [w, h] = sight.size;
        // A slope that faces the eye shows its paint larger than flat ground does.
        let steep = |view: &View| {
            let sees = view.sees();
            let seen = |&&(at, _): &&pages::Slope| sees([at[0], at[1], 10.], 45.);
            self.steep.iter().filter(seen).copied().collect()
        };
        let bare = |[x0, y0, x1, y1]: land::Rect| {
            let row = |y: f32| (y / geom::ROW_H) as i32;
            let col = |x: f32| (x / geom::HEX_W) as i32;
            let near = |r: i32, c: i32| {
                let [x, y] = geom::center(c, r);
                x + 40. > x0 && x - 40. < x1 && y + 40. > y0 && y - 40. < y1
            };
            let mut hexes = ((row(y0) - 1).max(0)..=(row(y1) + 1).min(h - 1)).flat_map(|r| {
                ((col(x0) - 2).max(0)..=(col(x1) + 1).min(w - 1)).map(move |c| (r, c))
            });
            !hexes.any(|(r, c)| near(r, c) && sight.tile((r * w + c) as u32).is_some())
        };
        self.pages.next(view, density, bounds, steep, bare, most)
    }

    /// The hexes in sight, each as fine as its land and its size on the screen ask for, and their sides that face the unknown.
    fn hexes(
        &mut self,
        d: &Device,
        q: &Queue,
        view: &View,
        density: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
        sunlit: &impl Fn([f32; 3], f32) -> bool,
    ) {
        let Some(sight) = &self.land.sight else {
            return;
        };
        let [w, h] = sight.size;
        let near = scale(view, density);
        let flat = self.empire[0] >= 1.;
        /// The hexes at each of three finenesses, then their sides that face the unknown.
        type Lists = ([Vec<[f32; 2]>; 3], Vec<[f32; 3]>);
        let mut lists: [Lists; 2] = Default::default();
        for i in 0..w * h {
            let Some((terrain, ..)) = sight.tile(i as u32) else {
                continue;
            };
            let at = geom::center(i % w, i / w);
            let middle = [at[0], at[1], 12.];
            let shown = [sees(middle, 60.), sunlit(middle, 60.)];
            if shown == [false; 2] {
                continue;
            }
            let finer = |a, b| {
                let px = near(middle);
                if px > a {
                    0
                } else if px > b {
                    1
                } else {
                    2
                }
            };
            let cut = match terrain {
                _ if flat => 2,
                Terrain::Mountains => finer(1.9, 0.9),
                Terrain::Hills => finer(3.6, 1.1),
                Terrain::Ocean | Terrain::Coast => 2,
                _ if self.land.mountainous(i as u32) => finer(3.6, 1.1),
                _ => finer(7., 2.),
            };
            if shown[0] {
                lists[0].0[cut].push(at);
            }
            if shown[1] {
                lists[1].0[cut].push(at);
            }
            for e in sight.open(i as u32) {
                let side = [at[0], at[1], e as f32 * FRAC_PI_3];
                if shown[0] {
                    lists[0].1.push(side);
                }
                if shown[1] {
                    lists[1].1.push(side);
                }
            }
        }
        for (shown, (hexes, open)) in self.shown.iter_mut().zip(lists) {
            for (rows, list) in shown.hexes.iter_mut().zip(hexes) {
                rows.set(d, q, &list);
            }
            shown.open.set(d, q, &open);
        }
    }

    /// Everything solid in sight, and everything whose shadow is.
    fn crowd(
        &mut self,
        view: &View,
        density: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
        sunlit: &impl Fn([f32; 3], f32) -> bool,
    ) {
        self.ambient = 0;
        self.rising = self.more_to_come || self.close_units.rising();
        self.falls.clear();
        self.dust.clear();
        self.afloat.laps.clear();
        self.rings.list.clear();
        self.discs.list.clear();
        self.fires.clear();
        self.crowds.iter_mut().for_each(Crowd::clear);
        let [_, sunk, _, units] = self.empire;
        if sunk >= 1. && units >= 1. {
            self.windows = Default::default();
            return;
        }
        // Whatever is not a unit has gone into the ground first.
        let small = 1. - units;
        let pieces: Vec<_> = (self.poses.iter())
            .map(|p| (self.piece(p), self.feet(p), self.gear(p.gear)))
            .collect();
        let places: BTreeMap<u32, Place> = self.places().collect();
        let built: Vec<_> = (self.landmarks.iter())
            .filter(|l| self.solid(l))
            .copied()
            .collect();
        let near = scale(view, density);
        let shows = |middle, radius| sees(middle, radius) || sunlit(middle, radius);
        let fine = self.shows_close();
        let (eye, sun) = self.crowds.split_at_mut(1);
        let (land, models) = (&self.land, &self.models);
        let live = |tile: u32| {
            land.sight
                .as_ref()
                .and_then(|s| s.tile(tile))
                .is_some_and(|t| t.1)
        };
        let (settling, now) = (&self.settling, self.drawn);
        let (dust, rising) = (&mut self.dust, &mut self.rising);
        // The dust round something new, if any of it is in view.
        let mut puff = |kind, tile: u32, at: [f32; 3], [wide, high]: [f32; 2]| {
            let Some(age) = settling.dust(kind, tile, now).filter(|_| live(tile)) else {
                return;
            };
            if sees(
                [at[0], at[1], at[2] + high / 2.],
                1.6 * wide.hypot(high) + 12.,
            ) {
                let own = 4 * tile + kind as u32;
                dust.push(dust::Cloud {
                    at,
                    wide,
                    high,
                    age,
                    own,
                });
                *rising = true;
            }
        };
        // `fine` is how many device pixels high a thing has to show for each finer level. `close` is the finer copy that the eye
        // sees instead.
        let mut put = |pack: usize,
                       model: &pack::Model,
                       stand: Stand,
                       fine: [f32; 2],
                       wide: f32,
                       close: Option<((usize, &pack::Level), [i16; 2])>| {
            if stand.scale <= 0. {
                return false;
            }
            let middle = [
                stand.at[0],
                stand.at[1],
                stand.at[2] + model.high * stand.scale / 2.,
            ];
            let radius = (model.radius.hypot(model.high / 2.)) * stand.scale * wide;
            let pixels = near(middle) * model.high * stand.scale;
            let last = model.levels.len() - 1;
            let level = copy(pixels, fine);
            let visible = sees(middle, radius);
            if visible {
                if let Some(((pack, level), grow)) = close {
                    eye[0].add(pack, level, Stand { grow, ..stand });
                } else {
                    eye[0].add(pack, &model.levels[level.min(last)], stand);
                }
            }
            // The shadow of what is half there pales too, and sooner (`half_there` in models.wgsl).
            if sunlit(middle, radius) {
                sun[0].add(pack, &model.levels[(level + 1).min(last)], stand);
            }
            visible
        };
        let mut room = Vec::new();
        let mut wide_units = BTreeSet::new();
        let mut shown = Vec::new();
        for (p, ((name, piece), [x, y], gear_at)) in self.poses.iter().zip(pieces) {
            let unit = &self.units[p.unit];
            let Some((pack, loaded)) = models.find(&name) else {
                continue;
            };
            let p = p.for_gait(loaded.gait.as_ref());
            let base = loaded.base.map_or(0., |b| b.radius);
            let scale = loaded.base.map_or(1., |b| b.scale);
            // Wheels, links and clip strides are measured in the pack's own units.
            let rolled = p.rolled / scale;
            let over = match bridges::lift(&self.bridges, [x, y], base) * p.lifted(land.width()) {
                0. => f32::MIN,
                up => land::BANK + up,
            };
            let on = places.get(&p.home).map_or(0., |Place([e, s], up)| {
                let [a, b] =
                    geom::center(p.home as i32 % land.width(), p.home as i32 / land.width());
                up * (1. - relief::smooth(4., 12., (a + e - x).hypot(b + s - y)))
            });
            // It stands on the land itself, so the stone its figure was made on would lie under the ground. An aircraft hangs in
            // the air as high as on its rod, where its flights begin and end.
            let stone = if flight::flies(&name) {
                0.
            } else {
                rings::STONE
            };
            let ground = land.under(x, y, rings::FEET * base);
            let feet = ground.max(over) + on;
            let at = [x, y, feet - stone];
            let march = loaded.clips.get("march");
            // pose_units already rejects tiles that are only remembered.
            // Whatever has no march, such as an aircraft, stands as it glides along.
            // Without a movement of its own for a blow it goes on standing, and only leans.
            let own = |c: &&str| !matches!(*c, "march" | "hit") || loaded.clips.contains_key(*c);
            let clip = p.clip.filter(own);
            let idle = loaded.idle.filter(|_| self.drawn > 0. && clip.is_none());
            let mut base_blend = [0; 4];
            let gait = loaded.gait.as_ref();
            let gun = name == "unit-gun" && gait.is_none();
            // Keep the wheel angle through a strike or fall as well as at rest.
            if let Some(clip) = march.filter(|_| gun) {
                let ([a, b], part) = clip.at(rolled / clip.stride);
                base_blend = [0, part, a as u8, b as u8];
            }
            // The belts and wheels of a pack that rests where its march left it stay there too, under a shot or a fall.
            let belts = !gun
                && gait.is_none()
                && loaded.idle.is_none()
                && clip.is_some_and(|c| c != "march");
            if let Some(clip) = march.filter(|_| belts) {
                let ([a, b], part) = clip.at(rolled / clip.stride);
                base_blend = [0, part, a as u8, b as u8];
            }
            let sample_pose = |slot_id: u32, slot: usize| -> ([u16; 2], u8, [u8; 4]) {
                let mut sb = base_blend;
                let (sr, sp) = match (clip, march) {
                    (Some("march") | None, Some(mc))
                        if loaded.idle.is_none() && !gun && gait.is_none() =>
                    {
                        mc.at(rolled / mc.stride)
                    }
                    (Some("march"), Some(mc)) => {
                        let steps = gait.map_or(p.steps, |g| 2. * g.cycles * p.steps);
                        // A pack that says how it walks has said how many steps that is.
                        let bones = if gait.is_some() { 0 } else { loaded.bones };
                        let (phase, rest) = march::step(p.share, steps, bones);
                        let rest = p.closing.map_or(rest, |ms| march::close(rest, ms));
                        sb[0] = rest;
                        if let Some(idle_clip) = loaded.idle {
                            sb = idle_clip.under(slot_id, self.drawn, rest);
                        }
                        mc.at(phase + march::apart(slot_id, gait))
                    }
                    (Some(key), _) => match key {
                        "fall" => fell(&loaded.clips, p.steps),
                        _ => loaded.clips.get(key),
                    }
                    .map_or(([0; 2], 0), |c| {
                        let s_share = stagger_share(key, p.share, unit.id, slot);
                        if let Some(idle_clip) = loaded.idle {
                            sb = idle_clip.under(slot_id, self.drawn, idle::kept(key, s_share));
                        }
                        c.at(s_share)
                    }),
                    (None, _) => {
                        idle.map_or(([0; 2], 0), |idle_clip| idle_clip.at(slot_id, self.drawn))
                    }
                };
                (sr, sp, sb)
            };
            let [r, g, b, _] = unit.color;
            if let Some(air) = p.air {
                let Some(model) = loaded.aloft.as_ref().filter(|_| p.fade < 1.) else {
                    continue;
                };
                let (rows, part, blend) = sample_pose(unit.id, 0);
                let mut body = Stand {
                    scale: scale * small,
                    rows,
                    blend,
                    owner: [r, g, b, part],
                    ..Stand::new([x, y, 0.], p.heading, true)
                };
                air.put(&mut body);
                let visible = put(
                    pack,
                    model,
                    body,
                    PIECES_FINE.map(|k| k * model.high),
                    2.,
                    None,
                );
                if let Some(flight) = loaded.flight.as_ref().filter(|_| visible) {
                    let discs = flight.discs(unit.id, &body, self.drawn);
                    self.discs.list.extend(discs);
                }
                continue;
            }
            let hull = afloat::hull(piece);
            let boat = hull.is_some();
            if let Some(model) = loaded.pack.models.get(piece).filter(|_| p.fade < 1.) {
                let base = loaded.base.map_or(model.radius, |b| b.radius);
                let formation = if boat {
                    SquadFormation::SINGLE
                } else {
                    squad_formation(piece, unit.kind, self.unit_squads)
                };
                let is_squad = formation.slots.len() > 1;
                let active_count = if is_squad {
                    squad_alive(formation.slots.len(), unit.hp)
                } else {
                    1
                };
                let ring_radius = if is_squad {
                    base * formation.ring_scale * small
                } else {
                    base * (1. + scale) / 2. * small
                };
                // Keep the top of the stone at the same height on land, on a bridge or at sea.
                let buried = loaded.base.map_or(0., |b| (scale - 1.) * b.high);
                let high = model.high * scale * formation.figure_scale - buried;
                let down = if boat {
                    p.sunk(high, base) + afloat::DRAFT * scale
                } else {
                    0.
                };
                let at = [x, y, at[2] - down];
                let stand_base = if is_squad {
                    ring_radius.max(base)
                } else {
                    base
                };
                room.push(scatter::Stand {
                    at: [x, y],
                    base: stand_base,
                    high: (high - down).max(0.),
                });
                shown.push(windows::Piece {
                    at: [x, y, at[2] + down],
                    base: stand_base,
                    high: (high - down).max(0.),
                });
                let base_turn = p.turn(loaded.base.map_or(0., |b| b.rest));
                let carriage = if loaded.flight.is_some() {
                    lean::FLIES
                } else if lean::drives(unit.kind) {
                    lean::ROLLS
                } else if matches!(piece, "horseman" | "cavalry") {
                    match (p.clip, p.steps) {
                        (Some("fall"), 1.) => lean::RIDES_LEFT,
                        _ => lean::RIDES,
                    }
                } else if matches!(piece, "cataphract" | "keshig" | "cuirassier") {
                    lean::RIDES_LEFT
                } else if piece == "rider" {
                    match (p.clip, p.steps) {
                        // Facing NE (steps == 3), the Knight's cast shadow is short and contact shade
                        // makes up a larger share, so it sinks evenly instead of capping on frame 1.
                        (Some("fall"), 3.) => lean::RIDES,
                        _ => lean::RIDES_LOW,
                    }
                } else {
                    lean::STANDS
                };
                // A boat asks for its frames with the swell below, and for none where that can't be seen.
                // Squads on High quality at play/near zoom use 20 Hz so soldiers breathe smoothly;
                // keep 4 Hz when squads are off, on Low quality, or zoomed out to save battery.
                if idle.is_some() && !boat {
                    let middle = [x, y, at[2] + high / 2.];
                    if sees(middle, (model.radius * scale).hypot(high / 2.)) {
                        let flies = flight::flies(&name);
                        let rate = if flies {
                            flight::rate(near(middle))
                        } else if is_squad && !self.light.low && view.zoom >= SQUAD_IDLE_ZOOM {
                            20
                        } else {
                            4
                        };
                        self.ambient = self.ambient.max(rate);
                    }
                }
                let wide = models::unit_extent(piece, p.clip);
                let close = (self.close_units.level(unit.id, &name))
                    .and_then(|(level, grown)| Some((models.close(&name, piece, level)?, grown)));
                // Pick one shared LOD level for the whole squad at the unit center so squad members
                // never straddle an LOD boundary and split into two instanced draw calls.
                let unit_fine = if is_squad {
                    let unit_pixels = near([x, y, at[2] + high / 2.])
                        * model.high
                        * scale
                        * formation.figure_scale
                        * small;
                    match copy(unit_pixels, PIECES_FINE.map(|k| k * model.high)) {
                        0 => [0., 0.],
                        1 => [f32::MAX, 0.],
                        _ => [f32::MAX, f32::MAX],
                    }
                } else {
                    PIECES_FINE.map(|k| k * model.high)
                };
                let much = rings::shown(p.clip, p.share, p.fade);
                let mut visible = false;
                let mut lap = None;
                let mut first_body = None;
                let (turn_sin, turn_cos) = base_turn.sin_cos();
                let mut ao_spots: [(f32, f32, f32, f32); 4] = [(0., 0., 0., 0.); 4];
                let mut ao_len = 0usize;

                for slot in 0..active_count {
                    let slot_id = if is_squad {
                        unit.id.wrapping_mul(7).wrapping_add(slot as u32)
                    } else {
                        unit.id
                    };
                    let (sx, sy, member_scale, member_turn) = if is_squad {
                        let [lx0, ly0] = formation.slots[slot];
                        // Pull a lone battered survivor gently toward the ring centre.
                        let spread = if active_count == 1 { 0.35 } else { 1.0 };
                        let jx = (noise::hash3(unit.id as i32, slot as i32, 31) as f32 - 0.5)
                            * 2.
                            * formation.pos_jitter;
                        let jy = (noise::hash3(unit.id as i32, slot as i32, 53) as f32 - 0.5)
                            * 2.
                            * formation.pos_jitter;
                        let lx = lx0 * spread + jx;
                        let ly = ly0 * spread + jy;
                        // Matches `turned()` in models.wgsl: local +y is forward, +x is right.
                        let wx = turn_cos * lx - turn_sin * ly;
                        let wy = turn_sin * lx + turn_cos * ly;
                        let yaw_amp = if clip == Some("strike") { 0.07 } else { 0.14 };
                        let dyaw = (noise::hash3(unit.id as i32, slot as i32, 79) as f32 - 0.5)
                            * 2.
                            * yaw_amp;
                        let dscale = 1.
                            + (noise::hash3(unit.id as i32, slot as i32, 97) as f32 - 0.5) * 0.07;
                        (
                            x + wx,
                            y + wy,
                            scale * formation.figure_scale * dscale,
                            base_turn + dyaw,
                        )
                    } else {
                        (x, y, scale, base_turn)
                    };
                    let (slot_rows, slot_part, slot_blend) = sample_pose(slot_id, slot);
                    let (member_ground, member_feet, member_z) = if is_squad {
                        let mg = land.under(sx, sy, rings::FEET * base * formation.figure_scale);
                        let mf = mg.max(over) + on;
                        (mg, mf, mf - stone * member_scale * small)
                    } else {
                        // Single-figure units keep the exact legacy height calculation.
                        (ground, feet, at[2] - buried + stone * scale * units)
                    };
                    let mut body = Stand {
                        scale: member_scale * small,
                        rows: slot_rows,
                        blend: slot_blend,
                        owner: [r, g, b, slot_part],
                        // It shrinks onto the ground under its feet, not into the stone it was made on.
                        ..Stand::new([sx, sy, member_z], member_turn, true)
                    };
                    body.tint[3] = p.shows(boat);
                    if gait.is_some() {
                        [body.tint[0], body.tint[1]] = march::rolled(rolled);
                    } else if belts {
                        body.tint[0] = 0;
                    }
                    if let Some(hull) = hull {
                        let middle = |tile: u32| {
                            geom::center(tile as i32 % land.width(), tile as i32 / land.width())
                        };
                        let home = middle(p.home);
                        let harbour = self.cities.iter().any(|c| {
                            let [a, b] = middle(c.tile);
                            (a - home[0]).hypot(b - home[1]) < 1.1 * geom::HEX_W
                        });
                        let shown = afloat::takes(
                            afloat::rests(p.clip, p.share, p.steps),
                            harbour,
                            near(at),
                        );
                        afloat::ride(&mut body, unit.id, home, self.drawn, shown);
                        lean::heel(&mut body, p.lean);
                        lap = (shown > 0.).then_some(afloat::Lap {
                            at: [x, y],
                            turn: body.turn,
                            shown: shown * f32::from(p.shows(true) - 128) / 127.,
                            tip: body.tip,
                            hull,
                        });
                    } else {
                        lean::give(&mut body, p.lean, carriage);
                        if p.clip == Some("fall") && lean::explodes(unit.kind) {
                            lean::char(&mut body, p.share);
                        }
                    }
                    let slot_vis = put(pack, model, body, unit_fine, wide, close);
                    visible |= slot_vis;
                    if slot == 0 {
                        first_body = Some(body);
                    }
                    if is_squad && slot_vis && ao_len < 4 {
                        let ao_r =
                            formation.ao_radius * (member_scale / (scale * formation.figure_scale));
                        let ao_floor = if member_feet > member_ground {
                            member_feet
                        } else {
                            f32::MIN
                        };
                        ao_spots[ao_len] = (sx, sy, ao_r * small, ao_floor);
                        ao_len += 1;
                    }
                }
                if visible && much * small > 0. {
                    if base > 15.624 {
                        // Wider than a Horseman.
                        wide_units.insert(p.home);
                    }
                    // Squads use Variant D's subtle translucent outer ring + per-soldier ground contact AO;
                    // single-figure units (and squads OFF) keep the legacy ring unchanged.
                    let ring_r = if is_squad { -ring_radius } else { ring_radius };
                    self.rings.list.push(rings::Ring {
                        at: [x, y],
                        // Wider round a machine that outgrows its stone, so that its hull never hides the colour.
                        radius: ring_r,
                        floor: if feet > ground { feet } else { f32::MIN },
                        color: [r, g, b, (255. * much).round() as u8],
                    });
                    for &(ax, ay, ar, afloor) in &ao_spots[..ao_len] {
                        if ar > 0. {
                            self.rings.list.push(rings::Ring {
                                at: [ax, ay],
                                // Encoded <= -AO_OFFSET so rings.wgsl shades a soft per-soldier contact AO shadow
                                // in the exact same instanced draw call (zero extra draw calls).
                                radius: -rings::AO_OFFSET - ar,
                                floor: afloor,
                                color: [0, 0, 0, (255. * much).round() as u8],
                            });
                        }
                    }
                }
                if let Some(lap) = lap.filter(|_| visible) {
                    self.afloat.laps.push(lap);
                    if let Some(body) = first_body {
                        let (middle, radius) = afloat::bound(body.at, model.radius * scale, high);
                        if self.drawn > 0. && sees(middle, radius) {
                            self.ambient = self.ambient.max(afloat::RATE);
                        }
                    }
                }
                if let (Some(flight), Some(body)) =
                    (loaded.flight.as_ref().filter(|_| visible), first_body)
                {
                    let discs = flight.discs(unit.id, &body, self.drawn);
                    self.discs.list.extend(discs);
                }
            }
            // A boat carries it out of sight.
            let gear = unit.gear.filter(|_| !boat && p.fade < 1.);
            if let Some((pack, model)) = gear.and_then(|g| {
                let (pack, loaded) = models.find(GEAR)?;
                Some((pack, loaded.pack.models.get(g.model())?))
            }) {
                let [x, y] = gear_at;
                let down = p.sunk(model.high, model.radius);
                room.push(scatter::Stand {
                    at: [x, y],
                    base: model.radius,
                    high: (model.high - down).max(0.),
                });
                shown.push(windows::Piece {
                    at: [x, y, land.at(x, y)],
                    base: model.radius,
                    high: (model.high - down).max(0.),
                });
                let mut body = Stand::new([x, y, land.at(x, y) - down], 0., true);
                body.tint[3] = p.shows(true);
                if body.fades() {
                    body.tint[2] = lean::WHOLE;
                }
                put(
                    pack,
                    model,
                    body,
                    PIECES_FINE.map(|k| k * model.high),
                    1.,
                    None,
                );
            }
        }
        let mut stand =
            |pack: usize, model: &pack::Model, stand: Stand, fine: [f32; 2], wide: f32| {
                put(pack, model, stand, fine, wide, None)
            };
        // On a bridge the road is higher.
        let over = |at: [f32; 2]| match bridges::lift(&self.bridges, at, 4.) {
            0. => f32::MIN,
            up => land::BANK + up,
        };
        if let Some((pack, loaded)) = models.find(caravans::GATES) {
            for (tile, [x, y], turn) in self.caravans.gates() {
                let Some(city) = self.cities.iter().find(|c| c.tile == tile) else {
                    continue;
                };
                let model = &loaded.pack.models[caravans::gateway(age(city))];
                let mut body = Stand::new(
                    [x, y, land.under(x, y, 2.).max(over([x, y]))],
                    turn,
                    live(tile),
                );
                body.scale = houses(city);
                let fine = PIECES_FINE.map(|k| k * model.high * body.scale);
                stand(pack, model, body, fine, 1.);
            }
        }
        // Without the gateways one would end in a flat cut in the open, so nobody shows before they are here.
        let hidden = models.find(caravans::GATES).is_some();
        if let Some((pack, loaded)) = models.find(caravans::PACK).filter(|_| hidden) {
            let on_view = |tile: u32| {
                let w = land.width();
                let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
                live(tile) && sees([x, y, land.at(x, y)], 36.)
            };
            if self.drawn > 0. && self.caravans.tiles().any(on_view) {
                self.ambient = self.ambient.max(caravans::WAIT);
            }
            // A wide town's own garrison stands well inside its gate, out of everyone's way.
            let gate = |c: &&City| plan::wide(reach(c));
            let towns: Vec<_> = self.cities.iter().filter(gate).collect();
            let inside = |p: &scatter::Stand| {
                towns.iter().any(|c| {
                    let [x, y] =
                        geom::center(c.tile as i32 % land.width(), c.tile as i32 / land.width());
                    (p.at[0] - x).hypot(p.at[1] - y) < 26.
                })
            };
            let on_road: Vec<_> = room.iter().filter(|p| !inside(p)).copied().collect();
            for c in self.caravans.shown(&on_road) {
                let [x, y] = c.at;
                let (col, row) = geom::tile_at(x, y);
                let tile = (row * land.width() + col) as u32;
                if c.share == 0. || !live(tile) {
                    continue;
                }
                let Some(model) = loaded.pack.models.get(c.model) else {
                    continue;
                };
                let size = caravans::size(c.model);
                let (rows, part) = (loaded.clips.get(c.model))
                    .map_or(([0; 2], 0), |clip| clip.at(c.rolled / (clip.stride * size)));
                let [r, g, b, _] = Stand::new([0.; 3], 0., true).owner;
                let body = Stand {
                    rows,
                    scale: size,
                    tip: c.ends.map(|v| (v.clamp(-32., 32.) / 32. * 32767.) as i16),
                    tint: [128, 128, caravans::CUT, models::shows(c.share)],
                    owner: [r, g, b, part],
                    ..Stand::new([x, y, land.under(x, y, 1.5).max(over(c.at))], c.turn, true)
                };
                if stand(pack, model, body, PIECES_FINE.map(|k| k * model.high), 1.)
                    && self.drawn > 0.
                {
                    self.ambient = self.ambient.max(caravans::RATE);
                }
            }
        }
        let whole = |tile| {
            models
                .find(&built_town(tile))?
                .1
                .pack
                .models
                .get(models::TOWN)
        };
        let tall = self.cities.iter().filter_map(|c| {
            let model = whole(c.tile).filter(|m| m.high > windows::TALL)?;
            let [x, y] = geom::center(c.tile as i32 % land.width(), c.tile as i32 / land.width());
            let at = [x, y, land.at(x, y)];
            let middle = [x, y, at[2] + model.high / 2.];
            sees(middle, model.radius.hypot(model.high / 2.)).then_some(windows::Tall {
                tile: c.tile,
                at,
                reach: model.radius,
                high: model.high,
            })
        });
        let tall: Vec<_> = tall.collect();
        if !tall.is_empty() {
            shown.retain(|p| {
                let [x, y, z] = p.at;
                sees([x, y, z + p.high / 2.], p.base.hypot(p.high / 2.))
            });
        }
        self.windows = windows::Windows::find(view.eye_at(), &tall, &shown);
        let mut grows = false;
        for city in &self.cities {
            let [x, y] = geom::center(
                city.tile as i32 % land.width(),
                city.tile as i32 / land.width(),
            );
            let at = [x, y, land.at(x, y)];
            let Some(town) = self.towns.get(&city.tile) else {
                continue;
            };
            let roofs = towns::damaged(&town.roofs, city.burnt);
            let rows = towns::fires(roofs, city.burnt);
            // The city seal takes over below 22 pixels (grid.ts). Remembered towns keep only the soot.
            if !roofs.is_empty()
                && live(city.tile)
                && view.zoom * geom::HEX_SIZE >= 22.
                && sees(at, 60.)
            {
                for &[dx, dy, z] in roofs {
                    self.fires.push(campfire::Fire::roof(
                        [x + dx, y + dy, at[2] + z],
                        city.burnt > 1,
                    ));
                }
                if self.drawn > 0. {
                    self.ambient = self.ambient.max(campfire::RATE);
                }
            }
            let windows = self.windows.of(city.tile).map(|n| n as i16);
            let old = settling.hidden(Kind::Town, city.tile, now);
            let close = close::nearness(
                view.depth() / glam::Vec3::from(view.eye_at()).distance(at.into()),
                near(at),
                view.zoom,
            );
            // While the dust does not hide the change yet, the old town still stands there.
            let close = (self.closeups.get(&city.tile))
                .filter(|own| fine && own.stale == old)
                .zip(close);
            if let Some((own, near)) = close {
                // Its small pieces also make way for a gateway of the caravans.
                let gates = self.caravans.gates().filter(|g| g.0 == city.tile);
                let gates = gates.map(|(_, at, turn)| windows::Piece {
                    at: plan::gateway(at, turn, houses(city)),
                    base: plan::GATEWAY * houses(city),
                    high: 0.,
                });
                let others: Vec<_> = shown.iter().copied().chain(gates).collect();
                let here = close::Here {
                    at,
                    live: live(city.tile),
                    near,
                    roofs,
                    burnt: city.burnt,
                    others: &others,
                };
                own.each(models, &here, |pack, model, body| {
                    stand(pack, model, body, ONE_COPY, 1.);
                });
                // Also while nothing of it is out of the lighter houses yet: the first frame shows none.
                grows |= own.rises() && sees(at, towns::MOST);
            }
            let [whole, rings] = match old {
                true => [old_town(city.tile), old_walls(city.tile)],
                false => [built_town(city.tile), built_walls(city.tile)],
            };
            // The lighter town sinks as the finer one grows, whose Walls are a mesh of their own.
            let sunk = close.map_or(Some(0.), |(own, near)| own.sunk(near));
            let ring = close.map_or(0., |(own, near)| own.ring(near));
            let parts = [
                (whole, 1., sunk),
                (rings, 1., Some(0.)),
                (close::built_ring(city.tile), ring, Some(0.)),
            ];
            for (name, grown, sunk) in parts {
                let Some(sunk) = sunk.filter(|_| grown > 0.) else {
                    continue;
                };
                let Some((pack, own)) = models.find(&name) else {
                    continue;
                };
                if let Some(model) = own.pack.models.get(models::TOWN) {
                    // Low roofs and walls spread wide: they turn finer by how large the map shows, not by their height.
                    let body = Stand {
                        rows,
                        tip: windows,
                        grow: [grown, sunk].map(|v| (v * f32::from(models::GROWN)) as i16),
                        ..Stand::new(at, 0., live(city.tile))
                    };
                    stand(pack, model, body, [1.8 * model.high, 0.], 1.);
                }
            }
            if settling.dust(Kind::Town, city.tile, now).is_some() {
                // Its old houses make room for the new, so the dust is all over it, and over the feet of its pennants.
                let own = models.find(&built_town(city.tile));
                if let Some(whole) = own.and_then(|m| m.1.pack.models.get(models::TOWN)) {
                    let size = [whole.radius, whole.high + 5.];
                    puff(Kind::Town, city.tile, [x, y, at[2]], size);
                }
            }
        }
        if let Some((pack, loaded)) = models.find("wonders") {
            for (tile, wonder) in land.sight.iter().flat_map(|s| land.wonders.all(s)) {
                let road = self.roads[tile as usize] != 0;
                let model = (road.then(|| format!("{wonder:?}-road")).into_iter())
                    .chain([format!("{wonder:?}")])
                    .find_map(|name| loaded.pack.models.get(&name));
                if let Some(model) = model {
                    let [x, y] =
                        geom::center(tile as i32 % land.width(), tile as i32 / land.width());
                    let foot = wonders::foot(wonder);
                    let flows = wonders::flows(wonder);
                    let body = Stand {
                        rows: [if flows { wonders::WATER } else { 0 }, 0],
                        ..Stand::new([x, y, foot], 0., live(tile))
                    };
                    stand(pack, model, body, ONE_COPY, 1.);
                    let (middle, radius) = spray::bound([x, y, foot]);
                    if flows && live(tile) && sees(middle, radius) {
                        let pixels = near([x, y, foot]);
                        self.falls.push((wonder, [x, y, foot], pixels));
                        if self.drawn > 0. && spray::stirs(pixels) {
                            self.ambient = self.ambient.max(8);
                        }
                    }
                }
            }
        }
        for mark in &built {
            let tile = &mark.0;
            let [x, y] = geom::center(*tile as i32 % land.width(), *tile as i32 / land.width());
            // Whatever lies under land the seat has not explored, the plain plot there is always the same.
            let known = land.sight.as_ref().and_then(|s| s.tile(*tile)).is_some();
            let z = if known { land.at(x, y) } else { land::OPEN };
            let new = models.find(&mark.pack());
            if let Some(model) = new.and_then(|m| m.1.pack.models.get(&mark.model(known))) {
                puff(Kind::Wonder, *tile, [x, y, z], [model.radius, model.high]);
            }
            let before = settling.stage(*tile, now);
            if before.is_none() && settling.hidden(Kind::Wonder, *tile, now) {
                continue;
            }
            let mark = before.as_ref().unwrap_or(mark);
            let Some((pack, loaded)) = models.find(&mark.pack()) else {
                continue;
            };
            if let Some(model) = loaded.pack.models.get(&mark.model(known)) {
                let turn = if known && mark.2 == 0 {
                    land.landmark_turn(*tile)
                } else {
                    0.
                };
                let mut here = Stand::new([x, y, z], turn, live(*tile));
                if !known {
                    here.rows[0] = landmarks::PLOT;
                }
                let seen = live(*tile) && landmarks::stirs(near([x, y, z]));
                let stirs = mark.wet() && seen && self.drawn > 0.;
                if known && mark.wet() {
                    let angle_bits =
                        ((turn.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 1024.)
                            .round() as u16)
                            & 1023;
                    here.rows = [landmarks::WATER, u16::from(stirs) | (angle_bits << 1)];
                }
                if let Some(boats) = loaded.pack.round.filter(|_| stirs) {
                    here.blend = works::moved(boats, *tile, self.drawn);
                }
                let visible = stand(pack, model, here, ONE_COPY, 1.);
                if visible && stirs {
                    self.ambient = self.ambient.max(landmarks::RATE);
                }
            }
        }
        if let Some((pack, loaded)) = models.find("bridge") {
            for b in &self.bridges {
                if let Some(model) = loaded.pack.models.get(b.model) {
                    let at = [b.at[0], b.at[1], land::BANK];
                    stand(
                        pack,
                        model,
                        Stand::new(at, b.turn, live(b.tile)),
                        [40., 0.],
                        1.,
                    );
                }
            }
        }
        if let Some(((pack, loaded), feet)) = models.find("works").zip(self.feet.as_ref()) {
            for (&tile, work) in &self.works {
                let Some(model) = loaded.pack.models.get(work.model) else {
                    continue;
                };
                let [x, y] = geom::center(tile as i32 % land.width(), tile as i32 / land.width());
                // Wherever between the sea and the highest top it stands.
                let half = crate::view::HIGHEST / 2.;
                let wide = half - land::SEA + model.radius + model.high;
                if !shows([x, y, half], wide) {
                    continue;
                }
                // Level ground is one height, save where a shore or a river cuts it.
                let z = *self.work_z.entry(tile).or_insert_with(|| {
                    let mut under: Vec<f32> = feet
                        .turned(work.placed())
                        .map(|[a, b]| land.at(x + a, y + b))
                        .collect();
                    under.sort_by(f32::total_cmp);
                    under.get(under.len() / 2).copied().unwrap_or(0.)
                });
                let seen = live(tile);
                let old = self.replaced.get(&tile).copied().flatten();
                let old = old.and_then(|(w, z)| Some((w, loaded.pack.models.get(w.model)?, z)));
                if settling.came(Kind::Work, tile).is_some() {
                    // Many stand to one side of the hex's middle, and what stood there before may have been on the other.
                    let under = || {
                        let old = old.iter().flat_map(|o| feet.turned(o.0.placed()));
                        feet.turned(work.placed()).chain(old)
                    };
                    let side = |k: usize, far: fn(f32, f32) -> f32| {
                        under().map(|p| p[k]).reduce(far).unwrap_or(0.)
                    };
                    let [a, b] = [0, 1].map(|k| [side(k, f32::min), side(k, f32::max)]);
                    let wide = (a[1] - a[0]).max(b[1] - b[0]) / 2. + 2.;
                    let at = [x + (a[0] + a[1]) / 2., y + (b[0] + b[1]) / 2., z];
                    let high = old.map_or(0., |o| o.1.high).max(model.high);
                    puff(Kind::Work, tile, at, [wide, high]);
                }
                let (work, model, z) = match settling.hidden(Kind::Work, tile, now) {
                    true => match old {
                        Some(old) => old,
                        None => continue,
                    },
                    false => (*work, model, z),
                };
                let model = if wide_units.contains(&tile) {
                    loaded
                        .pack
                        .models
                        .get(works::beside_wide_unit(work.model))
                        .unwrap_or(model)
                } else {
                    model
                };
                let [a, b] = works::moved_by(work.placed());
                let [x, y] = [x + a, y + b];
                let fire = (seen && work.model == "camp")
                    .then(|| campfire::Fire::new([x, y, z], work.turn, near([x, y, z]) / density))
                    .flatten();
                let ground = self.hexes.get(tile as usize).map_or(0, |h| h[1] & 255);
                let marks = [works::fires(work.model, work.pillaged, ground), 0];
                // Nobody works in a pillaged one, and nobody knows of one that is only remembered.
                let busy = seen && !work.pillaged && near([x, y, z]) > works::SHOWS;
                let parts = loaded
                    .pack
                    .round
                    .filter(|_| busy && works::busy(work.model));
                let new = Stand::new([x, y, z], work.turn, seen);
                let [r, g, b] = works::stone(work.model, ground);
                let body = Stand {
                    rows: fire.map_or(marks, |f| f.rows()),
                    tint: [r, g, b, new.tint[3]],
                    grow: [
                        models::GROWN,
                        if work.mirrored { -models::GROWN } else { 0 },
                    ],
                    blend: parts.map_or([0; 4], |r| works::moved(r, tile, self.drawn)),
                    ..new
                };
                let visible = stand(pack, model, body, [60., 0.], 1.);
                if visible && body.blend != [0; 4] {
                    self.ambient = self.ambient.max(works::RATE);
                }
                if visible && seen && work.model == "ruin" && self.drawn > 0. {
                    self.ambient = self.ambient.max(8);
                }
                if let Some(fire) = fire.filter(|_| visible) {
                    self.fires.push(fire);
                    if self.drawn > 0. {
                        self.ambient = self.ambient.max(campfire::RATE);
                    }
                }
            }
        }
        self.rising |= grows;
        // What grows on a hex that neither the eye nor the sun sees is left out, and the rest looks only at the pieces near it.
        let mut near_rooms: Vec<scatter::Stand> = Vec::new();
        let mut growth: Vec<(&Growth, std::ops::Range<usize>)> = Vec::new();
        for g in &self.growth {
            if !shows(g.feet.0, g.feet.1 + GROWN) {
                continue;
            }
            let start = near_rooms.len();
            if !room.is_empty() {
                let ([x, y, _], wide) = g.feet;
                let lim = wide + BESIDE + 1.01;
                let reach2 = lim * lim;
                for s in &room {
                    let (dx, dy) = (s.at[0] - x, s.at[1] - y);
                    if dx * dx + dy * dy < reach2 {
                        near_rooms.push(*s);
                    }
                }
            }
            growth.push((g, start..near_rooms.len()));
        }
        if let Some((pack, loaded)) = models.find("works") {
            let loose = growth.iter().flat_map(|(g, range)| {
                let all = g.loose.iter().enumerate();
                all.map(move |(k, l)| (range, k, l))
            });
            for (range, k, (z, tile, (name, [x, y], turn))) in loose {
                // It comes with the rest of its pasture.
                let Some(model) = loaded.pack.models.get(*name) else {
                    continue;
                };
                if settling.hidden(Kind::Work, *tile, now) {
                    continue;
                }
                let at = [*x, *y, *z];
                let seen = live(*tile);
                let pillaged = self.works.get(tile).is_some_and(|w| w.pillaged);
                if pillaged && works::fallen(name, *tile, k) {
                    continue;
                }
                // A chariot's ring is twice as wide as a soldier's. The herd makes way for it.
                let near_room = &near_rooms[range.clone()];
                if name.starts_with("cow-") && covered_by_stand(near_room, [*x, *y], 2.) {
                    continue;
                }
                let busy = seen && !pillaged && near(at) > works::SHOWS && works::busy(name);
                // No two of a herd look up together.
                let round = loaded.pack.round.filter(|_| busy);
                let blend = round.map(|r| works::moved(r, tile * 64 + k as u32, self.drawn));
                let body = Stand {
                    rows: [works::fires(name, pillaged, 0), 0],
                    blend: blend.unwrap_or([0; 4]),
                    ..Stand::new(at, *turn, seen)
                };
                if stand(pack, model, body, [60., 0.], 1.) && body.blend != [0; 4] {
                    self.ambient = self.ambient.max(works::RATE);
                }
            }
        }
        if let Some((pack, loaded)) = models.find(deposits::PACK_NAME) {
            for &(g, ref range) in &growth {
                if g.deposits.is_empty() {
                    continue;
                }
                let near_room = &near_rooms[range.clone()];
                for (z, outcrop) in &g.deposits {
                    let Some(scale) = outcrop.clear_scale(near_room) else {
                        continue;
                    };
                    if let Some(model) = loaded.pack.models.get(outcrop.model()) {
                        let [x, y] = outcrop.at;
                        let body = Stand {
                            scale,
                            rows: [scatter::PROP, 0],
                            ..Stand::new([x, y, *z], outcrop.turn, live(outcrop.tile))
                        };
                        stand(pack, model, body, [0.; 2], 1.);
                    }
                }
            }
        }
        // What grows gives way to the wind where the seat sees it, and near enough to be seen moving.
        let blows = self.drawn > 0.;
        // The gust shows on crops too.
        let across = land.sight.as_ref().map_or(1, |s| s.size[0]);
        let waves = |(i, &field): (usize, &u8)| {
            let [x, y] = geom::center(i as i32 % across, i as i32 / across);
            let at = [x, y, 0.];
            matches!(field, 1 | 2)
                && live(i as u32)
                && !self.burnt.contains(&(i as u32))
                && near(at) > wind::CROPS
                && sees(at, 45.)
        };
        if blows && self.fields.iter().enumerate().any(waves) {
            self.ambient = self.ambient.max(wind::RATE);
        }
        // Pre-resolved bucket slots for non-fading vegetation (trees, bushes, tufts).
        let resolve = |eye: &mut Crowd, sun: &mut Crowd, pack: usize, model: &pack::Model| {
            let last = model.levels.len() - 1;
            let eye_slots = [0, 1, 2].map(|l| eye.slot(false, pack, &model.levels[l.min(last)]));
            let sun_slots =
                [0, 1, 2].map(|l| sun.slot(false, pack, &model.levels[(l + 1).min(last)]));
            (eye_slots, sun_slots)
        };
        let grow_slot = |eye: &mut Crowd,
                         sun: &mut Crowd,
                         ambient: &mut u8,
                         model: &pack::Model,
                         eye_slots: [usize; 3],
                         sun_slots: [usize; 3],
                         mut plant: Stand,
                         fine: [f32; 2],
                         share: f32| {
            if blows && plant.tint[3] > 0 {
                plant.blend = wind::give(share, model.high * plant.scale, near(plant.at));
            }
            let middle = [
                plant.at[0],
                plant.at[1],
                plant.at[2] + model.high * plant.scale / 2.,
            ];
            let radius = (model.radius.hypot(model.high / 2.)) * plant.scale;
            let pixels = near(middle) * model.high * plant.scale;
            let level = copy(pixels, fine);
            let visible = sees(middle, radius);
            if visible {
                eye.push(eye_slots[level], plant);
            }
            if sunlit(middle, radius) {
                sun.push(sun_slots[level], plant);
            }
            if visible && plant.blend[0] > 0 {
                *ambient = (*ambient).max(wind::RATE);
            }
        };
        if let Some((pack, loaded)) = models.find("trees") {
            let tree_models = scatter::MODELS.map(|name| {
                let model = loaded.pack.models.get(name)?;
                let (e, s) = resolve(&mut eye[0], &mut sun[0], pack, model);
                Some((model, e, s))
            });
            for &(g, ref range) in &growth {
                if g.trees.is_empty() {
                    continue;
                }
                let near_room = &near_rooms[range.clone()];
                for (z, tree) in &g.trees {
                    let Some((model, eye_slots, sun_slots)) = tree_models[tree.model as usize]
                    else {
                        continue;
                    };
                    let scale = if near_room.is_empty() {
                        tree.scale
                    } else {
                        tree.scale * tree.room_near(near_room, BESIDE)
                    };
                    if scale > 0. {
                        let [x, y] = tree.at;
                        // A low tree left beside a wide base can still cover the ring with its crown.
                        if !near_room.is_empty()
                            && self
                                .works
                                .get(&tree.tile)
                                .is_some_and(|w| works::workshop(w.model))
                            && tree_over_ring(
                                &self.rings.list,
                                tree.at,
                                view,
                                model.radius * scale,
                                model.high * scale,
                            )
                        {
                            continue;
                        }
                        let [r, gr, b] = tree.tint;
                        let seen = Stand::new([x, y, *z], tree.turn, live(tree.tile));
                        let body = Stand {
                            scale,
                            tint: [r, gr, b, seen.tint[3]],
                            rows: [scatter::TREE, 0],
                            ..seen
                        };
                        grow_slot(
                            &mut eye[0],
                            &mut sun[0],
                            &mut self.ambient,
                            model,
                            eye_slots,
                            sun_slots,
                            body,
                            [20., 0.],
                            wind::tree(tree.model),
                        );
                    }
                }
            }
            // Shrubs, dry grass and stones on open land.
            let wild_models = growth::WILD.map(|name| {
                let model = loaded.pack.models.get(name)?;
                let (e, s) = resolve(&mut eye[0], &mut sun[0], pack, model);
                Some((model, e, s))
            });
            for &(g, ref range) in &growth {
                // From far off a whole hex of them is left out at once.
                let nearest = near(g.feet.0);
                if g.wild.is_empty() || nearest < 0.5 * growth::Kind::Shrub.shows()[0] {
                    continue;
                }
                let near_room = &near_rooms[range.clone()];
                for (z, wild) in &g.wild {
                    let [x, y] = wild.at;
                    let size = growth::grown(wild.kind.shows(), wild.turn, near([x, y, *z]));
                    if size <= 0. || covered_by_stand(near_room, [x, y], 2.) {
                        continue;
                    }
                    let Some((model, eye_slots, sun_slots)) = wild_models[wild.model as usize]
                    else {
                        continue;
                    };
                    let seen = Stand::new([x, y, *z], wild.turn, live(wild.tile));
                    let [r, gr, b] = wild.tint;
                    let (share, own) = match wild.kind {
                        growth::Kind::Shrub => (wind::HEDGE, 0.12),
                        growth::Kind::Straw => (wind::GRASS, 0.3),
                        growth::Kind::Stones => (0., 0.4),
                    };
                    let body = Stand {
                        scale: wild.scale * size,
                        // It comes up in the ground's own colour.
                        owner: [128, 128, 128, (255. * (1. - (1. - own) * size)) as u8],
                        tint: [r, gr, b, seen.tint[3]],
                        rows: [scatter::PROP, 0],
                        ..seen
                    };
                    grow_slot(
                        &mut eye[0],
                        &mut sun[0],
                        &mut self.ambient,
                        model,
                        eye_slots,
                        sun_slots,
                        body,
                        [9., 0.],
                        share,
                    );
                }
            }
            // A bush is the crown of an oak, its trunk under the ground.
            if let Some((model, eye_slots, sun_slots)) = tree_models[0] {
                for &(g, ref range) in &growth {
                    if g.bushes.is_empty() {
                        continue;
                    }
                    let near_room = &near_rooms[range.clone()];
                    for (z, tile, bush) in &g.bushes {
                        let [x, y] = bush.at;
                        if covered_by_stand(near_room, [x, y], 1.) {
                            continue;
                        }
                        // A bush of a few pixels flickers as the map moves, so from far off the bushes close up and take
                        // on half of the ground's look.
                        let far = 1. - relief::smooth(1.5, 5., near([x, y, *z]));
                        let scale = bush.wide * (1. + 0.2 * far) / model.radius;
                        let seen = Stand::new(
                            [x, y, z - 0.38 * model.high * scale],
                            bush.turn,
                            live(*tile),
                        );
                        let shade = (128. * bush.shade) as u8;
                        let body = Stand {
                            scale,
                            owner: [128, 128, 128, (127. * far) as u8],
                            tint: [shade, shade, shade, seen.tint[3]],
                            rows: [scatter::PROP, 0],
                            ..seen
                        };
                        grow_slot(
                            &mut eye[0],
                            &mut sun[0],
                            &mut self.ambient,
                            model,
                            eye_slots,
                            sun_slots,
                            body,
                            [f32::MAX, 0.],
                            wind::HEDGE,
                        );
                    }
                }
            }
        }
        let Some((pack, loaded)) = models.find("tufts") else {
            return;
        };
        let eye_pos = glam::Vec3::from(view.camera());
        let depth = view.depth() * density;
        let mut tuft_cache: Vec<(&'static str, &pack::Model, [usize; 3], [usize; 3])> = Vec::new();
        for &(g, ref range) in &growth {
            if g.tufts.is_empty() {
                continue;
            }
            // Skip the entire hex's tufts when even the closest point on its bounding sphere stays below the fade-in threshold.
            let min_d = eye_pos.distance(g.feet.0.into()) - g.feet.1;
            if min_d > 0. && depth <= min_d * 0.99 * growth::TUFTS_SHOW[0] {
                continue;
            }
            let near_room = &near_rooms[range.clone()];
            for (z, tuft) in &g.tufts {
                let [x, y] = tuft.at;
                // They sink into the grass before they are only a few pixels high.
                let size = growth::grown(growth::TUFTS_SHOW, tuft.turn, near([x, y, *z]));
                if size <= 0. || covered_by_stand(near_room, [x, y], 1.5) {
                    continue;
                }
                let entry = if let Some(&found) = tuft_cache.iter().find(|e| e.0 == tuft.model) {
                    Some((found.1, found.2, found.3))
                } else if let Some(model) = loaded.pack.models.get(tuft.model) {
                    let (e, s) = resolve(&mut eye[0], &mut sun[0], pack, model);
                    tuft_cache.push((tuft.model, model, e, s));
                    Some((model, e, s))
                } else {
                    None
                };
                if let Some((model, eye_slots, sun_slots)) = entry {
                    let seen = Stand::new([x, y, *z], tuft.turn, live(tuft.tile));
                    let (own, [r, gr, b]) = match tuft.reed {
                        true => (0.8, [150, 185, 105]),
                        false => (0.45, [180; 3]),
                    };
                    let ground = (255. * (1. - own * size)) as u8;
                    let body = Stand {
                        scale: tuft.scale * size,
                        owner: [128, 128, 128, ground],
                        tint: [r, gr, b, seen.tint[3]],
                        rows: [scatter::PROP, 0],
                        ..seen
                    };
                    grow_slot(
                        &mut eye[0],
                        &mut sun[0],
                        &mut self.ambient,
                        model,
                        eye_slots,
                        sun_slots,
                        body,
                        [0.; 2],
                        wind::GRASS,
                    );
                }
            }
        }
    }
}

/// All the ground whose paint may change when the land in this part rises or sinks: paint looks this far round itself, from
/// as far as a stroke strays (`raised` in ground.wgsl).
fn seen_from([x0, y0, x1, y1]: land::Rect) -> land::Rect {
    [x0 - 24., y0 - 24., x1 + 24., y1 + 24.]
}

/// The ground to paint again because hills or mountains on it were made anew, whether one was found or lost, or a natural wonder
/// took its place. A mountain that stands alone no more, or does so now, changes on every hex it reaches, up to two from there.
fn reshaped(land: &mut land::Land) -> Vec<land::Rect> {
    let wide = land.width();
    let hex = |tile| seen_from(land::around(tile, wide, geom::HEX_SIZE));
    std::mem::take(&mut land.reshaped)
        .into_iter()
        .map(hex)
        .collect()
}

/// Project along the centre line of the view, independent of where the player pans.
fn tree_over_ring(
    rings: &[rings::Ring],
    [x, y]: [f32; 2],
    view: &View,
    radius: f32,
    high: f32,
) -> bool {
    let (east, north) = view.turn.to_radians().sin_cos();
    let reach = high * view.rise / view.lean.to_radians().tan();
    let (x, y) = (x + east * reach, y - north * reach);
    rings.iter().any(|ring| {
        // Per-soldier contact AO discs are encoded <= -AO_OFFSET and don't expand ring clearing.
        if ring.radius <= -rings::AO_OFFSET {
            return false;
        }
        // Subtle squad rings negate their radius; REACH in rings.wgsl includes the stroke and the light outside it.
        let limit = ring.radius.abs() * 1.22 + radius;
        let dx = x - ring.at[0];
        dx.abs() < limit && dx.hypot(y - ring.at[1]) < limit
    })
}

/// Whether a unit stand covers `[x, y]` within `s.base + pad`, using an exact bounding-box reject before `hypot`.
fn covered_by_stand(near_room: &[scatter::Stand], [x, y]: [f32; 2], pad: f32) -> bool {
    !near_room.is_empty()
        && near_room.iter().any(|s| {
            let (dx, dy) = (s.at[0] - x, s.at[1] - y);
            let lim = s.base + pad;
            dx.abs() < lim && dy.abs() < lim && dx.hypot(dy) < lim
        })
}

/// The hexes whose row is not the same in both lists. Each list is in order of its hexes.
fn changed<T: PartialEq>(before: &[T], after: &[T], tile: impl Fn(&T) -> u32) -> Vec<u32> {
    let rows = |list: &[T], other: &[T]| {
        let same = |row: &T| {
            let at = other.binary_search_by_key(&tile(row), &tile);
            at.is_ok_and(|k| other[k] == *row)
        };
        list.iter()
            .filter(|row| !same(row))
            .map(&tile)
            .collect::<Vec<_>>()
    };
    [rows(before, after), rows(after, before)].concat()
}

/// How far from its middle a town of any size changes the ground.
const TOWN: f32 = works::TOWN / 2.;
/// How far from its middle a hex that goes in or out of sight changes the paint round it: `in_sight` in ground.wgsl.
const SIGHT_REACH: f32 = 62.;
/// How far a tomb's court reaches from the middle, or a ruin's, or a natural wonder.
const COURT: f32 = 26.;
/// The same for a wonder an empire built.
const LANDMARK: f32 = 30.;

/// What one hex grows (and any visible mineral outcrops on it), each with the height of its foot.
#[derive(Clone, Default, Debug, PartialEq)]
struct Growth {
    trees: Vec<(f32, Tree)>,
    bushes: Vec<(f32, u32, growth::Bush)>,
    tufts: Vec<(f32, growth::Tuft)>,
    wild: Vec<(f32, growth::Wild)>,
    deposits: Vec<(f32, deposits::Outcrop)>,
    /// The fence and the herd of a pasture: how high each piece stands, its tile, and what it is and where.
    loose: Vec<(f32, u32, works::Loose)>,
    /// A ball round the feet of all of it: its middle, and how far off the farthest stands.
    feet: ([f32; 3], f32),
}

impl Growth {
    fn enclose(&mut self) {
        let trees = self.trees.iter().map(|(z, t)| (t.at, *z));
        let bushes = self.bushes.iter().map(|(z, _, b)| (b.at, *z));
        let tufts = self.tufts.iter().map(|(z, t)| (t.at, *z));
        let wild = self.wild.iter().map(|(z, t)| (t.at, *z));
        let deposits = self.deposits.iter().map(|(z, o)| (o.at, *z));
        let loose = self.loose.iter().map(|(z, _, l)| (l.1, *z));
        let plants = trees.chain(bushes).chain(tufts).chain(wild);
        let feet: Vec<_> = (plants.chain(deposits).chain(loose))
            .map(|([x, y], z)| glam::Vec3::new(x, y, z))
            .collect();
        if let Some(low) = feet.iter().copied().reduce(glam::Vec3::min) {
            let high = feet.iter().copied().fold(low, glam::Vec3::max);
            let middle = (low + high) / 2.;
            let far = feet.iter().map(|f| f.distance(middle));
            self.feet = (middle.into(), far.fold(0., f32::max));
        }
    }
}

/// More than anything that grows reaches from its foot.
const GROWN: f32 = 40.;
/// More than the reach of any piece that a tree or a bush makes room for.
const BESIDE: f32 = 110.;

/// Device pixels to a map unit at a place on the board.
fn scale(view: &View, density: f32) -> impl Fn([f32; 3]) -> f32 + use<> {
    let (eye, depth) = (glam::Vec3::from(view.camera()), view.depth() * density);
    move |at| depth / eye.distance(at.into())
}

/// How many device pixels a map unit has to show for a piece's middle and near copy. It goes by how large the map shows, so
/// that a tall piece and a short one turn finer together: on a sharp screen at 0.8x and 1.7x. The page stops at 2.4x.
const PIECES_FINE: [f32; 2] = [3.4, 1.6];

/// For what there are only a handful of on a map, as wonders: the near copy at every zoom, so that nothing on it changes as the
/// view comes nearer.
const ONE_COPY: [f32; 2] = [0.; 2];

/// Which copy of a model to draw, 0 the finest, for a thing `pixels` high.
fn copy(pixels: f32, fine: [f32; 2]) -> usize {
    fine.iter().position(|&f| pixels > f).unwrap_or(2)
}

/// The most towns whose ground is worn: ground.wgsl has a byte to name one, and a graphics device 256 layers.
const MOST_YARDS: usize = 256 - works::YARDS - 1;

/// Minimum view zoom at which visible squads on High quality raise idle cadence to 20 Hz.
const SQUAD_IDLE_ZOOM: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SquadFormation {
    /// Local `(right, forward)` offsets in map units, ordered by survival priority as HP drops.
    slots: &'static [[f32; 2]],
    pub(super) figure_scale: f32,
    pos_jitter: f32,
    ring_scale: f32,
    ao_radius: f32,
}

impl SquadFormation {
    const SINGLE: Self = Self {
        slots: &[[0., 0.]],
        figure_scale: 1.,
        pos_jitter: 0.,
        ring_scale: 1.,
        ao_radius: 5.5,
    };
}

/// Foot combat staggered shield-wall / diamond (4 figures) — balanced for 4, 3, 2, or 1 survivors.
const FOOT_QUAD: SquadFormation = SquadFormation {
    slots: &[[-3.4, 5.4], [4.2, -5.4], [-6.1, -4.4], [6.2, 3.6]],
    figure_scale: 0.65,
    pos_jitter: 0.85,
    ring_scale: 1.18,
    ao_radius: 4.4,
};

/// Wide-cape Scout trio (3 figures) with wider spacing so cloaks never overlap at close zoom.
const SCOUT_TRIO: SquadFormation = SquadFormation {
    slots: &[[0.0, 6.8], [-7.2, -4.6], [7.2, -4.6]],
    figure_scale: 0.67,
    pos_jitter: 0.65,
    ring_scale: 1.18,
    ao_radius: 4.2,
};

/// Cavalry wedge (3 riders).
const CAVALRY_TRIO: SquadFormation = SquadFormation {
    slots: &[[0.0, 7.6], [-7.6, -4.8], [7.6, -4.8]],
    figure_scale: 0.65,
    pos_jitter: 0.85,
    ring_scale: 1.08,
    ao_radius: 6.4,
};

pub(super) fn squad_formation(piece: &str, kind: UnitKind, enabled: bool) -> SquadFormation {
    if !enabled || kind == UnitKind::HeirToTheThrone {
        return SquadFormation::SINGLE;
    }
    match piece {
        "foot" | "barbarian-spearman" | "spartan-hoplite" | "eagle-warrior" | "phalangite"
        | "legionary" | "gaesatae" | "pikeman" | "reislaufer" | "tagmatic-soldier" | "archer"
        | "barbarian-archer" | "composite-archer" | "peltast" | "warakaq" | "crossbowman"
        | "arquebusier" | "musketman" | "rifleman" | "trench-infantry" | "infantry" => FOOT_QUAD,
        "scout" => SCOUT_TRIO,
        "horseman" | "cataphract" | "rider" | "cuirassier" | "cavalry" | "keshig" => CAVALRY_TRIO,
        _ => SquadFormation::SINGLE,
    }
}

/// Diegetic HP-linked squad attrition: drop figures cleanly as unit HP falls.
fn squad_alive(max_figures: usize, hp_pct: u8) -> usize {
    match max_figures {
        0 | 1 => 1,
        3 => {
            if hp_pct < 34 {
                1
            } else if hp_pct < 67 {
                2
            } else {
                3
            }
        }
        _ => {
            if hp_pct < 25 {
                1
            } else if hp_pct < 50 {
                2
            } else if hp_pct < 75 {
                3
            } else {
                max_figures
            }
        }
    }
}

/// Deterministic per-soldier timing stagger for strike, hit, and fall clips so squad members never
/// act in robotic lockstep while still starting and ending cleanly.
fn stagger_share(clip: &str, share: f32, unit_id: u32, slot: usize) -> f32 {
    if slot == 0 {
        return share;
    }
    let r = noise::hash3(unit_id as i32, slot as i32, 131) as f32;
    match clip {
        "strike" => {
            let off = (r - 0.35) * 0.14;
            let env = (share * 6.).min(1.) * ((1. - share) * 6.).min(1.);
            (share + off * env).clamp(0., 1.)
        }
        "hit" => {
            let off = (r - 0.5) * 0.14;
            let env = (share * 5.).min(1.) * ((1. - share) * 5.).min(1.);
            (share + off * env).clamp(0., 1.)
        }
        "fall" => {
            let delay = 0.04 + r * 0.14;
            ((share - delay) / (1. - delay)).clamp(0., 1.)
        }
        _ => share,
    }
}

/// The pack of the siege gear.
const GEAR: &str = "siege-gear";

/// The fall a rider shows, by which way he faces on the screen: 1 to the left, 2 to the left and up, 3 to the right and up, 0 the
/// rest. The page says which. A pack without a fall of its own for that way plays the next one here that it has.
fn fell(clips: &BTreeMap<String, models::Clip>, way: f32) -> Option<&models::Clip> {
    let falls: &[&str] = match way.clamp(0., 3.) as u8 {
        0 => &["fall"],
        1 => &["fall-left", "fall"],
        2 => &["fall-up", "fall-up-left", "fall-left", "fall"],
        _ => &["fall-up", "fall"],
    };
    falls.iter().find_map(|&name| clips.get(name))
}

fn piece(unit: &Unit, afloat: bool) -> (String, &'static str) {
    let name = cast::piece(unit.kind, unit.faction, unit.raider, afloat);
    (format!("unit-{name}"), name)
}

fn burnt(improvements: &[Improvement]) -> BTreeSet<u32> {
    let pillaged = improvements.iter().filter(|i| i.pillaged);
    pillaged.map(|i| i.tile).collect()
}

fn town(city: &City) -> String {
    towns::pack(towns::look(age(city), population(city)))
}

/// The first population of a city's size: one of the 2D map's four.
fn population(city: &City) -> u32 {
    towns::SIZES[usize::from(city.tier).min(3)]
}

fn classical_city(city: &City) -> bool {
    age(city) == 1 && city.tier >= 2
}

/// Only the Classical size above the last tier needs its exact population.
fn growth_stage(city: &City) -> Option<u8> {
    if classical_city(city) {
        return Some(if city.tier >= 3 && city.people >= 20 {
            20
        } else {
            population(city) as u8
        });
    }
    village(city)
}

/// The people of a city that shows as a village. A page that does not say has the middle of its size.
fn village(city: &City) -> Option<u8> {
    // Its size is what the rest of the board goes by.
    let k = usize::from(city.tier).min(3);
    let from = towns::SIZES[k];
    let last = towns::SIZES.get(k + 1).map_or(20, |next| next - 1);
    let people = match u32::from(city.people) {
        0 => (from + 2).min(last),
        people => people.clamp(from, last),
    };
    plan::village::people(age(city), people)
}

/// How large its houses stand, and all that keeps their scale.
fn houses(city: &City) -> f32 {
    towns::houses(towns::look(age(city), population(city)))
}

fn reach(city: &City) -> f32 {
    towns::reach(age(city), population(city), city.walls > 0)
}

fn age(city: &City) -> usize {
    usize::from(city.era).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page builds the heaviest pipelines before the board asks for them. With another size the browser refuses them all, and
    /// nobody sees more than a slower start.
    #[test]
    fn the_page_knows_the_size_of_what_every_shader_reads() {
        let page = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../app/src/map/mapSurface.ts"
        );
        let size = format!("minBindingSize: {} ", size_of::<Uniform>());
        assert!(
            std::fs::read_to_string(page).unwrap().contains(&size),
            "{size}"
        );
    }

    /// Every mark that stands in the place of a town's fires tells the shader one thing only.
    #[test]
    fn no_two_marks_share_a_number() {
        let shader = include_str!("board/models.wgsl");
        let marks = [
            ("BASIN", landmarks::WATER),
            ("CAMP", campfire::CAMP),
            ("GIFTS", works::fires("ruin", false, 0)),
            ("SNOWY", works::fires("mine", false, 3)),
            ("TREE", scatter::TREE),
            ("PILLAGED", works::PILLAGED),
            ("PLOT", landmarks::PLOT),
            ("PROP", scatter::PROP),
            ("WATER", wonders::WATER),
        ];
        let numbers: std::collections::BTreeSet<_> = marks.iter().map(|m| m.1).collect();
        assert_eq!(numbers.len(), marks.len());
        for (name, number) in marks {
            assert!(
                shader.contains(&format!("const {name} = {number}u;")),
                "{name}"
            );
            // A town that burns has 1 to 4 here.
            assert!(!(1..=4).contains(&(number & 7)), "{name}");
        }
    }

    #[test]
    fn a_lost_boat_lies_a_moment_and_then_goes_under() {
        let pose = |clip, fade| {
            let row = [
                1., 0., 0., 0., 0., 0., clip, 1., 1., 0., fade, 0., 0., 0., 0., 0., 0.,
            ];
            Pose::read(&row).unwrap()
        };
        let down = |fade| pose(4., fade).sunk(38., 14.);
        assert_eq!(down(0.), 0.);
        // A man's body reaches the ground at two fifths of the fade, and is a good 10 high there.
        assert!(down(0.4) < 8.);
        assert!(down(1.) > 38.);
        assert_eq!(pose(4., 0.5).shows(true), 255);
        // One at rest, or just struck, that goes out of sight is not lost: it stays afloat and fades.
        for clip in [0., 2., 3.] {
            let leaves = pose(clip, 0.5);
            assert_eq!(leaves.sunk(38., 14.), 0.);
            assert_eq!(leaves.shows(true), models::shows(0.5));
        }
    }

    #[test]
    fn a_piece_shows_the_copy_its_zoom_asks_for() {
        for (name, high) in [("foot soldier", 38.), ("horseman", 48.6), ("tank", 23.6)] {
            // Zoom, pixels to a point on the screen, the copy: a sharp screen, then a plain one.
            for (zoom, density, want) in [
                (0.62, 2., 2),
                (1.25, 2., 1),
                (2.4, 2., 0),
                (1.25, 1., 2),
                (2.4, 1., 1),
            ] {
                for lean in [20., 50., 90.] {
                    let view = View::new([700., 700.], zoom, lean, 0., [1440., 900.]).unwrap();
                    let pixels = scale(&view, density)([700., 700., high / 2.]) * high;
                    let got = copy(pixels, PIECES_FINE.map(|k| k * high));
                    assert_eq!(
                        got, want,
                        "{name} at {zoom}x, leaning {lean}, density {density}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_wonder_keeps_its_near_copy_from_as_far_off_as_the_page_goes() {
        assert!((1..100).all(|pixels| copy(pixels as f32 / 10., ONE_COPY) == 0));
    }

    /// A river may wander as near as this to a hex's middle. A tank that rests there stands on the ground and rises as it
    /// sets off, while one in a fight on the bridge itself keeps its lift.
    #[test]
    fn a_unit_at_rest_near_a_bridge_is_not_lifted() {
        let [x, y] = geom::center(2, 4);
        let bridge = bridges::Bridge {
            tile: 34,
            at: [x + 24., y],
            turn: 0.,
            model: "bridge2",
        };
        let goes = |clip: f32, done: f32, ahead: f32, along: f32| {
            let row = [
                0.,
                34.,
                x + along,
                y,
                0.,
                0.,
                clip,
                done,
                1.,
                0.,
                ahead,
                x,
                y,
                x,
                y,
                0.,
                0.,
            ];
            let pose = Pose::read(&row).unwrap();
            pose.lifted(8) * bridges::lift(std::slice::from_ref(&bridge), pose.at, 20.)
        };
        let up = |clip: f32, done: f32, along: f32| goes(clip, done, 0., along);
        assert!(bridges::lift(std::slice::from_ref(&bridge), [x, y], 20.) > 1.);
        for (clip, done) in [
            (0., 0.),
            (2., 0.5),
            (3., 0.5),
            (4., 0.5),
            (1., 0.),
            (1., 1.),
        ] {
            assert_eq!(up(clip, done, 0.), 0., "clip {clip}");
        }
        // In a place of its own in a shared hex too.
        assert_eq!(up(0., 0., 18.4), 0.);
        assert!(up(1., 0.4, 24.) > 2.8 && up(2., 0.5, 28.) > 2.8);
        // No jump on the way over. The walk is eased as the page eases it.
        let walk = |n: i32| {
            let k = n as f32 / 200.;
            let share = if k < 0.5 {
                2. * k * k
            } else {
                1. - 2. * (1. - k) * (1. - k)
            };
            up(1., k, share * geom::HEX_W)
        };
        assert!((0..200).all(|n| (walk(n + 1) - walk(n)).abs() < 0.8));
        // It stands on the ground while its rack comes up.
        for n in 0..=20 {
            let left = 0.125 * n as f32 / 20.;
            assert_eq!(goes(1., 1. - left, left, 0.), 0., "{left}");
        }
        // Cut off on the bridge, it keeps its lift until it has slid off.
        assert_eq!(goes(1., 0.875, 0.125, 28.), up(0., 0., 28.));
        assert!(up(0., 0., 28.) > 2.8);
        // A gun that folds for the road has its steps in another time (`FOLDS` in `unitPoses.ts`), and is lifted as any other.
        for n in 1..200 {
            let k = n as f32 / 200.;
            let done = if k < 0.3 {
                k / 2.4
            } else {
                0.125 + (k - 0.3) / 0.7 * 0.75
            };
            let gun = goes(1., done, k - done, 24.);
            assert!((gun - up(1., k, 24.)).abs() < 1e-3, "{k}");
        }
    }

    #[test]
    fn a_rider_shows_the_fall_his_pack_has_for_the_way_he_faced() {
        for (piece, falls) in [
            ("horseman", ["fall", "fall-left", "fall-up-left", "fall"]),
            ("cavalry", ["fall", "fall-left", "fall-up", "fall-up"]),
            ("cuirassier", ["fall", "fall-left", "fall-left", "fall"]),
            ("keshig", ["fall", "fall-left", "fall-left", "fall"]),
            ("cataphract", ["fall"; 4]),
            ("foot", ["fall"; 4]),
        ] {
            let pack = pack::Pack::read(&pack::files(&format!("unit-{piece}"))).unwrap();
            let clips: BTreeMap<String, models::Clip> =
                serde_json::from_value(pack.manifest["clips"].clone()).unwrap();
            let shown = [0., 1., 2., 3.].map(|way| fell(&clips, way).unwrap().first);
            assert_eq!(shown, falls.map(|name| clips[name].first), "{piece}");
            // A pose may send any number.
            let far = [-f32::MAX, f32::MAX].map(|way| fell(&clips, way).unwrap().first);
            assert_eq!(far, [shown[0], shown[3]], "{piece}");
        }
    }

    #[test]
    fn a_pose_reads_whole_or_not_at_all() {
        let walk = [
            3., 7., 40., 50., 1., 0.5, 1., 12., 60., 99., 0., 60., 55., 38., 50., 0.1, 0.,
        ];
        let p = Pose::read(&walk).unwrap();
        assert_eq!((p.unit, p.home, p.at), (3, 7, [40., 50.]));
        assert_eq!((p.gear, p.rest), ([60., 55.], [38., 50.]));
        assert!((p.turn(0.) - 0.5).abs() < 1e-3);
        // Half way from facing south-east to facing just past north goes by the east.
        let half = Pose { heading: 3.1, ..p };
        assert!((half.turn(-1.) + 2.0916).abs() < 1e-3);
        assert_eq!((p.clip, p.share, p.rolled), (Some("march"), 0.2, 99.));
        assert_eq!(p.steps, 60.);
        assert!(!p.advancing);
        let mut advance = walk;
        advance[6] = 6.;
        let winner = Pose::read(&advance).unwrap();
        assert_eq!((winner.fade, winner.ahead), (0., 0.));
        assert_eq!(
            winner,
            Pose {
                advancing: true,
                ..p
            }
        );
        for piece in [
            "foot",
            "musketman",
            "scout",
            "settler",
            "rider",
            "walker",
            "gun",
            "tank",
        ] {
            let pack = pack::Pack::read(&pack::files(&format!("unit-{piece}"))).unwrap();
            let gait = pack
                .manifest
                .get("gait")
                .map(|g| serde_json::from_value(g.clone()).unwrap());
            assert_eq!(p.for_gait(gait.as_ref()), p);
            let steps = if matches!(piece, "foot" | "musketman" | "scout") {
                30.
            } else {
                60.
            };
            assert_eq!(
                winner.for_gait(gait.as_ref()),
                Pose { steps, ..winner },
                "{piece}"
            );
            if steps == 30. {
                // Check the ramp before the lift reaches full height. Only the step clock changes.
                let mut near = advance;
                near[7] = 0.1;
                near[8] = 3.;
                let planned = Pose::read(&near).unwrap().for_gait(gait.as_ref());
                near[6] = 1.;
                near[7] *= 0.5;
                near[8] *= 0.5;
                let road = Pose::read(&near).unwrap();
                assert!(road.lifted(8) > 0. && road.lifted(8) < 1.);
                assert_eq!(planned.lifted(8), road.lifted(8));
            }
        }
        let mut close = walk;
        close[6] = 7.;
        let ending = Pose::read(&close).unwrap();
        assert_eq!(
            (ending.clip, ending.closing, ending.rolled),
            (Some("march"), Some(99.), 0.)
        );
        assert_eq!(ending.for_gait(None).closing, None);
        advance[6] += ALOFT;
        assert!(Pose::read(&advance).is_none());
        for (i, bad) in [
            (0, 0.5),
            (0, -1.),
            (1, 0.5),
            (2, f32::NAN),
            (6, 7.5),
            (8, 0.),
        ] {
            let mut row = walk;
            row[i] = bad;
            assert!(Pose::read(&row).is_none(), "column {i} took {bad}");
        }
    }

    /// Needs no graphics, so a damaged pack fails here on any machine.
    #[test]
    fn every_pack_can_be_read_and_the_siege_gear_is_whole() {
        let packs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
        let packs = std::fs::read_dir(packs).unwrap().map(|p| p.unwrap());
        for pack in packs.filter(|p| p.path().is_dir()) {
            let name = pack.file_name().into_string().unwrap();
            if name == cliff::PACK {
                // A picture alone, with no model.
                let paint = image::open(pack.path().join("paint.webp")).unwrap();
                assert_eq!([paint.width(), paint.height()], [cliff::PAINT; 2]);
                continue;
            }
            pack::Pack::read(&pack::files(&name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        use packets::Gear as G;
        let gear = pack::Pack::read(&pack::files(GEAR)).unwrap();
        for g in [
            G::Ladders,
            G::SiegeTower,
            G::Catapult,
            G::Trebuchet,
            G::Bombard,
        ] {
            assert!(gear.models.contains_key(g.model()), "{}", g.model());
        }
    }

    #[test]
    fn only_a_ruin_or_camp_in_sight_and_on_camera_requests_eight_frames_per_second() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        board
            .install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))
            .unwrap();
        let view = View::new(geom::center(2, 4), 1., 90., 0., [128., 128.]).unwrap();
        let mut rate = |kind: &str, live: bool, eye: bool, shadow: bool, seconds| {
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [8, 8],
                "tiles": vec![("Plains",live,0);64], "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let sites = serde_json::json!([0, [{"tile": 34, "kind":kind}]]);
            board.update_sites(&sites.to_string()).unwrap();
            board.settle(usize::MAX);
            board.drawn = seconds;
            board.crowd(&view, 1., &|_, _| eye, &|_, _| shadow);
            board.ambient()
        };
        assert_eq!(rate("Ruin", true, true, false, 1.), 8);
        assert_eq!(rate("Ruin", true, false, true, 1.), 0);
        assert_eq!(rate("Ruin", true, false, false, 1.), 0);
        assert_eq!(rate("Ruin", true, true, true, 1.), 8);
        assert_eq!(rate("Ruin", false, true, true, 1.), 0);
        assert_eq!(rate("Ruin", true, true, true, 0.), 0);
        assert_eq!(rate("Camp", true, true, false, 1.), 8);
        assert_eq!(rate("Camp", true, false, true, 1.), 0);
        assert_eq!(rate("Camp", false, true, true, 1.), 0);
        assert_eq!(rate("Camp", true, true, true, 0.), 0);
        assert_eq!(rate("Tomb", true, true, true, 1.), 0);
    }

    #[test]
    fn only_a_visible_breathing_figure_asks_for_another_frame() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let mut board = Board::new(d, format);
        let screen = gpu::Picture {
            label: "standing figure",
            size: [128, 128, 1],
            mips: 1,
            samples: 1,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT,
        }
        .make(d)
        .create_view(&Default::default());
        for name in [
            "unit-foot",
            "unit-howitzer",
            "unit-drones",
            "unit-jet-bomber",
            "unit-stealth-bomber",
        ] {
            board
                .install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))
                .unwrap();
        }
        let [x, y] = geom::center(2, 4);
        let mut draw = |kind: &str, visible: bool, aim, seconds| {
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [8, 8],
                "tiles": vec![("Plains",visible,0);64], "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let units = serde_json::json!([0, [{"id": 1, "kind":kind, "color":[20,80,100,255]}]]);
            board.update_units(&units.to_string()).unwrap();
            board.pose_units(&[
                0., 34., x, y, 0., 0., 0., 0., 0., 0., 0., x, y, x, y, 0., 0.,
            ]);
            board.set_view(aim, 1., 90., 0., [128., 128.]).unwrap();
            board.draw(d, q, &screen, [128, 128], seconds);
            (
                board.ambient(),
                !board.crowds[0].is_empty(),
                !board.crowds[1].is_empty(),
            )
        };
        // Request, eye pass, shadow pass. Pan east so only the sun sees the figure.
        assert_eq!(draw("Spearman", true, [x, y], 1.), (4, true, true));
        assert_eq!(
            draw("Spearman", true, [x + 122., y - 45.], 2.),
            (0, false, true)
        );
        assert_eq!(draw("Spearman", true, [x, y], 0.), (0, true, true));
        assert_eq!(draw("Howitzer", true, [x, y], 3.), (0, true, true));
        assert_eq!(draw("Spearman", false, [x, y], 4.), (0, false, false));
        // A drone leans, and stands still on a stopped clock, in the shadow pass alone and out of sight.
        assert_eq!(draw("CombatDrone", true, [x, y], 5.), (4, true, true));
        assert_eq!(draw("CombatDrone", true, [x, y], 0.), (0, true, true));
        assert_eq!(draw("CombatDrone", false, [x, y], 6.), (0, false, false));
        assert_eq!(
            draw("CombatDrone", true, [x + 122., y - 45.], 7.),
            (0, false, true)
        );
        assert!(board.discs.list.is_empty());
        // From far off nobody could see an aircraft lean, whether its clip is made here or comes with its pack.
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [8, 8],
            "tiles": vec![("Plains",true,0);64], "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        for kind in ["CombatDrone", "JetBomber", "StealthBomber"] {
            let units = serde_json::json!([0, [{"id": 1, "kind":kind, "color":[20,80,100,255]}]]);
            board.update_units(&units.to_string()).unwrap();
            for (zoom, asked) in [(0.5, 0), (1., 4)] {
                board.pose_units(&[
                    0., 34., x, y, 0., 0., 0., 0., 0., 0., 0., x, y, x, y, 0., 0.,
                ]);
                board.set_view([x, y], zoom, 90., 0., [128., 128.]).unwrap();
                board.draw(d, q, &screen, [128, 128], 8.);
                assert!(!board.crowds[0].is_empty(), "{kind} at {zoom}");
                assert_eq!(board.ambient(), asked, "{kind} at {zoom}");
            }
        }
    }

    /// One stroke for what flies, in the picture and in the sun's, and none for its stand. A piece that never flies is refused.
    #[test]
    fn an_aircraft_in_the_air_is_drawn_once_and_without_its_stand() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        for name in ["unit-foot", "unit-jet-bomber"] {
            board
                .install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))
                .unwrap();
        }
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [8, 8],
            "tiles": vec![("Plains",true,0);64], "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let units = serde_json::json!([0, [{"id": 7, "kind":"JetBomber", "color":[20,80,100,255]},
            {"id": 8, "kind":"Spearman", "color":[20,80,100,255]}]]);
        board.update_units(&units.to_string()).unwrap();
        let [x, y] = geom::center(2, 4);
        let view = View::new([x, y], 1., 90., 0., [128., 128.]).unwrap();
        // Who, clip, how far through, how high, how far it banks, how much of it is gone.
        let mut draws = |unit: f32, clip: f32, height: f32, gone: f32| {
            let row = [
                unit, 34., x, y, 1., 1., clip, 0.35, height, 0.4, gone, x, y, x, y, 0., 0.,
            ];
            let had = board.pose_units(&row);
            board.crowd(&view, 1., &|_, _| true, &|_, _| true);
            board.crowds.iter_mut().for_each(|c| c.send(d, q));
            let [eye, sun] = &board.crowds;
            (had, [eye.strokes(), sun.strokes()])
        };
        let (had, [stands, _]) = draws(0., 0., 0., 0.);
        assert_eq!((had, stands.len()), (vec![7], 1));
        for clip in [8., 10., 12.] {
            let (had, [eye, sun]) = draws(0., clip, 62., 0.);
            assert_eq!((had, eye.len(), sun.len()), (vec![7], 1, 1), "{clip}");
            assert!(!eye[0].0 && eye[0].1.start > stands[0].1.start, "{clip}");
            assert_eq!(eye[0].1.end, stands[0].1.end, "{clip}");
        }
        // Coming and going it is drawn over the rest, and its shadow pales as it does.
        for gone in [0.3, 0.7] {
            let (_, [eye, sun]) = draws(0., 8., 62., gone);
            assert_eq!((eye.len(), sun.len()), (1, 1), "{gone}");
            assert!(eye[0].0 && sun[0].0, "{gone}");
        }
        let (had, [eye, sun]) = draws(0., 8., 62., 1.);
        assert_eq!((had, eye.len(), sun.len()), (vec![7], 0, 0));
        // It walks nowhere, and a soldier never flies.
        assert!(draws(0., 9., 62., 0.).0.is_empty());
        let (had, [eye, _]) = draws(1., 8., 62., 0.);
        assert!(had.is_empty() && eye.is_empty());
        // Over the middle of a walled town it keeps its line, where a garrison steps aside.
        let town = serde_json::json!([0, [[34, 170, 1, 1, "Sparta", 1, 0]]]);
        board.update_cities(&town.to_string()).unwrap();
        board.set_view([x, y], 1., 90., 0., [128., 128.]).unwrap();
        let mut stands = |clip: f32| {
            board.pose_units(&[
                0., 34., x, y, 1., 1., clip, 0.35, 62., 0.4, 0., x, y, x, y, 0., 0.,
            ]);
            board.feet(&board.poses[0])
        };
        assert_ne!(stands(0.), [x, y]);
        assert_eq!(stands(8.), [x, y]);
    }

    #[test]
    fn another_seat_that_knows_no_land_gets_no_bridge_or_paint_of_the_last() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let land = |seat: u32, tile: Option<(&str, bool, u8)>| {
            serde_json::json!({"format": packets::FORMAT, "seat": seat, "size": [4, 4], "tiles": vec![tile; 16], "wonders": []})
                .to_string()
        };
        board
            .update(d, &land(0, Some(("Plains", true, 0))))
            .unwrap();
        board.prepare(d, q);
        board.bridges.push(bridges::Bridge {
            tile: 5,
            at: [90., 54.],
            turn: 0.,
            model: "bridge0",
        });
        let painted = board.ground.store.clone();
        board.update(d, &land(1, None)).unwrap();
        board.prepare(d, q);
        assert!(board.bridges.is_empty());
        assert_ne!(board.ground.store, painted, "the last seat's paint is kept");
    }

    #[test]
    fn only_a_change_of_its_own_hex_looks_for_a_schools_water_again() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [u32; 2] = [16, 12];
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        board
            .install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))
            .unwrap();
        let mut tiles = vec![Some(("Coast", true, 0)); (SIZE[0] * SIZE[1]) as usize];
        let see = |board: &mut Board, tiles: &[Option<(&str, bool, u8)>]| {
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            board.update(d, &land.to_string()).unwrap();
        };
        let build = |board: &mut Board, works: &[(u32, bool)]| {
            let row = |&(tile, upgraded): &(u32, bool)| serde_json::json!({"tile": tile, "kind": "FishingBoats", "upgraded": upgraded, "pillaged": false});
            let rows: Vec<_> = works.iter().map(row).collect();
            board
                .update_improvements(&serde_json::json!([0, rows]).to_string())
                .unwrap();
        };
        let shore = [515, 340];
        let water = |board: &mut Board, [x, y, w, h]: [u32; 4], inland: u8| {
            let texels = [inland, 0, 0, 0].repeat((w * h) as usize);
            board
                .update_shores(d, q, shore, [x, y, w, h], &texels)
                .unwrap();
        };
        const FISH: u32 = 4 * 16 + 4;
        const FAR: u32 = 10 * 16 + 13;
        tiles[FAR as usize + 1] = None;
        see(&mut board, &tiles);
        water(&mut board, [0, 0, shore[0], shore[1]], 0);
        build(&mut board, &[(FISH, false)]);
        board.update_fish(&format!("[0,[{FISH}]]")).unwrap();
        // Forget the school, and see whether the board looks for it again.
        let looks = |board: &mut Board| {
            board.prepare(d, q);
            let home = board.fish.homes.get_mut(&FISH);
            home.is_some_and(|home| home.1.take().is_some())
        };
        assert!(looks(&mut board));
        assert!(!looks(&mut board), "nothing changed");
        build(&mut board, &[(FISH, false), (FAR, false)]);
        assert!(!looks(&mut board), "a work far off");
        board
            .update_cities("[0,[[1,170,1,1,\"Sparta\",0,0]]]")
            .unwrap();
        assert!(!looks(&mut board), "a town far off");
        let mut roads = vec![0; tiles.len()];
        roads[FAR as usize] = 1;
        board.update_roads(&roads).unwrap();
        assert!(!looks(&mut board), "a road far off");
        tiles[FAR as usize + 1] = Some(("Coast", true, 0));
        see(&mut board, &tiles);
        assert!(!looks(&mut board), "new land far off");
        water(&mut board, [450, 280, 20, 20], 200);
        assert!(!looks(&mut board), "a shore far off");
        build(&mut board, &[(FISH, true), (FAR, false)]);
        assert!(looks(&mut board), "its own work");
        let [x, y] = geom::center(4, 4).map(|v| (v / 2.) as u32);
        water(&mut board, [x, y, 14, 20], 200);
        assert!(looks(&mut board), "its own shore");
        tiles[FISH as usize] = Some(("Coast", false, 0));
        see(&mut board, &tiles);
        assert!(
            !looks(&mut board) && board.fish.homes.is_empty(),
            "out of sight"
        );
        tiles[FISH as usize] = Some(("Coast", true, 0));
        see(&mut board, &tiles);
        assert!(looks(&mut board), "in sight again");
    }

    /// Planning every town of a late game in one step held the page up for a second.
    #[test]
    fn a_new_map_plans_one_town_a_step() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9],
            "tiles": vec![("Grassland", true, 0); 81], "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let name = "town-world-war";
        (board.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
        // The pack of the second one is still to come, and nothing waits for it.
        let cities = r#"[0,[[20,1,2,7,"Rome",1,0],[24,1,3,9,"Rome",2,0],[40,1,2,7,"Rome",1,0],[60,1,2,7,"Rome",1,0]]]"#;
        board.update_cities(cities).unwrap();
        for planned in 1..=3 {
            assert!(board.towns.len() < planned);
            board.get_ready(d, q);
            assert_eq!(board.towns.len(), planned);
        }
        let steps = (0..100).position(|_| board.get_ready(d, q));
        assert!(steps.is_some(), "never ready");
        for tile in [20, 40, 60] {
            assert!(board.models.find(&built_town(tile)).is_some());
        }
    }

    /// An early town keeps its places, and was taken for planned when the next age asks for another kind of plan.
    #[test]
    fn towns_that_leave_the_ancient_age_together_are_planned_one_a_step() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9],
            "tiles": vec![("Grassland", true, 0); 81], "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        for age in [0, 1] {
            let name = towns::pack(towns::look(age, towns::SIZES[1]));
            let files = pack::files(&name);
            (board.install_pack(d, q, &name, &files, &|_, _, _| Ok(()))).unwrap();
        }
        let cities = |era: u8| {
            let rows = [20, 40, 60].map(|t| (t, 1, 1, era, "Rome", 0, 0));
            serde_json::json!([0, rows]).to_string()
        };
        board.update_cities(&cities(1)).unwrap();
        board.prepare(d, q);
        assert_eq!(board.layouts.len(), 3);
        board.update_cities(&cities(2)).unwrap();
        for planned in 1..=3 {
            board.get_ready(d, q);
            let new = board.towns.values().filter(|t| t.of.1 == 1).count();
            assert_eq!(new, planned);
        }
        assert!(board.layouts.is_empty());
    }

    #[test]
    fn a_town_waits_for_its_new_pack_then_changes_under_dust() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let mut board = Board::new(d, format);
        let screen = gpu::Picture {
            label: "changing town",
            size: [128, 128, 1],
            mips: 1,
            samples: 1,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT,
        }
        .make(d)
        .create_view(&Default::default());
        let land = |seat| {
            serde_json::json!({"format": packets::FORMAT, "seat": seat, "size": [9, 9],
            "tiles": vec![("Grassland",true,0);81], "wonders": []})
            .to_string()
        };
        board.update(d, &land(0)).unwrap();
        let [x, y] = geom::center(4, 4);
        board.set_view([x, y], 1.25, 46., 0., [128., 128.]).unwrap();
        let install = |b: &mut Board, name| {
            b.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))
                .unwrap();
        };
        let draw = |b: &mut Board, now| b.draw(d, q, &screen, [128, 128], now);
        let old = r#"[0,[[40,1,2,7,"Rome",1,0]]]"#;
        let new = r#"[0,[[40,1,3,9,"Rome",2,0]]]"#;
        let bytes = |b: &Board, name: String| b.models.here(&name).map_or(0, |(_, m)| m.bytes());
        board.update_cities(old).unwrap();
        install(&mut board, "town-world-war");
        draw(&mut board, 1.);
        let original = bytes(&board, built_town(40));
        eprintln!(
            "standing town: {original} mesh bytes, {} bytes per waiting city",
            size_of::<WaitingTown>()
        );
        assert!(original > 0);
        board.update_cities(new).unwrap();
        for now in [2., 90.] {
            draw(&mut board, now);
            assert_eq!(board.towns(), [40]);
            assert_eq!(bytes(&board, built_town(40)), original);
            assert_eq!(bytes(&board, old_town(40)), 0);
            assert!(board.packs_wanted().iter().any(|n| n == "town-future"));
            assert!(board.settling.town(40).is_none());
        }
        // A city remembered in the fog keeps its buildings when a neighbour burns and when
        // that neighbour's pack arrives. Neither event brings the first city's pack.
        board
            .update_cities(r#"[0,[[40,1,3,9,"Rome",2,0],[60,2,2,7,"Rome",0,0]]]"#)
            .unwrap();
        draw(&mut board, 90.1);
        let pair = |burnt| format!(r#"[0,[[40,1,3,9,"Rome",2,0],[60,2,2,8,"Rome",0,0,{burnt}]]]"#);
        board.update_cities(&pair(0)).unwrap();
        let mut fog: serde_json::Value = serde_json::from_str(&land(0)).unwrap();
        fog["tiles"][40][1] = false.into();
        board.update(d, &fog.to_string()).unwrap();
        draw(&mut board, 90.2);
        assert_eq!(board.waiting_towns.len(), 2);
        board.update_cities(&pair(1)).unwrap();
        draw(&mut board, 90.3);
        assert_eq!(board.towns(), [40, 60]);
        install(&mut board, "town-modern");
        draw(&mut board, 90.4);
        assert_eq!(board.towns(), [40, 60]);
        assert_eq!(board.waiting_towns.len(), 1);
        assert_eq!(board.waiting_towns[0].city.tile, 40);
        board.update(d, &land(0)).unwrap();
        draw(&mut board, 90.8);
        // A different owner or removal must cancel the pending change.
        board
            .update_cities(r#"[0,[[40,1,2,7,"Sparta",0,0]]]"#)
            .unwrap();
        assert!(board.waiting_towns.is_empty());
        assert_eq!(board.cities[0].walls, 0);
        board.update_cities(old).unwrap();
        board.update_cities(new).unwrap();
        board.update_cities("[0,[]]").unwrap();
        draw(&mut board, 91.);
        assert!(board.waiting_towns.is_empty());
        assert_eq!(bytes(&board, built_town(40)), 0);
        board.look_away();
        board.update_cities(old).unwrap();
        draw(&mut board, 92.);
        board.update_cities(new).unwrap();
        assert_eq!(board.waiting_towns.len(), 1);
        board.look_away();
        assert_eq!(board.waiting_towns.len(), 1);
        assert_eq!(board.cities[0].era, 7);
        assert_eq!(board.waiting_towns[0].city.era, 9);
        draw(&mut board, 92.5);
        assert_eq!(board.towns(), [40]);
        board.update_cities(old).unwrap();
        draw(&mut board, 93.);
        board.update_cities(new).unwrap();
        draw(&mut board, 100.);
        install(&mut board, "town-future");
        draw(&mut board, 101.);
        assert!(board.waiting_towns.is_empty());
        assert!(board.settling.hidden(Kind::Town, 40, 101.));
        assert_eq!(bytes(&board, old_town(40)), original);
        assert!(bytes(&board, built_town(40)) > 0);
        draw(&mut board, 101.2);
        assert!(!board.settling.hidden(Kind::Town, 40, 101.2));
        assert_eq!(bytes(&board, old_town(40)), 0);
        let city = &board.cities[0];
        assert_eq!((city.era, city.tier, city.walls), (9, 3, 2));
        board
            .update_cities(r#"[0,[[40,1,3,6,"Rome",2,0]]]"#)
            .unwrap();
        assert_eq!(board.waiting_towns.len(), 1);
        board.update(d, &land(1)).unwrap();
        assert!(board.waiting_towns.is_empty());
        assert!(board.towns().is_empty());
        // The Medieval town uses one pack throughout. The old street map
        // must change on exactly the frame that releases its old houses.
        board.update(d, &land(0)).unwrap();
        install(&mut board, "town-medieval-metropolis");
        let medieval = |b: &mut Board, tier: u8, walls: u8| {
            let cities = serde_json::json!([0, [[40, 1, tier, 3, "Rome", walls, 0]]]);
            b.update_cities(&cities.to_string()).unwrap();
        };
        let together = |b: &Board, old: bool| {
            assert_eq!(b.old_yards.contains_key(&40), old);
            assert_eq!(bytes(b, old_town(40)) > 0, old);
        };
        medieval(&mut board, 1, 0);
        draw(&mut board, 102.);
        together(&board, false);
        let first = board.towns[&40].yard.clone();
        medieval(&mut board, 2, 0);
        draw(&mut board, 103.);
        together(&board, true);
        assert!(board.old_yards[&40].1 == first);
        let middle = board.towns[&40].yard.clone();
        assert!(first != middle);
        medieval(&mut board, 3, 2);
        draw(&mut board, 103.05);
        together(&board, true);
        assert!(board.old_yards[&40].1 == first);
        let newest = board.towns[&40].yard.clone();
        assert!(newest != middle);
        draw(&mut board, 103.3);
        together(&board, false);
        assert!(board.towns[&40].yard == newest);
        board.look_away();
        medieval(&mut board, 1, 0);
        draw(&mut board, 105.);
        together(&board, false);
        assert!(board.towns[&40].yard == first);
        medieval(&mut board, 3, 2);
        draw(&mut board, 0.);
        together(&board, false);
        assert!(board.towns[&40].yard == newest);
    }

    /// A wonder keeps its hex to itself, whether its pack or the town's comes first. A garrison stands on its own hex from
    /// every side, also before its town's pack is here.
    #[test]
    fn a_town_keeps_off_a_wonder_and_its_garrison_on_its_hex() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let tiles = vec![("Grassland", true, 0); 81];
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": [[41, "Uluru"]]});
        let [x, y] = geom::center(4, 4);
        let open = |packs: &[&str], tier: u8, walls: u8| {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            board.update(d, &land.to_string()).unwrap();
            let size = [293u32, 252];
            let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
            (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
            let cities = serde_json::json!([0, [[40, 1, tier, 2, "Sparta", walls, 0, 0]]]);
            board.update_cities(&cities.to_string()).unwrap();
            board.set_view([x, y], 1.25, 50., 0., [1440., 900.]);
            board.prepare(d, q);
            for name in packs {
                (board.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
                board.prepare(d, q);
            }
            board
        };
        let pack = towns::pack(towns::look(1, 13));
        let orders: [&[&str]; 3] = [&["wonders", &pack], &[&pack, "wonders"], &[&pack]];
        let [late, early, alone] = orders.map(|p| open(p, 3, 1));
        let [late, early, alone] = [&late, &early, &alone].map(|b| &b.towns[&40]);
        assert_eq!((&late.of, &late.plan), (&early.of, &early.plan));
        assert_eq!(
            (late.of.5, alone.of.5),
            (1, 1),
            "also before the wonder is here"
        );
        for (tier, walls) in (0..4).flat_map(|t| [(t, 0), (t, 1)]) {
            let own = towns::pack(towns::look(1, [1, 4, 8, 13][usize::from(tier)]));
            for packs in [&[][..], &[&own[..]]] {
                let mut board = open(packs, tier, walls);
                for turn in 0..24 {
                    board.set_view([x, y], 1.25, 50., 15. * turn as f32, [1440., 900.]);
                    let [a, b] = board.stand([x, y]);
                    let away = (0..6).map(|e| (e as f32 * FRAC_PI_3).sin_cos());
                    let away = away.map(|(sin, cos)| (a - x) * cos + (b - y) * sin);
                    let away = away.fold(0., f32::max);
                    assert!(
                        away < geom::HEX_W / 2.,
                        "{tier} {walls} {packs:?} {turn}: {away}"
                    );
                }
            }
        }
    }

    /// Before a frame is drawn the page asks for small steps. Each gives one early town its places at most, and they end.
    #[test]
    fn early_towns_are_laid_out_one_a_step() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": vec![("Grassland", true, 0); 81], "wonders": []});
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        board.update(d, &land.to_string()).unwrap();
        let size = [293u32, 252];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
        let name = towns::pack(towns::look(0, 1));
        (board.install_pack(d, q, &name, &pack::files(&name), &|_, _, _| Ok(()))).unwrap();
        let [x, y] = geom::center(4, 4);
        board.set_view([x, y], 1.25, 50., 0., [1440., 900.]);
        for walls in [0, 1] {
            let city = |tile: u32| serde_json::json!([tile, tile, 0, 1, "Sparta", walls, 0, 0]);
            let cities = serde_json::json!([0, [city(20), city(24), city(56)]]);
            board.update_cities(&cities.to_string()).unwrap();
            let mut stood = 0;
            for step in 0.. {
                assert!(step < 400, "it never ends");
                let ready = board.get_ready(d, q);
                let done = |t: &&Town| t.of.3 == walls;
                let now = board.towns.values().filter(done).count();
                assert!(now <= stood + 1, "{} towns in one step", now - stood);
                stood = now;
                if ready {
                    break;
                }
            }
            assert_eq!(stood, 3, "walls {walls}");
        }
    }

    /// A town that waits for its step still has the places of its old pack, and the land under it may change meanwhile. Nothing may
    /// build those from the new pack, which has fewer models.
    #[test]
    fn an_early_town_that_waits_for_its_step_is_not_built_from_the_wrong_pack() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let land = |hill: bool| {
            let mut tiles = vec![("Grassland", true, 0); 81];
            if hill {
                (tiles[23].0, tiles[57].0) = ("Hills", "Hills");
            }
            serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []}).to_string()
        };
        let format = TextureFormat::Rgba8Unorm;
        let screen = gpu::Picture {
            label: "waiting towns",
            size: [128, 128, 1],
            mips: 1,
            samples: 1,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT,
        }
        .make(d)
        .create_view(&Default::default());
        let install = |b: &mut Board, name: &str| {
            (b.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
        };
        let size = [293u32, 252];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        let (old, new) = (
            towns::pack(towns::look(3, 13)),
            towns::pack(towns::look(0, 13)),
        );
        let [x, y] = geom::center(4, 4);
        let cities = |era: u8| {
            let city = |tile: u32| serde_json::json!([tile, tile, 3, era, "Rome", 1, 0, 0]);
            serde_json::json!([0, [city(20), city(24), city(56)]]).to_string()
        };
        // The player goes back to a turn in the first age, or sees three such towns change, and their pack is here or still to come.
        for (back, late) in [(true, false), (true, true), (false, false), (false, true)] {
            let mut board = Board::new(d, format);
            board.update(d, &land(false)).unwrap();
            (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
            board.set_view([x, y], 1.25, 50., 0., [128., 128.]);
            install(&mut board, &old);
            if !late {
                install(&mut board, &new);
            }
            board.update_cities(&cities(4)).unwrap();
            board.draw(d, q, &screen, [128, 128], 1.);
            assert!(board.towns.values().all(|t| t.of.0 == old));
            if back {
                board.look_away();
            }
            board.update_cities(&cities(1)).unwrap();
            board.update(d, &land(true)).unwrap();
            if late {
                board.draw(d, q, &screen, [128, 128], 2.);
                board.update(d, &land(false)).unwrap();
                install(&mut board, &new);
            }
            assert!(board.lots[&old].len() > board.lots[&new].len());
            // A rewind without the new pack clears the old towns. Otherwise
            // force a rebuild before the old places catch up with the new era.
            if !(back && late) {
                let places = &board.towns[&24].plan.places;
                assert!(places.iter().any(|p| p.lot >= board.lots[&new].len()));
                board.put_together(d, 24);
            }
            let steps = (1..400).find(|_| board.get_ready(d, q));
            let named = format!("{back} {late} {steps:?}");
            assert!(steps.is_some_and(|n| n >= 3), "{named}");
            let done = |t: &Town| t.of.0 == new && !t.stale;
            assert!(
                board.towns.len() == 3 && board.towns.values().all(done),
                "{named}"
            );
            assert!(board.unbuilt.is_empty(), "{named}");
            board.draw(d, q, &screen, [128, 128], 3.);
        }
    }

    /// The houses under a base too wide for a city's square make way while it stands there, and come back.
    #[test]
    fn a_wide_garrison_stands_clear_of_the_houses() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let tiles = vec![("Grassland", true, 0); 81];
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let size = [293u32, 252];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
        let cities = serde_json::json!([0, [[40, 1, 3, 2, "Sparta", 1, 0, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
        let color = [20, 80, 100, 255];
        let units = serde_json::json!([0, [{"id": 1, "kind": "Spearman", "color": color}, {"id": 2, "kind": "Tank", "color": color},
            {"id": 3, "kind": "Spearman", "color": color, "gear": "ladders"}]]);
        board.update_units(&units.to_string()).unwrap();
        for name in [
            towns::pack(towns::look(1, 13)),
            "unit-foot".into(),
            "unit-tank".into(),
        ] {
            (board.install_pack(d, q, &name, &pack::files(&name), &|_, _, _| Ok(()))).unwrap();
        }
        let [x, y] = geom::center(4, 4);
        board.set_view([x, y], 1.25, 50., 0., [1440., 900.]);
        let mut with = |unit: f32, away: f32| {
            // Its gear follows it in.
            let gear = [x + 20. + away, y + 12.];
            board.pose_units(&[
                unit,
                40.,
                x + away,
                y,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                gear[0],
                gear[1],
                x + away,
                y,
                0.,
                0.,
            ]);
            board.prepare(d, q);
            let town = &board.models.find(&built_town(40)).unwrap().1.pack.models["town"];
            (town.levels[0].indices.len(), board.stand([x, y]))
        };
        let (all, foot) = with(0., 0.);
        assert_eq!(foot, [x, y]);
        let (fewer, tank) = with(1., 0.);
        assert!(fewer < all, "{fewer} {all}");
        assert_eq!(tank, [x, y]);
        assert_eq!(with(1., 10.).0, fewer, "built again while it moves");
        assert_eq!(with(0., 0.).0, all, "the tank has left");
        let (beside, own) = with(2., 0.);
        assert!(beside < all, "the houses make way for siege gear");
        assert_eq!(own, [x, y]);
        for away in [40., 10., 1.] {
            assert_eq!(with(2., away).0, beside, "built again while it moves");
        }
        assert_eq!(with(0., 0.).0, all, "the gear has left");
    }

    /// The buildings of a large town that reach under whoever stands on the next hex make way, on the hex he belongs to and not on
    /// his way there, and come back. A town of which no building changes is not put together again.
    #[test]
    fn a_unit_beside_a_large_town_stands_clear_of_its_houses() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let tiles = vec![("Grassland", true, 0); 81];
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let size = [293u32, 252];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
        let cities = serde_json::json!([0, [[40, 1, 3, 9, "Sparta", 0, 0, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
        let color = [20, 80, 100, 255];
        let units = serde_json::json!([0, [{"id": 1, "kind": "Tank", "color": color}, {"id": 2, "kind": "Spearman", "color": color},
            {"id": 3, "kind": "Spearman", "color": color, "gear": "ladders"}]]);
        board.update_units(&units.to_string()).unwrap();
        let pack = towns::pack(towns::look(8, 13));
        for name in [&pack[..], "unit-foot", "unit-tank"] {
            (board.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
        }
        let [x, y] = geom::center(4, 4);
        board.set_view([x, y], 1.25, 50., 0., [1440., 900.]);
        board.prepare(d, q);
        // The skylines to come go further out than the towns of today: these houses stand at their very edge, one toward each
        // neighbour, and one in the middle.
        let house = board.towns[&40].plan.places[0];
        let places = (0..7).map(|e| {
            let far = if e < 6 { 57. } else { 14. };
            let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
            let mut own = house;
            own.at = [far * cos, far * sin];
            own
        });
        board.towns.get_mut(&40).unwrap().plan.places = places.collect();
        board.unbuilt.insert(40);
        let row = |unit: f32, home: u32, [a, b]: [f32; 2]| {
            let mut row = [0.; POSE];
            (row[0], row[1], row[2], row[3]) = (unit, home as f32, a, b);
            (row[11], row[12], row[13], row[14]) = (a + 20., b + 5., a, b);
            row
        };
        // How many of the seven still stand, and whether the town was put together again.
        let mut stand = |rows: &[[f32; POSE]]| {
            board.pose_units(rows.as_flattened());
            board.make_way();
            let anew = board.unbuilt.contains(&40);
            board.prepare(d, q);
            let town = &board.models.find(&built_town(40)).unwrap().1.pack.models["town"];
            (town.levels[0].indices.len(), anew)
        };
        let all = stand(&[]).0;
        let one = all / 7;
        for side in 0..6 {
            let next = noise::neighbor_index(40, side, 9, 9).unwrap() as u32;
            let at = geom::center(next as i32 % 9, next as i32 / 9);
            let away = [0, 1].map(|k| at[k] + 0.4 * ([x, y][k] - at[k]));
            for unit in [0., 1.] {
                assert_eq!(stand(&[row(unit, next, at)]), (all - one, true), "{side}");
                assert_eq!(
                    stand(&[row(unit, next, away)]),
                    (all - one, false),
                    "it moves"
                );
                assert_eq!(stand(&[]), (all, true), "it has left");
            }
            // Houses fill the middle of the town, and make way for one who stands there.
            assert_eq!(stand(&[row(1., 40, [x, y])]), (all - one, true));
        }
        assert_eq!(stand(&[]), (all, true), "it has left the middle");
        // On a hex further off nobody takes any of it, nor does a body that is gone.
        assert_eq!(stand(&[row(0., 42, geom::center(6, 4))]), (all, false));
        let mut gone = row(0., 41, geom::center(5, 4));
        gone[10] = 1.;
        assert_eq!(stand(&[gone]), (all, false));
        // Two who share the next hex, and siege gear.
        let next = geom::center(3, 4);
        let two = [row(0., 39, next), row(1., 39, next)];
        assert_eq!(stand(&two), (all - one, true));
        assert_eq!(
            stand(&[row(2., 39, next)]),
            (all - one, false),
            "the same house"
        );
    }

    /// The first of two before a small town lunges to each side, on foot and mounted: it gains ground in a straight line, and the
    /// other keeps clear of it without a jump.
    fn lunges(board: &mut Board, [x, y]: [f32; 2], named: &str) {
        let far = |[a, b]: [f32; 2], [c, e]: [f32; 2]| (a - c).hypot(b - e);
        let row = |unit: f32, [a, b]: [f32; 2], out: [f32; 2]| {
            let (a, b) = (x + a, y + b);
            let mut row = [0.; POSE];
            (row[0], row[1], row[2], row[3]) = (unit, 40., a + out[0], b + out[1]);
            (row[13], row[14]) = (a, b);
            row
        };
        let kinds = [(0.4, 0.), (0.5, 0.), (0.4, 2.), (0.5, 2.)];
        for (side, (most, hit)) in (0..6).flat_map(|e| kinds.map(|k| (e, k))) {
            let (sin, cos) = (side as f32 * FRAC_PI_3).sin_cos();
            let mut last: Option<[[f32; 2]; 2]> = None;
            let mut first = [0.; 2];
            for k in 0..=100 {
                let long = most * geom::HEX_W * k as f32 / 100.;
                let out = [cos * long, sin * long];
                // A blow both may take on the way, the first across its line.
                let blow = hit * (k as f32 / 100. * std::f32::consts::PI).sin();
                let struck = [out[0] - sin * blow, out[1] + cos * blow];
                let rows = [
                    row(0., PAIR, struck),
                    row(1., PAIR.map(|v| -v), [blow, blow]),
                ];
                board.poses = rows.iter().map(|r| Pose::read(r).unwrap()).collect();
                let now = [0, 1].map(|i| board.feet(&board.poses[i]));
                // The page hangs their badges by where it posed them.
                assert_eq!(now, [0, 1].map(|i| board.stand(board.poses[i].at)));
                let named = format!("{named} lunge {side} {most} {hit} {k}: {now:?}");
                assert!(far(now[0], now[1]) > 15., "{named}");
                match last {
                    Some(last) => {
                        assert!(
                            far(now[0], last[0]).max(far(now[1], last[1])) < 1.7,
                            "{named}"
                        );
                        let on = |[a, b]: [f32; 2]| a * cos + b * sin;
                        assert!(hit > 0. || on(now[0]) > on(last[0]), "{named}");
                    }
                    None => first = now[0],
                }
                last = Some(now);
            }
            let [a, b] = last.unwrap()[0];
            let [e, s] = [a - first[0], b - first[1]];
            assert!(
                (e * sin - s * cos).abs() < 0.01 && e.hypot(s) > 7.,
                "{named} {side}: {e} {s}"
            );
        }
        // A light blow to either, from any side, moves neither far.
        for (struck, turn) in (0..2).flat_map(|i| (0..24).map(move |t| (i, t))) {
            let (sin, cos) = (turn as f32 * std::f32::consts::PI / 12.).sin_cos();
            let [still, hit] = [0., 0.01].map(|by| {
                let rows = [0, 1].map(|i| {
                    let out = if i == struck { by } else { 0. };
                    let rest = PAIR.map(|v| if i == 0 { v } else { -v });
                    row(i as f32, rest, [cos * out, sin * out])
                });
                board.poses = rows.iter().map(|r| Pose::read(r).unwrap()).collect();
                [0, 1].map(|i| board.feet(&board.poses[i]))
            });
            let moved = far(still[0], hit[0]).max(far(still[1], hit[1]));
            assert!(moved < 0.1, "{named} blow {struck} {turn}: {moved}");
        }
        board.poses.clear();
    }

    /// Two in a town, and their siege gear, stand clear of each other and of its houses from every side. Whoever walks in or out
    /// never jumps, and is soon past another in his way: as the view turns, the place before a small town crosses every road in.
    #[test]
    fn two_in_a_town_stand_beside_each_other_clear_of_its_houses() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let [x, y] = geom::center(4, 4);
        let far = |[a, b]: [f32; 2], [c, e]: [f32; 2]| (a - c).hypot(b - e);
        let own = geom::HEX_W / 2.;
        let side = |at: [f32; 2]| {
            (0..6)
                .map(|e| (e as f32 * FRAC_PI_3).sin_cos())
                .map(|(sin, cos)| at[0] * cos + at[1] * sin)
                .fold(0., f32::max)
        };
        for (tier, walls) in (0..4u8).flat_map(|t| [(t, 0u8), (t, 1)]) {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            let tiles = vec![("Grassland", true, 0); 81];
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let size = [293u32, 252];
            let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
            (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
            let cities = serde_json::json!([0, [[40, 1, tier, 2, "Sparta", walls, 0, 0]]]);
            board.update_cities(&cities.to_string()).unwrap();
            let kinds = ["Spearman", "Settler", "Fighter"];
            let units = kinds.iter().enumerate().map(|(id, kind)| {
                serde_json::json!({"id": id, "kind": kind, "color": [20, 80, 100, 255]})
            });
            let units = serde_json::json!([0, units.collect::<Vec<_>>()]);
            board.update_units(&units.to_string()).unwrap();
            let own_pack = towns::pack(towns::look(1, towns::SIZES[usize::from(tier)]));
            (board.install_pack(d, q, &own_pack, &pack::files(&own_pack), &|_, _, _| Ok(())))
                .unwrap();
            (board.install_pack(
                d,
                q,
                "unit-fighter",
                &pack::files("unit-fighter"),
                &|_, _, _| Ok(()),
            ))
            .unwrap();
            let wide = tier > 1;
            for turn in 0..24 {
                board.set_view([x, y], 1.25, 50., 15. * turn as f32, [1440., 900.]);
                board.prepare(d, q);
                let from = |[a, b]: [f32; 2]| [a - x, b - y];
                let stand = |[a, b]: [f32; 2]| from(board.stand([x + a, y + b]));
                let gear = |[a, b]: [f32; 2]| from(board.gear([x + a, y + b]));
                let [one, two] = [PAIR, PAIR.map(|v| -v)].map(stand);
                let named = format!("{tier} {walls} {turn}: {one:?} {two:?}");
                // A tank beside a walker.
                assert!(far(one, two) > 30.8, "{named}");
                let ring = board.towns[&40].plan.walls.as_ref();
                for at in [one, two, stand([0.; 2])] {
                    assert!(side(at) < own, "{named}");
                    if wide {
                        assert!(ring.is_none_or(|w| w.outside(at) < -5.), "{named}");
                    } else {
                        let kept = ring.is_none_or(|w| w.outside(at) > 0.);
                        assert!(kept || side(at) > own - 1.1, "{named}");
                    }
                }
                // A rider's gear is clear of him alone, and of both of two.
                let [alone, paired] = [gear(GEAR_ALONE), gear(GEAR_PAIRED)];
                assert!(side(alone).max(side(paired)) < own, "{named}");
                let clear = [
                    far(alone, stand([0.; 2])) - 15.6,
                    far(paired, one) - 15.6,
                    far(paired, two) - ON_FOOT,
                ];
                let least = clear.into_iter().fold(f32::MAX, f32::min);
                assert!(least > 9.07, "{named} {clear:?} {alone:?} {paired:?}");
                // In from each side to the middle and on to his place, past the other, who is in his.
                for (e, mine) in (0..6).flat_map(|e| [(e, 1.), (e, -1.)]) {
                    let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                    let path = (0..=320).map(|k| match k {
                        0..=248 => [cos, sin].map(|v| v * (62. - k as f32 / 4.)),
                        _ => PAIR.map(|v| v * mine * (k - 248) as f32 / 72.),
                    });
                    let other = if mine > 0. { two } else { one };
                    let path: Vec<_> = path.map(|p| (stand(p), gear(p))).collect();
                    for pair in path.windows(2) {
                        let steps = [far(pair[0].0, pair[1].0), far(pair[0].1, pair[1].1)];
                        assert!(steps[0].max(steps[1]) < 2., "{named} {e} {mine} {steps:?}");
                    }
                    let met = path.iter().filter(|p| far(p.0, other) < 5.).count() as f32 / 4.;
                    let most = if wide { 0. } else { 12. };
                    assert!(met <= most, "{named} {e} {mine}: {met} units through him");
                }
                // The aircraft shown over the town, and whoever is there: clear of each other, and of the houses where it stands
                // among them.
                let row = |unit: f32, [a, b]: [f32; 2]| {
                    let mut row = [0.; POSE];
                    (row[0], row[1], row[2], row[3]) = (unit, 40., x + a, y + b);
                    (row[13], row[14]) = (x + a, y + b);
                    row
                };
                let [first, second] = [PAIR, PAIR.map(|v| -v)];
                for (over, there) in [(AIR_BESIDE, &[second][..]), (AIR_BEHIND, &[second, first])] {
                    let mut rows = vec![row(2., over)];
                    rows.extend((0..).zip(there).map(|(k, at)| row(k as f32, *at)));
                    board.pose_units(rows.as_flattened());
                    let plane = from(board.feet(&board.poses[0]));
                    for k in 1..rows.len() {
                        let apart = far(plane, from(board.feet(&board.poses[k])));
                        assert!(apart > 30.9, "{named} {over:?}: {apart}");
                    }
                    if wide {
                        assert!(far(plane, over) < 0.01, "{named}: {plane:?}");
                        let taken = &board.takes()[&40];
                        assert!(taken.iter().any(|t| t.at == over), "{named}: {taken:?}");
                    } else {
                        // The houses under its stone have made way.
                        board.make_way();
                        let stone = plan::Taken::ground(plane, AIR_WIDE);
                        let places = board.towns[&40].plan.places.iter().enumerate();
                        let mut under = places.filter(|(_, p)| p.under(&stone));
                        assert!(
                            under.all(|(k, _)| board.cleared[&40].contains(&k)),
                            "{named}"
                        );
                    }
                    board.pose_units(&[]);
                    board.make_way();
                    assert!(board.cleared.get(&40).is_none_or(Vec::is_empty), "{named}");
                }
                if !wide {
                    lunges(&mut board, [x, y], &named);
                }
            }
        }
    }

    /// The page's net hit displacement for a foot unit sharing a town (unitPoses.ts, shoved).
    fn town_shove(dt: f32, strength: f32) -> f32 {
        let back = relief::smooth(0., 100., dt) * (1. - relief::smooth(160., 560., dt));
        (3. + strength).min(9.) * back * 0.35
    }

    /// When an attacker before a small town is struck mid-lunge (or just before/after contact), the shove rotates its
    /// offset from rest as the lunge retreats. The partner sharing the town must keep clear without jumping to the opposite side.
    #[test]
    fn struck_attacker_mid_lunge_never_shifts_partner_in_town() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let [x, y] = geom::center(4, 4);
        let far = |[a, b]: [f32; 2], [c, e]: [f32; 2]| (a - c).hypot(b - e);
        let ease = |t: f32| {
            let t = t.clamp(0., 1.);
            if t < 0.5 {
                2. * t * t
            } else {
                1. - (-2. * t + 2.).powi(2) / 2.
            }
        };
        // `lungeTimes` in combatFx.ts: at the pace of this map, at its quickest, and for a turn that began on the 2D map.
        let lunge_amt = |dt: f32, mounted: bool, [out, stay, back]: [f32; 3]| {
            let reach = if mounted { 0.5 } else { 0.4 };
            if dt < -out || dt > stay + back {
                0.
            } else if dt < 0. {
                reach * (1. + dt / out).powi(2)
            } else {
                reach * (1. - ease((dt - stay) / back))
            }
        };
        const PACES: [[f32; 3]; 3] = [
            [210., 100., 550.],
            [168., 100., 550.],
            [280. * 0.42, 0., 280. * 0.9],
        ];
        let heading = |[dx, dy]: [f32; 2]| (-dx).atan2(dy);
        let row = |unit: f32,
                   [rx, ry]: [f32; 2],
                   [ox, oy]: [f32; 2],
                   head: f32,
                   turned: f32,
                   clip: f32,
                   share: f32| {
            let mut row = [0.; POSE];
            (row[0], row[1], row[2], row[3]) = (unit, 40., x + rx + ox, y + ry + oy);
            (row[4], row[5], row[6], row[7]) = (head, turned, clip, share);
            (row[13], row[14]) = (x + rx, y + ry);
            row
        };

        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let tiles = vec![("Grassland", true, 0); 81];
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let size = [293u32, 252];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
        let cities = serde_json::json!([0, [[40, 1, 1, 2, "Sparta", 0, 0, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
        let units = serde_json::json!([0, [
            {"id": 1, "kind": "Spearman", "color": [20, 80, 100, 255]},
            {"id": 9, "kind": "Settler", "color": [20, 80, 100, 255]}
        ]]);
        board.update_units(&units.to_string()).unwrap();
        let own_pack = towns::pack(towns::look(1, towns::SIZES[1]));
        (board.install_pack(d, q, &own_pack, &pack::files(&own_pack), &|_, _, _| Ok(()))).unwrap();

        // Exact #3674 review case: turn 60°, attacking NE (-60°), struck from E (pushed W, 180°) at 1700 ms.
        // Before the fix, the partner jumped 5.42 units between 1898 ms and 1899 ms.
        let run = |board: &mut Board,
                   att_slot: f32,
                   att_side: i32,
                   blow_side: i32,
                   blow_t: i32,
                   blow_amt: f32,
                   mounted: bool,
                   partner_hit: bool,
                   step_ms: i32,
                   pace: [f32; 3]| {
            board.pose_units(&[]);
            let (as_, ac) = (att_side as f32 * FRAC_PI_3).sin_cos();
            let (bs, bc) = (blow_side as f32 * FRAC_PI_3).sin_cos();
            let att_head = heading([ac, as_]);
            let blow_head = heading([-bc, -bs]);
            let att_rest = PAIR.map(|v| v * att_slot);
            let part_rest = PAIR.map(|v| -v * att_slot);
            let rest_partner = board.place([x + part_rest[0], y + part_rest[1]]);
            let mut last: Option<[[f32; 2]; 2]> = None;
            let mut max_partner_step = 0f32;
            let mut max_t = 0;
            let mut facing = 0.0_f32;
            let mut turn_prog = 0.0_f32;
            let dt = step_ms as f32;
            for t in (1340..=2420).step_by(step_ms as usize) {
                let k = lunge_amt((t - 1700) as f32, mounted, pace) * geom::HEX_W;
                let hit = town_shove((t - blow_t) as f32, blow_amt);
                let att_off = [ac * k + bc * hit, as_ * k + bs * hit];
                let part_off = if partner_hit {
                    let ph = town_shove((t - 1700) as f32, 5.);
                    [bc * ph, bs * ph]
                } else {
                    [0., 0.]
                };
                // Strike from 1350..2350; a simultaneous or later Hit takes over heading/clip from blow_t onward.
                let (clip, share, target_head) =
                    if blow_t >= 1700 && (blow_t..blow_t + 620).contains(&t) {
                        (3., (t - blow_t) as f32 / 620., Some(blow_head))
                    } else if (1350..2350).contains(&t) {
                        let sh = if t < 1700 {
                            0.35 * (t - 1350) as f32 / 350.
                        } else {
                            0.35 + 0.65 * (t - 1700) as f32 / 650.
                        };
                        (2., sh, Some(att_head))
                    } else {
                        (0., 0., None)
                    };
                let due = if clip != 2. {
                    0.
                } else if t >= 1700 {
                    1.
                } else {
                    dt / ((1700 - t) as f32 + dt)
                };
                if let Some(target) = target_head {
                    let off = (target - facing).sin().atan2((target - facing).cos());
                    let near = turn_prog == 0. || due == 1. || off.abs() < 0.01;
                    facing = if near {
                        target
                    } else {
                        facing + off * due.max(1. - (-dt / 80.).exp())
                    };
                    turn_prog = (turn_prog + (dt / 220.).max((1. - turn_prog) * due)).clamp(0., 1.);
                } else {
                    turn_prog = (turn_prog - dt / 420.).clamp(0., 1.);
                }
                let turned = relief::smooth(0., 1., turn_prog);
                let (p_clip, p_share, p_turned) = if partner_hit && (1700..2320).contains(&t) {
                    (3., (t - 1700) as f32 / 620., 1.)
                } else {
                    (0., 0., 0.)
                };
                let rows = [
                    row(0., att_rest, att_off, facing, turned, clip, share),
                    row(
                        1., part_rest, part_off, blow_head, p_turned, p_clip, p_share,
                    ),
                ];
                board.pose_units(rows.as_flattened());
                let now = [0, 1].map(|i| board.feet(&board.poses[i]));
                assert_eq!(now, [0, 1].map(|i| board.stand(board.poses[i].at)));
                assert!(
                    far(now[0], now[1]) > 15.,
                    "slot={att_slot} att={att_side} blow={blow_side} blow_t={blow_t} t={t}: sep={}",
                    far(now[0], now[1])
                );
                if let Some(prev) = last {
                    let step = far(now[1], prev[1]);
                    if step > max_partner_step {
                        max_partner_step = step;
                        max_t = t;
                    }
                }
                last = Some(now);
            }
            assert!(
                far(last.unwrap()[1], rest_partner) < 0.01,
                "partner did not settle back to rest"
            );
            (max_partner_step, max_t)
        };

        // 1 ms replay of the exact #3674 review case (turn 60°, NE=-60° (5), pushed W=180° (3), struck at 1700 ms),
        // for both foot and mounted attackers and both slots.
        board.set_view([x, y], 1.25, 50., 60., [1440., 900.]);
        board.prepare(d, q);
        for pace in PACES {
            for (slot, mounted) in [(1., false), (1., true), (-1., false)] {
                let (step, at_t) = run(&mut board, slot, 5, 3, 1700, 5., mounted, false, 1, pace);
                assert!(
                    step < 1.0,
                    "exact #3674 case (slot={slot}, mounted={mounted}, pace={pace:?}): partner shifted {step:.2} units in 1 ms at t={at_t} ms"
                );
            }
        }

        // Sweep all 24 camera turns, 6 attack sides, 6 blow sides, and multiple timings/strengths.
        for (turn, pace) in (0..24).flat_map(|turn| PACES.map(|pace| (turn, pace))) {
            board.set_view([x, y], 1.25, 50., 15. * turn as f32, [1440., 900.]);
            board.prepare(d, q);
            for att_side in 0..6 {
                for blow_side in 0..6 {
                    for (blow_t, amt, p_hit) in [
                        (1700, 5., false),
                        (1500, 5., false),
                        (1850, 8., false),
                        (1700, 5., true),
                    ] {
                        let (step, at_t) = run(
                            &mut board, 1., att_side, blow_side, blow_t, amt, false, p_hit, 4, pace,
                        );
                        assert!(
                            step < 4.5,
                            "turn={} att={att_side} blow={blow_side} blow_t={blow_t} amt={amt} p_hit={p_hit} pace={pace:?}: partner shifted {step:.2} in 4 ms at t={at_t}",
                            15 * turn
                        );
                    }
                }
            }
        }
    }

    /// A unit that walks into a small unwalled town and immediately lunges out (turning 0°, 60°, 120°, or 180°) has its
    /// `Pose::heading` still easing from the walk facing until contact (`share == 0.35`). The board must not flip the
    /// passing side mid-lunge as that eased heading crosses 60° boundaries.
    #[test]
    fn walk_in_then_lunge_never_shifts_partner_in_town() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let [x, y] = geom::center(4, 4);
        let far = |[a, b]: [f32; 2], [c, e]: [f32; 2]| (a - c).hypot(b - e);
        let ease = |t: f32| {
            let t = t.clamp(0., 1.);
            if t < 0.5 {
                2. * t * t
            } else {
                1. - (-2. * t + 2.).powi(2) / 2.
            }
        };
        let heading = |[dx, dy]: [f32; 2]| (-dx).atan2(dy);

        // Replay one walk-in (`t0..t0 + 0.94 * step_ms`) followed by a lunge (contact `t0 + 1.5 * step_ms`) using the
        // page's exact heading/slip easing, optionally with a blow at/after contact and a paused-frame check mid-lunge.
        let replay = |board: &mut Board,
                      att_slot: f32,
                      walk_side: i32,
                      att_side: i32,
                      step_ms: f32,
                      blow: Option<(f32, i32)>,
                      dt_ms: f32,
                      speed: f32,
                      check_pause: bool| {
            board.pose_units(&[]);
            let (ws, wc) = (walk_side as f32 * FRAC_PI_3).sin_cos();
            let (as_, ac) = (att_side as f32 * FRAC_PI_3).sin_cos();
            let from_xy = [x - wc * geom::HEX_W, y - ws * geom::HEX_W];
            let walk_head = heading([wc, ws]);
            let att_head = heading([ac, as_]);
            let att_rest_final = PAIR.map(|v| v * att_slot);
            let part_rest = PAIR.map(|v| -v * att_slot);
            // `lungeTimes` in combatFx.ts. A round this long is one at the pace of this map, a shorter one began on the 2D map.
            let (out, stay, back) = if step_ms >= 400. {
                (step_ms * 0.42, 100., 550.)
            } else {
                (step_ms * 0.42, 0., step_ms * 0.9)
            };
            let lunge_step = |dt: f32| {
                if dt < -out || dt > stay + back {
                    0.
                } else if dt < 0. {
                    0.4 * (1. + dt / out).powi(2)
                } else {
                    0.4 * (1. - ease((dt - stay) / back))
                }
            };
            let t0 = 1420.0_f32;
            let t1 = t0 + step_ms * 0.94;
            let contact = t0 + step_ms * 1.5;
            let (beat_from, beat_to) = (contact - 350., contact + 650.);
            let strike_start = t1.min((contact - 0.43 * step_ms).max(beat_from));
            let t_end = contact + stay + back + if blow.is_some() { 350. } else { 20. };
            let mut facing = 0.0_f32;
            let mut turn = 0.0_f32;
            let mut slip = [0.0_f32; 2];
            let mut was_stacked = false;
            let mut was_at = from_xy;
            let mut last_partner: Option<[f32; 2]> = None;
            let mut max_step = 0.0_f32;
            let mut max_t = 0.0_f32;
            let mut t = t0;
            let mut pause_checked = false;
            while t <= t_end {
                // Step coarsely through the early approach before the town, then at the requested frame rate.
                let step_dt = if t < t1 - 20. && dt_ms < 10. {
                    20.
                } else {
                    dt_ms
                };
                let went = step_dt * speed;
                let walking = t >= t0 && t <= t1;
                let (still, home, leg_share) = if walking {
                    let s = ease((t - t0) / (t1 - t0));
                    let at = [
                        from_xy[0] + (x - from_xy[0]) * s,
                        from_xy[1] + (y - from_xy[1]) * s,
                    ];
                    (at, if s < 0.5 { 39. } else { 40. }, s)
                } else {
                    ([x + att_rest_final[0], y + att_rest_final[1]], 40., 1.)
                };
                let stacked = !walking;
                if stacked != was_stacked {
                    slip = [was_at[0] - still[0], was_at[1] - still[1]];
                    was_stacked = stacked;
                }
                let keep = (-step_dt.max(went) / 90.).exp();
                if slip[0].hypot(slip[1]) * keep < 0.05 {
                    slip = [0., 0.];
                } else {
                    slip = [slip[0] * keep, slip[1] * keep];
                }
                let m_at = [still[0] + slip[0], still[1] + slip[1]];
                was_at = m_at;

                let hit_beat = blow.filter(|&(bt, _)| t >= bt && t < bt + 620.);
                let fighting = t >= strike_start && t < beat_to;
                let (clip, share, target_head) = if let Some((bt, b_side)) = hit_beat {
                    let (bs, bc) = (b_side as f32 * FRAC_PI_3).sin_cos();
                    (3., (t - bt) / 620., Some(heading([-bc, -bs])))
                } else if fighting {
                    let sh = if t < contact {
                        0.35 * (t - beat_from) / (contact - beat_from)
                    } else {
                        0.35 + 0.65 * (t - contact) / (beat_to - contact)
                    };
                    (2., sh, Some(att_head))
                } else if walking {
                    (1., leg_share, Some(walk_head))
                } else {
                    (0., 0., None)
                };
                let due = if clip != 2. {
                    0.
                } else if t >= contact {
                    1.
                } else {
                    went / (contact - t + went)
                };
                if let Some(target) = target_head {
                    let off = (target - facing).sin().atan2((target - facing).cos());
                    let near = turn == 0. || due == 1. || off.abs() < 0.01;
                    facing = if near {
                        target
                    } else {
                        facing + off * due.max(1. - (-step_dt / 80.).exp())
                    };
                    turn = (turn + (step_dt / 220.).max((1. - turn) * due)).clamp(0., 1.);
                } else {
                    turn = (turn - step_dt / 420.).clamp(0., 1.);
                }
                let turned = relief::smooth(0., 1., turn);
                let k = lunge_step(t - contact) * geom::HEX_W;
                let (bx, by) = blow.map_or((0., 0.), |(bt, b_side)| {
                    let (bs, bc) = (b_side as f32 * FRAC_PI_3).sin_cos();
                    let h = town_shove(t - bt, 5.);
                    (bc * h, bs * h)
                });
                let place = [m_at[0] + ac * k + bx, m_at[1] + as_ * k + by];

                let mut att_row = [0.; POSE];
                (att_row[0], att_row[1], att_row[2], att_row[3]) = (0., home, place[0], place[1]);
                (att_row[4], att_row[5], att_row[6], att_row[7], att_row[8]) = (
                    facing,
                    turned,
                    clip,
                    share,
                    if clip == 1. { 1. } else { 0. },
                );
                (att_row[13], att_row[14]) = (m_at[0], m_at[1]);

                let mut part_row = [0.; POSE];
                let pr = [x + part_rest[0], y + part_rest[1]];
                (part_row[0], part_row[1], part_row[2], part_row[3]) = (1., 40., pr[0], pr[1]);
                (part_row[13], part_row[14]) = (pr[0], pr[1]);

                let rows = [att_row, part_row];
                board.pose_units(rows.as_flattened());
                if blow.is_none() && k > 0.01 {
                    let (_, dir) = board.lunged[&1]
                        .held
                        .expect("lunge tracked while displaced");
                    let want = snap_hex([ac, as_]);
                    assert!(
                        far(dir, want) < 1e-4,
                        "walk={walk_side} att={att_side} t={t}: tracked dir {dir:?} != {want:?}"
                    );
                }
                let p_idx = board.poses.iter().position(|p| p.unit == 1).unwrap();
                let partner_now = board.feet(&board.poses[p_idx]);
                if check_pause && !pause_checked && t >= contact - 60. {
                    pause_checked = true;
                    let before = board.lunged.get(&1).map(|l| (l.held, l.strike));
                    board.pose_units(rows.as_flattened());
                    let again = board.feet(&board.poses[p_idx]);
                    assert_eq!(partner_now, again, "paused frame shifted partner");
                    assert_eq!(
                        before,
                        board.lunged.get(&1).map(|l| (l.held, l.strike)),
                        "paused frame altered lunge tracking"
                    );
                }
                if let Some(prev) = last_partner {
                    let step = far(partner_now, prev);
                    if step > max_step {
                        max_step = step;
                        max_t = t;
                    }
                }
                last_partner = Some(partner_now);
                t += went;
            }
            (max_step, max_t)
        };

        for tier in [0u8, 1] {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            let tiles = vec![("Grassland", true, 0); 81];
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let size = [293u32, 252];
            let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
            (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
            let cities = serde_json::json!([0, [[40, 1, tier, 2, "Sparta", 0, 0, 0]]]);
            board.update_cities(&cities.to_string()).unwrap();
            let units = serde_json::json!([0, [
                {"id": 1, "kind": "Spearman", "color": [20, 80, 100, 255]},
                {"id": 9, "kind": "Settler", "color": [20, 80, 100, 255]}
            ]]);
            board.update_units(&units.to_string()).unwrap();
            let own_pack = towns::pack(towns::look(1, towns::SIZES[usize::from(tier)]));
            (board.install_pack(d, q, &own_pack, &pack::files(&own_pack), &|_, _, _| Ok(())))
                .unwrap();

            for turn in 0..24 {
                board.set_view([x, y], 1.25, 50., 15. * turn as f32, [1440., 900.]);
                board.prepare(d, q);
                // Cover all 6 walk directions at the repro camera angles (0° and 60°), and rotate walk_side across all 24 turns.
                let walks: &[i32] = if matches!(turn, 0 | 4) {
                    &[0, 1, 2, 3, 4, 5]
                } else {
                    &[turn % 6]
                };
                for slot in [1., -1.] {
                    for &walk_side in walks {
                        for delta in [0, 1, 2, 3, 4, 5] {
                            let att_side = (walk_side + delta) % 6;
                            let pause = tier == 0 && turn == 0 && slot == 1. && walk_side == 0;
                            for step_ms in [500., 400., 280.] {
                                let (step, at_t) = replay(
                                    &mut board, slot, walk_side, att_side, step_ms, None, 2., 1.,
                                    pause,
                                );
                                assert!(
                                    step < 1.2,
                                    "tier={tier} turn={} slot={slot} walk={walk_side} att={att_side} delta={} step_ms={step_ms}: partner jumped {step:.2} in 2 ms at t={at_t}",
                                    15 * turn,
                                    delta * 60
                                );
                            }
                        }
                    }
                    // Also check 60 fps (1x & 2x), shorter round (`stepMs = 140`),
                    // and a mid-lunge blow at or after contact.
                    for &(delta, step_ms, blow, dt_ms, speed, limit) in &[
                        (2, 500., None, 1000. / 60., 1., 9.0),
                        (3, 500., None, 1000. / 60., 1., 9.0),
                        (2, 400., None, 1000. / 60., 2., 14.0),
                        (3, 500., Some((2170., 1)), 2., 1., 2.0),
                        (2, 400., Some((2130., 4)), 2., 1., 2.0),
                        (2, 280., None, 1000. / 60., 1., 9.0),
                        (3, 280., None, 1000. / 60., 1., 9.0),
                        (2, 280., None, 1000. / 60., 2., 14.0),
                        (2, 140., None, 2., 1., 3.5),
                        (3, 140., None, 2., 1., 3.5),
                        (3, 280., Some((1840., 1)), 2., 1., 2.0),
                        (2, 280., Some((1950., 4)), 2., 1., 2.0),
                    ] {
                        let (step, at_t) = replay(
                            &mut board, slot, 0, delta, step_ms, blow, dt_ms, speed, false,
                        );
                        assert!(
                            step < limit,
                            "tier={tier} turn={} slot={slot} delta={} step_ms={step_ms} blow={blow:?} dt={dt_ms:.1} speed={speed}: partner jumped {step:.2} at t={at_t}",
                            15 * turn,
                            delta * 60
                        );
                    }
                }
            }

            // Cannon recoil after shot release (`share >= 0.35`): backward offset must not push the partner aside.
            board.set_view([x, y], 1.25, 50., 0., [1440., 900.]);
            board.prepare(d, q);
            board.pose_units(&[]);
            let pr = [x - PAIR[0], y - PAIR[1]];
            let rest_partner = board.place(pr);
            for side in 0..6 {
                let (ss, sc) = (side as f32 * FRAC_PI_3).sin_cos();
                let head = heading([sc, ss]);
                let mut att_row = [0.; POSE];
                let ar = [x + PAIR[0], y + PAIR[1]];
                (att_row[0], att_row[1], att_row[2], att_row[3]) =
                    (0., 40., ar[0] - sc * 8., ar[1] - ss * 8.);
                (att_row[4], att_row[5], att_row[6], att_row[7]) = (head, 1., 2., 0.40);
                (att_row[13], att_row[14]) = (ar[0], ar[1]);
                let mut part_row = [0.; POSE];
                (part_row[0], part_row[1], part_row[2], part_row[3]) = (1., 40., pr[0], pr[1]);
                (part_row[13], part_row[14]) = (pr[0], pr[1]);
                board.pose_units([att_row, part_row].as_flattened());
                let partner_now = board.feet(&board.poses[1]);
                assert!(
                    far(partner_now, rest_partner) < 0.01,
                    "tier={tier} recoil side={side}: partner moved {:.2}",
                    far(partner_now, rest_partner)
                );
            }
        }
    }

    /// What the paint reads of each sample of the land: its height, and its lie with the stone on it.
    fn painted(land: &land::Land) -> Vec<(f32, [u8; 4])> {
        let [w, h] = land.grid;
        let lies = land.lay([0, 0, w, h]);
        let look = |(k, lie): (usize, [u8; 4])| (land.sample(k % w, k / w), lie);
        lies.into_iter().enumerate().map(look).collect()
    }

    #[test]
    fn a_mountain_found_or_lost_or_turned_wonder_leaves_no_stale_paint() {
        use Terrain::*;
        const HERE: usize = 4 * 9 + 4;
        let files = pack::files("wonders");
        let wonders = pack::Pack::named("wonders", &files).unwrap();
        let shapes = || wonders::Shapes::read(&wonders, &files).unwrap();
        let mut most = 0f32;
        for game in 0..12usize {
            let toss = |i: usize| crate::noise::rnd(i as i64, game as i64, 11);
            // Few mountains, so that many stand alone but for this one, or enough for some ranges.
            let share = [0.12, 0.3][game % 2];
            let tiles = |here: Option<Terrain>| -> Vec<_> {
                let land = |i| match toss(i) {
                    _ if i == HERE => here,
                    t if t < share => Some(Mountains),
                    t if t < 0.5 => Some(Hills),
                    _ => Some(Plains),
                };
                (0..81).map(|i| land(i).map(|t| (t, true, 0))).collect()
            };
            let sight = |here, wonders| Sight {
                format: 1,
                seat: legatum_core::types::PlayerId(0),
                size: [9, 9],
                tiles: tiles(here),
                wonders,
                resources: vec![],
            };
            let fuji = || vec![(HERE as u32, legatum_core::wonders::Wonder::MountFuji)];
            // Found, lost, and a wonder whose shape comes after the land.
            for change in 0..3 {
                let (before, after) = match change {
                    0 => (sight(None, vec![]), sight(Some(Mountains), vec![])),
                    1 => (sight(Some(Mountains), vec![]), sight(Some(Plains), vec![])),
                    _ => (
                        sight(Some(Mountains), fuji()),
                        sight(Some(Mountains), fuji()),
                    ),
                };
                let raised = |sight, shaped: bool| {
                    let mut land = land::Land::default();
                    if shaped {
                        land.shape(shapes());
                    }
                    land.see(sight);
                    land.raise(usize::MAX);
                    land
                };
                let (mut land, fresh) = (raised(before, false), raised(after.clone(), change == 2));
                let old = painted(&land);
                // Every page round the place is painted, and then those that the change reaches.
                let view = View::new(geom::center(4, 4), 4., 50., 0., [1440., 900.]);
                let view = view.unwrap();
                let mut pages = pages::Pages::default();
                let mut paint = |changed: Vec<land::Rect>| {
                    changed.into_iter().for_each(|part| pages.change(part));
                    let mut keys = BTreeSet::new();
                    loop {
                        let bounds = [-60., -60., 620., 500.];
                        let next =
                            pages.next(&view, 1., bounds, |_| vec![], |_| false, pages::EACH);
                        keys.extend(next.iter().map(|n| n.0));
                        if next.is_empty() {
                            return keys;
                        }
                    }
                };
                reshaped(&mut land);
                let all = paint(vec![]);
                match change {
                    2 => drop(land.shape(shapes())),
                    _ => drop(land.see(after)),
                }
                let again = paint(reshaped(&mut land));
                land.raise(usize::MAX);
                let new = painted(&land);
                assert!(new == painted(&fresh));
                let [x, y] = geom::center(4, 4);
                for k in (0..old.len()).filter(|&k| old[k] != new[k]) {
                    let at = [k % land.grid[0], k / land.grid[0]];
                    let [px, py] = at.map(|v| v as f32 + 0.5 - land::MARGIN);
                    most = most.max((px - x).abs()).max((py - y).abs());
                    for level in 0..pages::LEVELS {
                        let cell = |v: f32| ((v + pages::LEAD) / pages::side(level)).floor() as i32;
                        // Paint also reads the heights 17 off (`raised` in ground.wgsl).
                        for [a, b] in [[0., 0.], [17., 0.], [-17., 0.], [0., 17.], [0., -17.]] {
                            let page = (level, cell(px + a), cell(py + b));
                            let stale = all.contains(&page) && !again.contains(&page);
                            assert!(!stale, "{game} {change}: {page:?} at {px} {py}");
                        }
                    }
                }
            }
        }
        // Further than a hex and its foot, or this tested nothing.
        assert!(most > 100., "{most}");
    }

    #[test]
    fn a_change_plants_what_a_board_opened_afresh_has() {
        const SIZE: [i32; 2] = [16, 12];
        const LANDS: [&str; 7] = [
            "Forest",
            "Plains",
            "Hills",
            "Tundra",
            "Desert",
            "Coast",
            "Grassland",
        ];
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let count = (SIZE[0] * SIZE[1]) as u32;
        let toss = |step: u32, salt: i64, of: u32| {
            ((crate::noise::rnd(i64::from(step), salt, 31) * f64::from(of)) as u32).min(of - 1)
        };
        let shore = [
            ((SIZE[0] as f32 + 0.5) * geom::HEX_W / 2.).ceil() as u32,
            340,
        ];
        // Everything a board is told, to change one piece at a time.
        let mut tiles: Vec<_> = (0..count)
            .map(|i| {
                (toss(i, 1, 4) > 0)
                    .then(|| (LANDS[toss(i, 2, 14) as usize / 2], true, toss(i, 3, 64)))
            })
            .collect();
        // Sea in the west, and then a river every 32 units.
        let texel = |k: u32| {
            if k % shore[0] < 130 {
                [90, 0, 0, 0]
            } else if k % shore[0] % 16 < 2 {
                [255u8, 140, 0, 58]
            } else {
                [255, 0, 0, 0]
            }
        };
        let mut texels: Vec<u8> = (0..shore[0] * shore[1]).flat_map(texel).collect();
        // A city's size, age, owner and walls.
        let mut cities: BTreeMap<u32, (u8, u8, &str, u8)> = BTreeMap::new();
        let mut works = BTreeMap::new();
        let (mut camps, mut roads) = (BTreeSet::new(), vec![0u8; count as usize]);
        let mut borders = roads.clone();
        const WONDERS: [(u32, &str); 8] = [
            (37, "VictoriaFalls"),
            (55, "IguazuFalls"),
            (70, "MountFuji"),
            (84, "GreatBarrierReef"),
            (100, "GrandCanyon"),
            (118, "HaLongBay"),
            (137, "Uluru"),
            (150, "GiantsCauseway"),
        ];
        let packs = ["works", "wonders"].map(|name| (name, pack::files(name)));
        let start = || {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            for (name, files) in &packs {
                board
                    .install_pack(d, q, name, files, &|_, _, _| Ok(()))
                    .unwrap();
            }
            board
        };
        // Another seat starts a board over, so one board serves for all the fresh ones.
        let (mut grown, mut fresh) = (start(), start());
        let heights = |board: &Board| {
            let [w, h] = board.land.grid;
            let line = |j| (0..w).map(move |i| (i, j));
            let all = (0..h).flat_map(line).map(|(i, j)| board.land.sample(i, j));
            all.collect::<Vec<_>>()
        };
        let (mut bridges, mut stills, mut grew, mut schools) = (0, 0, 0, [0; 2]);
        for step in 0..450 {
            let tile = toss(step, 10, count);
            let i = tile as usize;
            let all = [0, 0, shore[0], shore[1]];
            let mut place = (step == 0).then_some(all);
            // A town the seat knows that grows, falls or gets walls moves no land and no river.
            let mut still = None;
            match toss(step, 11, 8) {
                0 | 1 => {
                    let known = tiles[i].is_some();
                    let live = known && toss(step, 12, 2) == 0;
                    tiles[i] = Some((LANDS[toss(step, 13, 7) as usize], live, toss(step, 20, 64)));
                }
                2 if cities.remove(&tile).is_none() => cities.extend([(tile, (0, 1, "Sparta", 0))]),
                3 if works.remove(&tile).is_none() => {
                    let kind = ["Farm", "Farm", "Farm", "Mine", "LumberMill", "Pasture"]
                        [toss(step, 14, 6) as usize];
                    works.insert(tile, kind);
                }
                4 if step % 2 == 0 => borders[i] = toss(step, 15, 64) as u8,
                4 => roads[i] = toss(step, 15, 64) as u8,
                5 if !camps.remove(&tile) => drop(camps.insert(tile)),
                6 => {
                    let new = [[90u8, 0, 0, 0], [255, 140, 0, 58], [255, 0, 0, 0]];
                    let new = new[toss(step, 16, 3) as usize];
                    let [x, y] = [toss(step, 17, shore[0] - 20), toss(step, 18, 320)];
                    place = Some([x, y, 20, 20]);
                    for y in y..y + 20 {
                        let at = ((y * shore[0] + x) * 4) as usize;
                        new.repeat(20).swap_with_slice(&mut texels[at..at + 80]);
                    }
                }
                7 if !cities.is_empty() => {
                    let one = toss(step, 21, cities.len() as u32) as usize;
                    let owner = ["Sparta", "Rome"][toss(step, 24, 2) as usize];
                    let [tier, era, walls] = [22, 23, 25].map(|salt| toss(step, salt, 3) as u8);
                    *cities.values_mut().nth(one).unwrap() = (tier, era, owner, walls);
                    grown.prepare(d, q);
                    still = Some((heights(&grown), grown.bridges.clone(), grown.works.clone()));
                }
                _ => {}
            }
            let on = |t: &u32| tiles[*t as usize].is_some();
            let send = |board: &mut Board, seat: u32, place: Option<[u32; 4]>| {
                let wonders: Vec<_> = WONDERS.iter().filter(|w| on(&w.0)).collect();
                let land = serde_json::json!({"format": packets::FORMAT, "seat": seat, "size": SIZE, "tiles": tiles, "wonders": wonders});
                board.update(d, &land.to_string()).unwrap();
                if let Some([x, y, w, h]) = place {
                    let rows = (y..y + h).flat_map(|y| {
                        let at = ((y * shore[0] + x) * 4) as usize;
                        &texels[at..at + w as usize * 4]
                    });
                    let part: Vec<u8> = rows.copied().collect();
                    board
                        .update_shores(d, q, shore, [x, y, w, h], &part)
                        .unwrap();
                }
                let rows: Vec<_> = (cities.iter().filter(|(t, _)| on(t)))
                    .map(|(t, (tier, era, owner, walls))| (t, t, tier, era, owner, walls, 0))
                    .collect();
                board
                    .update_cities(&serde_json::json!([seat, rows]).to_string())
                    .unwrap();
                let rows: Vec<_> = (works.iter().filter(|(t, _)| on(t)))
                    .map(
                        |(t, kind)| {
                            let wet = tiles[*t as usize].is_some_and(|k| k.0 == "Coast");
                            let upgraded = if wet {
                                ["Farm", "Mine"].contains(kind)
                            } else {
                                *t % 2 == 0
                            };
                            let kind = if wet { "FishingBoats" } else { kind };
                            serde_json::json!({"tile": t, "kind": kind, "upgraded": upgraded, "pillaged": *t % 3 == 0})
                        },
                    )
                    .collect();
                board
                    .update_improvements(&serde_json::json!([seat, rows]).to_string())
                    .unwrap();
                let rows: Vec<_> = (camps.iter().filter(|t| on(t)))
                    .map(|t| (t, ["Camp", "Ruin"][*t as usize % 2]))
                    .map(|(t, kind)| serde_json::json!({"tile": t, "kind": kind}))
                    .collect();
                board
                    .update_sites(&serde_json::json!([seat, rows]).to_string())
                    .unwrap();
                let known = |sides: &[u8]| -> Vec<u8> {
                    let own = (0..count).map(|t| if on(&t) { sides[t as usize] } else { 0 });
                    own.collect()
                };
                board.update_roads(&known(&roads)).unwrap();
                board.update_borders(&known(&borders)).unwrap();
                let coast = |t: &u32| tiles[*t as usize].is_some_and(|k| k.0 == "Coast");
                let rows: Vec<_> = (0..count).filter(coast).collect();
                board
                    .update_fish(&serde_json::json!([seat, rows]).to_string())
                    .unwrap();
            };
            send(&mut grown, 0, place);
            if let Some(before) = still {
                grown.prepare(d, q);
                // Unless it grew into a work next door, and that turned away.
                if before.2 == grown.works {
                    let now = (heights(&grown), grown.bridges.clone(), grown.works.clone());
                    assert!(before == now, "step {step}: a known town moved the land");
                    stills += 1;
                }
            }
            if toss(step, 19, 3) == 0 {
                continue;
            }
            grown.prepare(d, q);
            assert!(grown.get_ready(d, q));
            send(&mut fresh, 1 + step % 2, Some(all));
            while step % 4 == 0 && !fresh.get_ready(d, q) {}
            fresh.prepare(d, q);
            let wrong = (0..count as usize).filter(|&t| grown.growth[t] != fresh.growth[t]);
            let wrong: Vec<_> = wrong.collect();
            assert!(wrong.is_empty(), "step {step} on {tile}: {wrong:?} differ");
            let homes = &fresh.fish.homes;
            assert!(grown.fish.homes == *homes, "step {step}: other fish");
            for (work, _) in homes.values().filter(|h| h.1.is_some()) {
                schools[usize::from(work.is_some())] += 1;
            }
            for g in &fresh.growth {
                let ball = |m: usize, scale: f32| {
                    let half = scatter::HIGH[m] / 2.;
                    scale * (half + half.hypot(scatter::REACH[m]))
                };
                let trees = (g.trees.iter())
                    .map(|(z, t)| ([t.at[0], t.at[1], *z], ball(t.model as usize, t.scale)));
                let bushes = (g.bushes.iter()).map(|(z, _, b)| {
                    let wide = 1.2 * b.wide / scatter::REACH[0];
                    ([b.at[0], b.at[1], *z], 2. * ball(0, wide))
                });
                let tufts = (g.tufts.iter()).map(|(z, t)| ([t.at[0], t.at[1], *z], 6. * t.scale));
                for (at, reach) in trees.chain(bushes).chain(tufts) {
                    let far = glam::Vec3::from(at).distance(g.feet.0.into());
                    assert!(far < g.feet.1 + 0.01 && reach < GROWN, "{at:?} by {reach}");
                    grew += 1;
                }
            }
            assert_eq!(grown.bridges, fresh.bridges, "step {step} on {tile}");
            assert_eq!(grown.works, fresh.works, "step {step} on {tile}");
            assert!(
                heights(&grown) == heights(&fresh),
                "step {step} on {tile}: other land"
            );
            bridges += fresh.bridges.len();
        }
        assert!(bridges > 1000, "only {bridges} bridges");
        assert!(stills > 20, "only {stills} towns changed");
        assert!(grew > 10_000, "only {grew} plants");
        assert!(
            schools[0] > 100 && schools[1] > 20,
            "only {schools:?} schools, without a work and with one"
        );
    }

    /// A border that comes to a Quarry's hex turns it out of the line's way, and one that goes lets it back, as on a board that
    /// never had another.
    #[test]
    fn a_quarry_stands_by_its_borders_of_today() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [i32; 2] = [9, 7];
        let start = || {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            (board.install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))).unwrap();
            let tiles = vec![("Plains", true, 0); 63];
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let rows: Vec<_> = (0..63)
                .map(|t| {
                    let kind = ["Quarry", "Mine"][t % 2];
                    serde_json::json!({"tile": t, "kind": kind, "upgraded": false, "pillaged": false})
                })
                .collect();
            (board.update_improvements(&serde_json::json!([0, rows]).to_string())).unwrap();
            board
        };
        let mut old = start();
        let mut seen = Vec::new();
        for sides in [0, 0b111111, 0b000001, 0b010000, 0] {
            let mut fresh = start();
            for board in [&mut old, &mut fresh] {
                board.update_borders(&[sides; 63]).unwrap();
                board.prepare(d, q);
            }
            assert_eq!(old.works, fresh.works, "{sides:06b}");
            assert!(old.growth == fresh.growth, "{sides:06b}");
            seen.push(old.works.clone());
        }
        assert_ne!(seen[0], seen[1], "no work turned for the border");
        assert_eq!(seen[0], seen[4]);
    }

    /// The cattle on a unit's ring go while it stands there, and the rest of the herd stays: none go for a soldier, some for a
    /// horseman, and all of them for a tank.
    #[test]
    fn a_herd_makes_way_for_a_wide_unit() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        for name in ["works", "unit-foot", "unit-horseman", "unit-tank"] {
            (board.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
        }
        let tiles = vec![("Plains", true, 0); 81];
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let color = [20, 80, 100, 255];
        let units = serde_json::json!([0, [{"id": 1, "kind": "Spearman", "color": color}, {"id": 2, "kind": "Horseman", "color": color},
            {"id": 3, "kind": "Tank", "color": color}]]);
        board.update_units(&units.to_string()).unwrap();
        let mut gone = [0; 3];
        for tile in 20..60u32 {
            let [x, y] = geom::center(tile as i32 % 9, tile as i32 / 9);
            let view = View::new([x, y], 4.8, 90., 0., [900., 900.]).unwrap();
            // The triangles of all that stands there, with a pasture or none, and with one of the units or nobody.
            let mut drawn = |pasture: bool, unit: Option<f32>| {
                let rows: Vec<_> = (pasture.then_some(tile).iter())
                    .map(|t| serde_json::json!({"tile": t, "kind": "Pasture", "upgraded": false, "pillaged": false}))
                    .collect();
                (board.update_improvements(&serde_json::json!([0, rows]).to_string())).unwrap();
                let row = |u| {
                    [
                        u,
                        tile as f32,
                        x,
                        y,
                        1.,
                        1.,
                        0.,
                        0.,
                        0.,
                        0.,
                        0.,
                        x,
                        y,
                        x,
                        y,
                        0.,
                        0.,
                    ]
                };
                board.pose_units(unit.map(row).as_slice().as_flattened());
                // Nothing waits for the dust round what is new.
                board.look_away();
                board.prepare(d, q);
                board.crowd(&view, 1., &|_, _| true, &|_, _| true);
                board.crowds.iter_mut().for_each(|c| c.send(d, q));
                board.work()[0][1]
            };
            let pasture = drawn(true, None);
            let mut hidden = |unit| pasture + drawn(false, Some(unit)) - drawn(true, Some(unit));
            let hidden = [0., 1., 2.].map(&mut hidden);
            drawn(true, None);
            let works = &board.models.find("works").unwrap().1.pack.models;
            let cows = works["cow-pale"].levels.iter().map(|l| l.indices.len() / 3);
            let far = board.growth[tile as usize].loose.iter();
            let far = far.filter(|(_, _, l)| l.0.starts_with("cow-"));
            let far: Vec<_> = far
                .map(|(_, _, l)| (l.1[0] - x).hypot(l.1[1] - y))
                .collect();
            for (k, pack) in ["unit-foot", "unit-horseman", "unit-tank"]
                .into_iter()
                .enumerate()
            {
                let ring = board.models.find(pack).unwrap().1.base.unwrap().radius;
                // By the middle of each, with half a cow to spare.
                let on = far.iter().filter(|&&f| f < ring + 2.).count();
                assert!(
                    cows.clone().any(|c| on * c == hidden[k]),
                    "{tile}: {hidden:?} on {ring}, {far:?}"
                );
                gone[k] += on;
            }
            assert_eq!(far.len(), 4);
        }
        let all = 4 * 40;
        assert!(
            gone[0] == 0 && (10..all / 2).contains(&gone[1]) && gone[2] == all,
            "{gone:?} of {all} went"
        );
    }

    /// Hills bend a road further than Plains do, and what stands by it turns to suit.
    #[test]
    fn new_land_under_a_road_turns_the_ruin_beside_it() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [i32; 2] = [8, 7];
        const RUIN: usize = 11;
        let start = || {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            board
                .install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))
                .unwrap();
            board
        };
        let tell = |board: &mut Board, land: &str| {
            let tile = |i| (if i == RUIN { land } else { "Plains" }, true, 0);
            let tiles: Vec<_> = (0..56).map(tile).collect();
            let sight = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            board.update(d, &sight.to_string()).unwrap();
            let ruin = serde_json::json!([0, [{"tile": RUIN, "kind": "Ruin"}]]);
            board.update_sites(&ruin.to_string()).unwrap();
            let mut roads = [0u8; 56];
            roads[RUIN] = 0b101010;
            board.update_roads(&roads).unwrap();
            board.prepare(d, q);
        };
        let (mut old, mut fresh) = (start(), start());
        tell(&mut old, "Plains");
        let before = old.works.clone();
        tell(&mut old, "Hills");
        tell(&mut fresh, "Hills");
        assert_eq!(old.works, fresh.works);
        assert_ne!(
            before, fresh.works,
            "the ruin has to turn for this to show anything"
        );
    }

    /// What stands on dry land turns away from the sea, and what the sea holds does not. A hex can prove to be the other kind.
    #[test]
    fn a_hex_that_proves_to_be_sea_turns_its_ruin_anew() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [i32; 2] = [8, 7];
        const RUIN: i32 = 3 * SIZE[0] + 3;
        let texels = [
            ((SIZE[0] as f32 + 0.5) * geom::HEX_W / 2.).ceil() as u32,
            (((SIZE[1] - 1) as f32 * geom::ROW_H + 2. * geom::HEX_SIZE) / 2.).ceil() as u32,
        ];
        // The sea begins a little west of the ruin's middle. South of it would not do: the ruin stands clear of that side already.
        let coast = geom::center(RUIN % SIZE[0], RUIN / SIZE[0])[0] - 8.;
        let shore: Vec<u8> = (0..texels[0] * texels[1])
            .flat_map(|at| {
                let x = 2. * (at % texels[0]) as f32 + 1. - geom::HEX_W / 2.;
                [(128. + 8. * (x - coast)).clamp(0., 255.) as u8, 0, 0, 0]
            })
            .collect();
        let start = || {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            board
                .install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))
                .unwrap();
            board
        };
        let tell = |board: &mut Board, land: &str| {
            let tile = |i| (if i == RUIN { land } else { "Plains" }, true, 0);
            let tiles: Vec<_> = (0..SIZE[0] * SIZE[1]).map(tile).collect();
            let sight = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            board.update(d, &sight.to_string()).unwrap();
        };
        let finish = |board: &mut Board| {
            let place = [0, 0, texels[0], texels[1]];
            board.update_shores(d, q, texels, place, &shore).unwrap();
            let ruin = serde_json::json!([0, [{"tile": RUIN, "kind": "Ruin"}]]);
            board.update_sites(&ruin.to_string()).unwrap();
            board.prepare(d, q);
        };
        let turn = |board: &Board| board.works[&(RUIN as u32)].turn;
        let (mut old, mut fresh) = (start(), start());
        tell(&mut old, "Plains");
        finish(&mut old);
        let before = turn(&old);
        tell(&mut fresh, "Coast");
        finish(&mut fresh);
        assert_ne!(before, turn(&fresh), "the ruin has to turn");
        tell(&mut old, "Coast");
        old.prepare(d, q);
        assert_eq!(turn(&old), turn(&fresh));
    }

    /// The shore runs on over the hexes, in shallows and boulders, and leaves open water only round the middle of a sea hex. The boats
    /// and nets of a fishing place and the pens of a fish farm turn, or move a little, to where none of them lies in it.
    #[test]
    fn no_net_lies_in_the_shallows() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let size = shoreline::tests::HEXES;
        let [w, h] = size;
        let mut layouts = BTreeSet::new();
        let (mut sides, mut moved) = (BTreeSet::new(), 0);
        for (round, dry) in [0.3, 0.5, 0.9, 0.7, 0.85].into_iter().enumerate() {
            let land = |c: i32, r: i32| crate::noise::rnd(c as i64, r as i64, round as i64) < dry;
            let is_land = |i: i32| land(i % w, i / w);
            let (page, texels) = shoreline::tests::told(land);
            let texels = texels.map(|n| n as u32);
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            board
                .install_pack(d, q, "works", &pack::files("works"), &|_, _, _| Ok(()))
                .unwrap();
            let tile = |i| (if is_land(i) { "Plains" } else { "Coast" }, true, 0);
            let tiles: Vec<_> = (0..w * h).map(tile).collect();
            let sight = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": size, "tiles": tiles, "wonders": []});
            board.update(d, &sight.to_string()).unwrap();
            let place = [0, 0, texels[0], texels[1]];
            board
                .update_shores(d, q, texels, place, &page.concat())
                .unwrap();
            for upgraded in [false, true] {
                let nets = (0..w * h).filter(|&i| !is_land(i));
                let nets: Vec<_> = nets
                    .map(|t| serde_json::json!({"tile": t, "kind": "FishingBoats", "upgraded": upgraded, "pillaged": false}))
                    .collect();
                board
                    .update_improvements(&serde_json::json!([0, nets]).to_string())
                    .unwrap();
                board.prepare(d, q);
                assert_eq!(board.works.len(), nets.len());
                let feet = board.feet.as_ref().unwrap();
                for (&t, work) in &board.works {
                    if upgraded {
                        layouts.insert(work.model);
                        let preferred = works::pens(t, w as u32);
                        assert!(
                            work.model == preferred
                                || matches!(work.model, "aquaculture" | "fish-inlet")
                        );
                        for other in (0..6).filter_map(|e| board.beside(t, e)) {
                            if board
                                .works
                                .get(&other)
                                .is_some_and(|n| n.model == work.model)
                            {
                                assert!(matches!(work.model, "aquaculture" | "fish-inlet"));
                                assert!(
                                    preferred != work.model
                                        || works::pens(other, w as u32) != work.model
                                );
                            }
                        }
                    }
                    let [x, y] = geom::center(t as i32 % w, t as i32 / w);
                    let off = (feet.turned(work.placed()))
                        .map(|[a, b]| -board.land.inland(x + a, y + b))
                        .fold(f32::MAX, f32::min);
                    println!("{} at {t} of {round}: {off:.1}", work.model);
                    assert!(off > 2.5, "{} at {t} of {round}: {off}", work.model);
                    // Nor where a ship on the hex stands.
                    let ship = feet.distance(work.placed(), [0.; 2]);
                    assert!(ship > 10., "{} at {t} of {round}: {ship}", work.model);
                    moved += usize::from(work.over != [0.; 2]);
                    sides.insert((0..6).fold(0u8, |sum, e| {
                        let next = crate::noise::neighbor_index(t as usize, e, w, h);
                        sum | u8::from(next.is_some_and(|n| is_land(n as i32))) << e
                    }));
                }
            }
        }
        assert_eq!(
            layouts,
            BTreeSet::from(["aquaculture", "fish-inlet", "fish-jetty", "fish-floats"])
        );
        // Land on nearly every choice of its six sides.
        assert!(sides.len() > 50, "{}", sides.len());
        assert!(moved > 0, "no strait here is too narrow to turn in");
    }

    /// No tree hides a ruin in the normal view, and its hex still shows that it is a wood, also with open land all round.
    /// The wood is the same for a ruin in sight and one the seat only remembers. Once the ruin is gone it closes again.
    #[test]
    fn a_wood_stands_close_about_a_ruin_and_never_hides_it() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [i32; 2] = [8, 7];
        const RUIN: i32 = 3 * SIZE[0] + 3;
        let [x, y] = geom::center(RUIN % SIZE[0], RUIN / SIZE[0]);
        // How many of these trees hide some of the ground the ruin covers, seen from the south.
        let hiding = |wood: &[Growth], board: &Board| {
            let (work, feet) = (board.works[&(RUIN as u32)], board.feet.as_ref().unwrap());
            let covers: Vec<_> = feet.turned(work.placed()).collect();
            let hides = |t: &Tree| {
                let high = scatter::HIGH[t.model as usize] * t.scale;
                covers.iter().any(|[a, b]| {
                    let before = t.at[1] - y - b;
                    (t.at[0] - x - a).abs() < 1.5 && (0. ..scatter::NORMAL * high).contains(&before)
                })
            };
            let trees = wood.iter().flat_map(|g| &g.trees);
            trees.filter(|(_, t)| hides(t)).count()
        };
        let files = pack::files("works");
        for round in ["Forest", "Grassland"] {
            let mut stood = Vec::new();
            for live in [true, false] {
                let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
                board
                    .install_pack(d, q, "works", &files, &|_, _, _| Ok(()))
                    .unwrap();
                let land = |i: i32| (if i == RUIN { "Forest" } else { round }, live, 0);
                let tiles: Vec<_> = (0..SIZE[0] * SIZE[1]).map(land).collect();
                let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
                board.update(d, &land.to_string()).unwrap();
                board.prepare(d, q);
                let wood = board.growth.clone();
                let ruin = serde_json::json!([0, [{"tile": RUIN, "kind": "Ruin"}]]);
                board.update_sites(&ruin.to_string()).unwrap();
                board.prepare(d, q);
                assert!(hiding(&wood, &board) > 0, "no wood here to open");
                assert_eq!(hiding(&board.growth, &board), 0);
                let own = |wood: &[Growth]| wood[RUIN as usize].trees.len();
                let (left, all) = (own(&board.growth), own(&wood));
                assert!(left * 4 >= all, "{left} trees of {all} are left");
                stood.push(board.growth.clone());
                board.update_sites("[0, []]").unwrap();
                board.prepare(d, q);
                assert_eq!(board.growth, wood);
            }
            assert_eq!(stood[0], stood[1], "the wood tells what is in sight");
        }
    }

    /// A road that turns a ruin moves the clearing before it, on the next hexes too, and so do models that come after the land:
    /// the wood is the one a fresh board plants.
    #[test]
    fn the_wood_follows_a_ruin_that_turns() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        const SIZE: [i32; 2] = [8, 7];
        const RUIN: usize = 27;
        let files = pack::files("works");
        let start = |late: bool| {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            let install = |board: &mut Board| {
                board
                    .install_pack(d, q, "works", &files, &|_, _, _| Ok(()))
                    .unwrap();
            };
            if !late {
                install(&mut board);
            }
            let tiles = vec![("Forest", true, 0); 56];
            let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            board.update(d, &land.to_string()).unwrap();
            let ruin = serde_json::json!([0, [{"tile": RUIN, "kind": "Ruin"}]]);
            board.update_sites(&ruin.to_string()).unwrap();
            if late {
                board.prepare(d, q);
                install(&mut board);
            }
            board
        };
        let road = |board: &mut Board, edges: u8| {
            let mut roads = [0u8; 56];
            roads[RUIN] = edges;
            board.update_roads(&roads).unwrap();
            board.prepare(d, q);
            (board.works[&(RUIN as u32)].turn, board.growth.clone())
        };
        let mut old = start(true);
        let mut turns = BTreeSet::new();
        for edges in [0, 0b010000, 0b110000, 0b111000, 0b100001] {
            let (turn, wood) = road(&mut old, edges);
            assert!(wood == road(&mut start(false), edges).1, "{edges:06b}");
            turns.insert(turn.to_bits());
        }
        assert!(
            turns.len() > 1,
            "the ruin has to turn for this to show anything"
        );
    }

    /// The last game's works face the way its own rivers had them. The next game's first frame may come before its rivers.
    #[test]
    fn another_map_sets_out_its_own_works() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let files = pack::files("works");
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let start = || {
            let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
            board
                .install_pack(d, q, "works", &files, &|_, _, _| Ok(()))
                .unwrap();
            board
        };
        let send = |board: &mut Board, seat: u32, rivers: bool| {
            let land = serde_json::json!({"format": packets::FORMAT, "seat": seat, "size": [6, 5], "tiles": vec![("Plains", true, 0); 30]});
            board.update(d, &land.to_string()).unwrap();
            if rivers {
                let texel = |k: u32| match k % 203 % 16 < 2 {
                    true => [255u8, 140, 0, 58],
                    false => [255, 0, 0, 0],
                };
                let texels: Vec<u8> = (0..203 * 144).flat_map(texel).collect();
                board
                    .update_shores(d, q, [203, 144], [0, 0, 203, 144], &texels)
                    .unwrap();
            }
            let mines: Vec<_> = (0..30)
                .map(|t| serde_json::json!({"tile": t, "kind": "Mine", "upgraded": false, "pillaged": false}))
                .collect();
            board
                .update_improvements(&serde_json::json!([seat, mines]).to_string())
                .unwrap();
            board.prepare(d, q);
            board.works.clone()
        };
        let mut board = start();
        let first = send(&mut board, 0, true);
        let fresh = send(&mut start(), 1, false);
        assert_eq!(first.len(), 30);
        assert_ne!(first, fresh, "the rivers turn nothing here");
        assert_eq!(send(&mut board, 1, false), fresh);
    }

    #[test]
    fn a_tree_stays_off_the_ring_as_the_camera_pans() {
        let ring = |radius| rings::Ring {
            at: [0., 0.],
            radius,
            floor: 0.,
            color: [255; 4],
        };
        // A low oak just in front of a Horseman on a saltpetre works.
        for aim in [[0., 0.], [250., -180.]] {
            let view = View::new(aim, 1.25, 50., 0., [720., 300.]).unwrap();
            let hides = |radius, y| tree_over_ring(&[ring(radius)], [3.72, y], &view, 4.73, 6.85);
            assert!(hides(15.624, 21.37));
            assert!(!hides(15.624, -21.37));
            assert!(!hides(15.624, 30.));
            assert!(hides(24., 30.));
        }
    }

    #[test]
    fn covered_by_stand_matches_strict_hypot_at_unit_boundary() {
        // Exact boundary case: hypot == 10.836 + 1.5 == 12.336_f32 (squared comparison would falsely cover).
        let tuft = [1228.307_f32, 56.781567_f32];
        let stand = scatter::Stand {
            at: [1240.3253_f32, 54.0_f32],
            base: 10.836_f32,
            high: 20.,
        };
        assert_eq!(
            (stand.at[0] - tuft[0]).hypot(stand.at[1] - tuft[1]),
            stand.base + 1.5
        );
        assert!(!covered_by_stand(&[stand], tuft, 1.5));
        let closer = scatter::Stand {
            at: [1240.3252_f32, 54.0_f32],
            ..stand
        };
        assert!(covered_by_stand(&[closer], tuft, 1.5));
    }

    #[test]
    fn squad_formations_and_hp_attrition_rules() {
        // Off: every unit stays single-figure.
        for piece in cast::PIECES {
            assert_eq!(
                squad_formation(piece, UnitKind::Spearman, false),
                SquadFormation::SINGLE,
                "squads off must leave {piece} as single"
            );
        }
        // On: foot combat = 4 figures (0.65x), Scout = 3 figures (0.67x, wide spacing), Cavalry = 3 riders (0.65x).
        for foot in [
            "foot",
            "barbarian-spearman",
            "spartan-hoplite",
            "legionary",
            "pikeman",
            "archer",
            "crossbowman",
            "musketman",
            "rifleman",
            "infantry",
        ] {
            let f = squad_formation(foot, UnitKind::Spearman, true);
            assert_eq!(f.slots.len(), 4, "{foot}");
            assert_eq!(f.figure_scale, 0.65, "{foot}");
        }
        let scout = squad_formation("scout", UnitKind::Scout, true);
        assert_eq!(scout.slots.len(), 3);
        assert_eq!(scout.figure_scale, 0.67);
        // Pairwise spacing between scouts after worst-case jitter keeps wide capes separated.
        for i in 0..scout.slots.len() {
            for j in (i + 1)..scout.slots.len() {
                let d = (scout.slots[i][0] - scout.slots[j][0])
                    .hypot(scout.slots[i][1] - scout.slots[j][1]);
                assert!(d - 2. * scout.pos_jitter > 12., "scout spacing {d}");
            }
        }
        // Heir to the Throne uses the scout piece but remains a single royal figure.
        assert_eq!(
            squad_formation("scout", UnitKind::HeirToTheThrone, true),
            SquadFormation::SINGLE
        );
        for cav in [
            "horseman",
            "cataphract",
            "rider",
            "cuirassier",
            "cavalry",
            "keshig",
        ] {
            let f = squad_formation(cav, UnitKind::Horseman, true);
            assert_eq!(f.slots.len(), 3, "{cav}");
            assert_eq!(f.figure_scale, 0.65, "{cav}");
        }
        // Settler, Elephant, Chariot, Siege/Artillery, Tanks/Vehicles, Drones, Aircraft, Ships stay single.
        for single in [
            "settler",
            "elephant",
            "chariot",
            "gun",
            "howitzer",
            "artillery",
            "rockets",
            "landship",
            "tank",
            "panzer",
            "main-battle-tank",
            "autonomous-armour",
            "carrier",
            "walker",
            "drones",
            "biplane",
            "fighter",
            "bomber",
            "jet-fighter",
            "jet-bomber",
            "stealth-fighter",
            "stealth-bomber",
            "ship",
            "hoy",
            "landing-craft",
        ] {
            assert_eq!(
                squad_formation(single, UnitKind::Tank, true),
                SquadFormation::SINGLE,
                "{single} must stay single-figure"
            );
        }
        // 4-figure attrition: 4 -> 3 -> 2 -> 1 at 75 / 50 / 25% HP.
        assert_eq!(squad_alive(4, 100), 4);
        assert_eq!(squad_alive(4, 75), 4);
        assert_eq!(squad_alive(4, 74), 3);
        assert_eq!(squad_alive(4, 50), 3);
        assert_eq!(squad_alive(4, 49), 2);
        assert_eq!(squad_alive(4, 25), 2);
        assert_eq!(squad_alive(4, 24), 1);
        assert_eq!(squad_alive(4, 0), 1);
        // 3-figure attrition (Scout & Cavalry): 3 -> 2 -> 1 at 67 / 34% HP.
        assert_eq!(squad_alive(3, 100), 3);
        assert_eq!(squad_alive(3, 67), 3);
        assert_eq!(squad_alive(3, 66), 2);
        assert_eq!(squad_alive(3, 34), 2);
        assert_eq!(squad_alive(3, 33), 1);
        assert_eq!(squad_alive(3, 0), 1);
        // Single-figure stays 1 at all HP.
        assert_eq!(squad_alive(1, 100), 1);
        assert_eq!(squad_alive(1, 1), 1);
        // Subtle squad ring clearing uses abs(radius), while AO discs do not trigger clearing.
        let view = View::new([0., 0.], 1.25, 50., 0., [720., 300.]).unwrap();
        let subtle = rings::Ring {
            at: [0., 0.],
            radius: -15.624,
            floor: 0.,
            color: [255; 4],
        };
        let ao = rings::Ring {
            at: [0., 0.],
            radius: -rings::AO_OFFSET - 4.4,
            floor: 0.,
            color: [0, 0, 0, 255],
        };
        assert!(tree_over_ring(&[subtle], [3.72, 21.37], &view, 4.73, 6.85));
        assert!(!tree_over_ring(&[ao], [3.72, 21.37], &view, 4.73, 6.85));
    }

    #[test]
    fn unit_squads_toggle_instances_rings_and_idle_cadence() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        assert!(!board.unit_squads());
        let screen = d
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 128,
                    height: 128,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        for name in [
            "unit-foot",
            "unit-scout",
            "unit-horseman",
            "unit-settler",
            "unit-tank",
        ] {
            board
                .install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))
                .unwrap();
        }
        let land = serde_json::json!({
            "format": packets::FORMAT, "seat": 0, "size": [8, 8],
            "tiles": vec![("Plains", true, 0); 64], "wonders": []
        });
        board.update(d, &land.to_string()).unwrap();
        let [x, y] = geom::center(2, 4);
        let instances = |b: &Board| -> usize {
            let strokes = b.crowds[0].strokes();
            assert_eq!(strokes.len(), 1, "squad must share one LOD draw call");
            let tris_per_figure = strokes[0].1.len() / 3;
            let [draws, total_tris] = b.crowds[0].work();
            assert_eq!(draws, 1);
            assert_eq!(total_tris % tris_per_figure, 0);
            total_tris / tris_per_figure
        };
        let draw = |board: &mut Board, kind: &str, hp: Option<u8>, zoom: f32| {
            let mut unit = serde_json::json!({"id": 1, "kind": kind, "color": [20, 80, 100, 255]});
            if let Some(hp) = hp {
                unit["hp"] = serde_json::json!(hp);
            }
            board
                .update_units(&serde_json::json!([0, [unit]]).to_string())
                .unwrap();
            board.pose_units(&[
                0., 34., x, y, 0., 0., 0., 0., 0., 0., 0., x, y, x, y, 0., 0.,
            ]);
            board.set_view([x, y], zoom, 90., 0., [128., 128.]).unwrap();
            board.draw(d, q, &screen, [128, 128], 1.);
            let count = instances(board);
            let rings = board.rings.list.clone();
            (count, board.ambient(), rings)
        };

        // Squads OFF (default): Spearman is 1 figure, 4 Hz idle, 1 positive legacy ring, 0 AO discs.
        let (count, ambient, rings) = draw(&mut board, "Spearman", None, 1.25);
        assert_eq!((count, ambient, rings.len()), (1, 4, 1));
        assert!(rings[0].radius > 0.);

        // Squads ON: Spearman with omitted hp defaults to 100% -> 4 figures, 20 Hz on High near zoom,
        // 1 subtle outer ring (negative) + 4 per-soldier AO discs (<= -AO_OFFSET).
        board.set_unit_squads(true);
        assert!(board.unit_squads());
        let (count, ambient, rings) = draw(&mut board, "Spearman", None, 1.25);
        assert_eq!((count, ambient, rings.len()), (4, 20, 5));
        assert!(rings[0].radius < 0. && rings[0].radius > -rings::AO_OFFSET);
        assert!(rings[1..].iter().all(|r| r.radius <= -rings::AO_OFFSET));

        // 4 -> 3 -> 2 -> 1 HP attrition.
        assert_eq!(draw(&mut board, "Spearman", Some(60), 1.25).0, 3);
        assert_eq!(draw(&mut board, "Spearman", Some(40), 1.25).0, 2);
        assert_eq!(draw(&mut board, "Spearman", Some(15), 1.25).0, 1);

        // Scout (3 figures) and Horseman (3 riders) with 3 -> 2 -> 1 HP attrition.
        assert_eq!(draw(&mut board, "Scout", Some(100), 1.25).0, 3);
        assert_eq!(draw(&mut board, "Scout", Some(50), 1.25).0, 2);
        assert_eq!(draw(&mut board, "Horseman", Some(100), 1.25).0, 3);
        assert_eq!(draw(&mut board, "Horseman", Some(20), 1.25).0, 1);

        // Settler and Tank stay 1 figure with normal positive ring and 0 AO discs.
        for single in ["Settler", "Tank"] {
            let (count, _, rings) = draw(&mut board, single, Some(100), 1.25);
            assert_eq!((count, rings.len()), (1, 1), "{single}");
            assert!(rings[0].radius > 0., "{single} keeps normal ring");
        }

        // Far zoom (< 1.0) or Low quality drops squad idle cadence back to 4 Hz to save battery.
        assert_eq!(draw(&mut board, "Spearman", Some(100), 0.75).1, 4);
        board.set_low_quality(d, true);
        assert_eq!(draw(&mut board, "Spearman", Some(100), 1.25).1, 4);
        board.set_low_quality(d, false);
        assert_eq!(draw(&mut board, "Spearman", Some(100), 1.25).1, 20);

        // Toggling squads back OFF restores single-figure + 4 Hz + legacy ring immediately.
        board.set_unit_squads(false);
        let (count, ambient, rings) = draw(&mut board, "Spearman", Some(100), 1.25);
        assert_eq!((count, ambient, rings.len()), (1, 4, 1));
        assert!(rings[0].radius > 0.);

        // Close-up pack requests scale with figure_scale so 0.65x squad Spearmen don't trigger
        // close-up meshes prematurely at tactical zoom while single figures at the same zoom do.
        let screen_hd = d
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 1440,
                    height: 900,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let draw_close = |board: &mut Board, kind: &str, zoom: f32| {
            let unit = serde_json::json!({"id": 1, "kind": kind, "color": [20, 80, 100, 255]});
            board
                .update_units(&serde_json::json!([0, [unit]]).to_string())
                .unwrap();
            board.pose_units(&[
                0., 34., x, y, 0., 0., 0., 0., 0., 0., 0., x, y, x, y, 0., 0.,
            ]);
            board
                .set_view([x, y], zoom, 50., 0., [1440., 900.])
                .unwrap();
            board.draw(d, q, &screen_hd, [1440, 900], 1.);
        };
        draw_close(&mut board, "Spearman", 3.6);
        assert!(
            board.packs_close().iter().any(|p| p == "unit-foot-close"),
            "single Spearman at zoom 3.6 asks for close-up"
        );
        board.set_unit_squads(true);
        draw_close(&mut board, "Spearman", 3.6);
        assert!(
            !board.packs_close().iter().any(|p| p == "unit-foot-close"),
            "0.65x squad Spearman at zoom 3.6 waits for closer zoom before asking for close-up"
        );
        draw_close(&mut board, "Spearman", 4.8);
        assert!(
            board.packs_close().iter().any(|p| p == "unit-foot-close"),
            "0.65x squad Spearman asks for close-up once zoomed to 4.8"
        );
        draw_close(&mut board, "Settler", 3.6);
        assert!(
            board
                .packs_close()
                .iter()
                .any(|p| p == "unit-settler-close"),
            "single-figure Settler keeps its close-up threshold when squads are on"
        );
    }

    #[test]
    fn take_page_leaves_marks_reusable_by_install_page() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return eprintln!("skipped: no graphics here");
        };
        let (d, q) = &pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let zero = vec![0u8; 64 * 64 * 4];
        let write = |to: wgpu::TexelCopyTextureInfo| {
            q.write_texture(
                to,
                &zero,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(64 * 4),
                    rows_per_image: Some(64),
                },
                wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
            );
        };
        board.begin_page(d, [64, 64]).unwrap();
        board.page_part([0, 0], [64, 64], write).unwrap();
        board.take_page(d, q, [0., 0., 128., 128.]).unwrap();
        assert!(board.marks_uploaded);
        board.ground.bind(d);
        assert!(board.ground.groups.is_some());
        board
            .install_page(d, q, [64, 64], [0., 0.], [128., 128.], write)
            .unwrap();
        assert!(
            board.ground.groups.is_some(),
            "same-size install_page after take_page must reuse marks, lines, and bind groups"
        );
        // Positive control: keeping the page marks it shared, forcing reallocation on the next install_page.
        board.keep_page(0);
        board
            .install_page(d, q, [64, 64], [0., 0.], [128., 128.], write)
            .unwrap();
        assert!(
            board.ground.groups.is_none(),
            "kept page must stay untouched and trigger reallocation on install_page"
        );
        // Taking marks_uploaded unconditionally clears it even when took_in is also true.
        board.took_in = true;
        board.marks_uploaded = true;
        let screen = d
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        board.set_view([0., 0.], 1.25, 50., 0., [64., 64.]).unwrap();
        board.draw(d, q, &screen, [64, 64], 1.);
        assert!(!board.marks_uploaded);
    }
}
