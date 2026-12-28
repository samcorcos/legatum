//! The turn's fighting as a timeline: the viewer's own events in, what is where at time `t` out. A port of
//! `app/src/map/combatFx.ts` (parity: `app/src/combatFx.wasm.test.ts`). `crates/render`'s `effects` draws it.
//!
//! The plan is built once per resolved turn, only from the events the viewer was sent, so nothing hidden is ever
//! shown. Every frame is then a pure function of the milliseconds since the turn's first frame: first the ranged
//! phase (every shot, staggered), then the movement rounds with each clash on the step where it happened, losses and
//! captures. With `queue`, the viewer's own team's fights play one engagement at a time after everything else.
//!
//! Positions are world px (`HEX_SIZE` from a hex's centre to its corner), times are ms.

mod air;
mod cues;
mod plan;
mod queue;

pub use air::{
    AirPose, FIGHTER_CLIMB_MS, INTERCEPT_BURSTS, INTERCEPT_FALL_MS, INTERCEPT_LABEL_MS,
    intercept_end, intercept_impacts, intercept_poses,
};
pub use cues::{
    CUE_DRIFT, CUE_FADE_MS, CUE_HOLD_MS, CUE_LEAVE_FADE_MS, CUE_MIN_MS, Cue, Tone, battle_cues,
    cues_at,
};
pub use queue::{Beat, Queue};

use std::collections::{BTreeMap, HashMap};

use legatum_core::Event;
use legatum_core::events::Attacker;
use legatum_core::hex::Hex;
use legatum_core::types::{CityId, PlayerId, UnitId, UnitKind};
use legatum_core::view::PlayerView;
use serde::{Deserialize, Serialize};

/// The world size of a hex's radius (`HEX_SIZE` in `app/src/map/grid.ts`).
pub const HEX_SIZE: f64 = 36.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub const fn new(x: f64, y: f64) -> Pt {
        Pt { x, y }
    }

    fn dist(self, o: Pt) -> f64 {
        (o.x - self.x).hypot(o.y - self.y)
    }

    fn lerp(self, o: Pt, k: f64) -> Pt {
        Pt::new(self.x + (o.x - self.x) * k, self.y + (o.y - self.y) * k)
    }
}

/// A hex's centre (`hexToPixel`).
pub fn world(h: Hex) -> Pt {
    Pt::new(
        HEX_SIZE * 3f64.sqrt() * (h.q as f64 + h.r as f64 / 2.0),
        HEX_SIZE * 1.5 * h.r as f64,
    )
}

/// What flies: by the shooter's kind and era (a city's walls by its owner's era).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ShotKind {
    Arrows,
    Bolts,
    Shot,
    Stone,
    Ball,
    Shell,
    Rocket,
    Drone,
    Bombs,
}

impl ShotKind {
    /// `FLIGHT_MS`.
    pub fn flight_ms(self) -> f64 {
        match self {
            ShotKind::Arrows => 680.0,
            ShotKind::Bolts => 440.0,
            ShotKind::Shot => 170.0,
            ShotKind::Stone => 920.0,
            ShotKind::Ball => 540.0,
            ShotKind::Shell | ShotKind::Rocket => 700.0,
            ShotKind::Drone => 560.0,
            ShotKind::Bombs => 760.0,
        }
    }

    /// Peak height of the arc as a share of the distance flown (`ARC`).
    pub fn arc(self) -> f64 {
        match self {
            ShotKind::Arrows => 0.34,
            ShotKind::Bolts => 0.12,
            ShotKind::Shot => 0.02,
            ShotKind::Stone => 0.48,
            ShotKind::Ball => 0.17,
            ShotKind::Shell | ShotKind::Rocket => 0.4,
            ShotKind::Drone => 0.06,
            ShotKind::Bombs => 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shot {
    pub kind: ShotKind,
    /// The shooter (a city's wall facing the target) and the target.
    pub from: Pt,
    pub to: Pt,
    pub launch: f64,
    pub flight: f64,
    /// It did damage; a miss still lands.
    pub hit: bool,
    /// Fired by a city's walls.
    pub city: bool,
    pub at_city: bool,
    /// The defending unit, which flinches, and the firing unit, which recoils.
    pub target: Option<UnitId>,
    pub shooter: Option<UnitId>,
    /// An air strike's aircraft.
    pub craft: Option<UnitKind>,
    pub seed: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Clash {
    pub attacker: Option<UnitId>,
    pub defender: Option<UnitId>,
    pub from: Pt,
    pub to: Pt,
    /// The moment of contact.
    pub t: f64,
    /// The attacker lunges and falls back (it did not step in this round); otherwise its own step is the charge.
    pub lunge: bool,
    pub mounted: bool,
    /// Gunpowder era or later: muskets and rifles fire as the lines close.
    pub guns: bool,
    /// Cartridge rifles (the Industrial era or later): a gunshot, where a musket has its own sound.
    pub rifles: bool,
    /// Tanks and autonomous armour: heard as a tank gun, never as small arms or hooves.
    pub armour: bool,
    pub at_city: bool,
    pub hit: bool,
    pub seed: i64,
    pub step_ms: f64,
}

/// A unit destroyed this turn, as it is drawn until it falls.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fallen {
    pub id: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub pos: Hex,
    pub military: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Death {
    pub unit: Fallen,
    pub t: f64,
    pub seed: i64,
}

/// An air strike met in the air: the striker flies in, the defender's Fighter (or its city's Air Defence) opens fire,
/// and whichever is shot down falls trailing smoke; a striker that survives turns back.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Intercept {
    pub striker: UnitKind,
    /// None for a city's Air Defence (guns from the ground).
    pub fighter: Option<UnitKind>,
    pub striker_from: Pt,
    pub base: Pt,
    pub meet: Pt,
    pub meet_hex: Hex,
    /// The striker comes into view, the two meet, and the exchange is over.
    pub t0: f64,
    pub t_meet: f64,
    pub t_out: f64,
    pub striker_hit: bool,
    pub fighter_hit: bool,
    pub dogfight: bool,
    pub striker_down: bool,
    pub fighter_down: bool,
    pub striker_mine: bool,
    pub fighter_mine: bool,
    pub seed: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Capture {
    pub city: CityId,
    pub at: Pt,
    pub t: f64,
    /// Who took (or razed) it.
    pub owner: PlayerId,
    pub razed: bool,
    pub ordered_raze: bool,
}

/// Barbarians loot a city: Gold carried from it out to the raider.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loot {
    pub city: CityId,
    pub at: Pt,
    pub to: Pt,
    pub t: f64,
    pub gold: i32,
    pub seed: i64,
}

/// The impact that broke a city's Walls.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Breach {
    pub city: CityId,
    pub at: Pt,
    pub t: f64,
}

/// One continuous glide along a path: a unit's steps in consecutive rounds run together as one smooth move.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub t0: f64,
    pub t1: f64,
    pub path: Vec<Pt>,
}

impl Step {
    fn from(&self) -> Pt {
        self.path[0]
    }

    fn to(&self) -> Pt {
        self.path[self.path.len() - 1]
    }
}

/// Whose bar drains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HpKey {
    Unit(UnitId),
    City(CityId),
    Walls(CityId),
}

/// A bar over the playback: its value before the turn, then each blow's result as it lands.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HpTrack {
    pub start: i32,
    pub blows: Vec<(f64, i32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatPlan {
    /// When the movement rounds start (the ranged phase is over).
    pub volley: f64,
    pub step_ms: f64,
    /// When nothing of it is on screen any more.
    pub total: f64,
    pub shots: Vec<Shot>,
    pub clashes: Vec<Clash>,
    pub deaths: Vec<Death>,
    pub captures: Vec<Capture>,
    pub loots: Vec<Loot>,
    pub intercepts: Vec<Intercept>,
    pub breaches: Vec<Breach>,
    /// The full bar of each city whose Walls were hit in sight.
    pub wall_max: BTreeMap<CityId, i32>,
    /// Every moving unit's glides (a unit destroyed this turn too).
    pub moves: BTreeMap<UnitId, Vec<Step>>,
    /// Per hex: when its first blow lands, so its damage cue appears then.
    pub cue_delay: BTreeMap<Hex, f64>,
    pub hp: BTreeMap<HpKey, HpTrack>,
    /// The viewer's team's engagements, one after another; None when everything plays at once.
    pub queue: Option<Box<Queue>>,
}

/// How long a fallen unit takes to go, and the longest after-effect (a capture).
pub const DEATH_MS: f64 = 700.0;
pub const CAPTURE_MS: f64 = 1300.0;
/// How long the looted Gold takes to reach the raider.
pub const LOOT_MS: f64 = 1500.0;
/// How long a bar takes to drain after a blow.
pub const HP_DRAIN_MS: f64 = 380.0;

/// Deterministic noise in [0, 1) for (`seed`, `i`).
pub fn rnd(seed: i64, i: i64) -> f64 {
    let x = seed
        .wrapping_mul(374_761_393)
        .wrapping_add(i.wrapping_mul(668_265_263)) as i32 as u32;
    let mut x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
    x ^= x >> 16;
    x as f64 / 4_294_967_296.0
}

/// The turn's combat as a plan, from the viewer's events; None when nothing was fought. `before` is the viewer's view
/// from before the turn (for shooters and units that died), `after` the new one. With `queue`, the fights of the
/// viewer's team play one engagement at a time after the rest.
pub fn build_combat_plan(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
    queue: bool,
) -> Option<CombatPlan> {
    if !events.iter().any(plan::fought) {
        return None;
    }
    queue
        .then(|| queue::queued_plan(events, before, after))
        .flatten()
        .or_else(|| {
            Some(plan::plan_for(
                &events.iter().collect::<Vec<_>>(),
                before,
                after,
            ))
        })
}

/// The events of a turn report (`events_by_player`) that can be shown: a move with one end out of sight has no other end
/// in the report, and is left out, as the web leaves it out.
pub fn seen_events(report: &serde_json::Value) -> Vec<Event> {
    report
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Event::deserialize(e).ok())
        .collect()
}

/// `attackerUnit`.
fn attacker_unit(a: &Attacker) -> Option<UnitId> {
    a.unit()
}

fn clamp01(k: f64) -> f64 {
    k.clamp(0.0, 1.0)
}

fn ease_in_out(k: f64) -> f64 {
    if k < 0.5 {
        2.0 * k * k
    } else {
        1.0 - (-2.0 * k + 2.0).powi(2) / 2.0
    }
}

/// A glide's progress at `k` in [0, 1]: eased over its first and last half-hex, an even pace in between.
pub fn glide_ease(k: f64, hexes: usize) -> f64 {
    let e = (0.5 / hexes.max(1) as f64).min(0.5);
    if k <= 0.0 {
        return 0.0;
    }
    if k >= 1.0 {
        return 1.0;
    }
    let v = 1.0 / (1.0 - e);
    if k < e {
        return v * k * k / (2.0 * e);
    }
    if k > 1.0 - e {
        let r = 1.0 - k;
        return 1.0 - v * r * r / (2.0 * e);
    }
    v * (k - e / 2.0)
}

/// A point `k` (0..1) of the way along a path, by length.
fn along(path: &[Pt], k: f64) -> Pt {
    let total: f64 = path.windows(2).map(|w| w[0].dist(w[1])).sum();
    let mut d = k * total;
    for (i, w) in path.windows(2).enumerate() {
        let seg = w[0].dist(w[1]);
        if d <= seg || i + 2 == path.len() {
            let f = if seg > 0.0 { (d / seg).min(1.0) } else { 1.0 };
            return w[0].lerp(w[1], f);
        }
        d -= seg;
    }
    path[path.len() - 1]
}

/// Where a planned unit stands at `t`: before its first glide, between glides, on one, or after its last.
pub fn step_pos(steps: &[Step], t: f64) -> Pt {
    for s in steps {
        if t <= s.t0 {
            return s.from();
        }
        if t <= s.t1 {
            return along(
                &s.path,
                glide_ease((t - s.t0) / (s.t1 - s.t0), s.path.len() - 1),
            );
        }
    }
    steps[steps.len() - 1].to()
}

/// A fallen unit as drawn: it topples (`tilt`, radians, about its base), sinks and fades.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ghost {
    pub unit: Fallen,
    pub x: f64,
    pub y: f64,
    pub alpha: f64,
    pub sink: f64,
    pub tilt: f64,
}

/// Every unit the plan moves, shakes or fells, at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxUnits {
    /// World positions of every unit the plan moves.
    pub pos: HashMap<UnitId, Pt>,
    /// World offsets: lunges, recoils and flinches.
    pub shift: HashMap<UnitId, Pt>,
    /// Units destroyed this turn, still standing (or falling).
    pub ghosts: Vec<Ghost>,
}

/// The lunge's offset toward the target, as a share of the way: out fast, a beat at contact, back slower.
pub fn lunge_amount(dt: f64, step_ms: f64, mounted: bool) -> f64 {
    let (out, back) = (step_ms * 0.42, step_ms * 0.9);
    let reach = if mounted { 0.5 } else { 0.4 };
    if dt < -out || dt > back {
        return 0.0;
    }
    if dt < 0.0 {
        let k = 1.0 + dt / out;
        return reach * k * k;
    }
    reach * (1.0 - ease_in_out(dt / back))
}

/// A struck unit's flinch: a short damped shake away from the blow.
fn flinch(dt: f64) -> f64 {
    if !(0.0..=260.0).contains(&dt) {
        return 0.0;
    }
    let k = dt / 260.0;
    (k * std::f64::consts::PI * 5.0).sin() * (1.0 - k) * 2.6
}

/// How far a shooter kicks back (share of a hex) `dt` ms after it fires: guns hard, bows barely.
fn recoil(dt: f64, kind: ShotKind) -> f64 {
    let amount = match kind {
        ShotKind::Ball | ShotKind::Shell | ShotKind::Rocket => 0.13,
        ShotKind::Shot | ShotKind::Stone => 0.07,
        _ => 0.035,
    };
    if !(0.0..=420.0).contains(&dt) {
        0.0
    } else if dt < 50.0 {
        amount * (dt / 50.0)
    } else {
        amount * (1.0 - ease_in_out((dt - 50.0) / 370.0))
    }
}

/// Unit positions, lunges, flinches and the fallen at `t` ms into the plan.
pub fn fx_units(plan: &CombatPlan, t: f64) -> FxUnits {
    let mut out = FxUnits {
        pos: plan
            .moves
            .iter()
            .map(|(&id, steps)| (id, step_pos(steps, t)))
            .collect(),
        ..FxUnits::default()
    };
    let mut add = |id: Option<UnitId>, dx: f64, dy: f64| {
        if let Some(id) = id
            && (dx != 0.0 || dy != 0.0)
        {
            let s = out.shift.entry(id).or_default();
            s.x += dx;
            s.y += dy;
        }
    };
    let span = |a: Pt, b: Pt| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let d = dx.hypot(dy);
        (dx, dy, if d == 0.0 { 1.0 } else { d })
    };
    for c in &plan.clashes {
        let (dx, dy, d) = span(c.from, c.to);
        if c.lunge {
            let k = lunge_amount(t - c.t, c.step_ms, c.mounted);
            add(c.attacker, dx * k, dy * k);
        }
        if c.hit {
            let f = flinch(t - c.t);
            add(c.defender, dx / d * f, dy / d * f);
        }
    }
    for s in &plan.shots {
        let (dx, dy, d) = span(s.from, s.to);
        if s.shooter.is_some() {
            let k = recoil(t - s.launch, s.kind) * HEX_SIZE;
            add(s.shooter, -dx / d * k, -dy / d * k);
        }
        if s.hit && s.target.is_some() {
            let f = flinch(t - s.launch - s.flight);
            add(s.target, dx / d * f, dy / d * f);
        }
    }
    for d in &plan.deaths {
        let k = (t - d.t) / DEATH_MS;
        if k >= 1.0 {
            continue;
        }
        let p = match plan.moves.get(&d.unit.id) {
            Some(steps) => step_pos(steps, t.min(d.t)),
            None => world(d.unit.pos),
        };
        let s = out.shift.get(&d.unit.id).copied().unwrap_or_default();
        let fall = clamp01(k);
        let side = if rnd(d.seed, 5) < 0.5 { -1.0 } else { 1.0 };
        out.ghosts.push(Ghost {
            unit: d.unit.clone(),
            x: p.x + s.x,
            y: p.y + s.y,
            alpha: 1.0 - (fall - 0.35).max(0.0) / 0.65,
            sink: fall * 5.0,
            tilt: side * 1.25 * ease_in_out((fall * 1.6).min(1.0)),
        });
    }
    out
}

/// Is anything of the plan still on screen at `t`?
pub fn fx_live(plan: &CombatPlan, t: f64) -> bool {
    t >= 0.0 && t < plan.total
}

/// Where a fallen unit was when its blow landed.
pub fn death_pos(plan: &CombatPlan, d: &Death) -> Pt {
    match plan.moves.get(&d.unit.id) {
        Some(steps) => step_pos(steps, d.t),
        None => world(d.unit.pos),
    }
}

/// A bar's value as it shows at `t`: each blow drains it over a short moment. None when the plan does not touch it.
pub fn hp_at(plan: &CombatPlan, key: HpKey, t: f64) -> Option<i32> {
    let track = plan.hp.get(&key)?;
    let mut v = track.start as f64;
    for &(at, hp) in &track.blows {
        if at > t {
            break;
        }
        let k = ((t - at) / HP_DRAIN_MS).min(1.0);
        v += (hp as f64 - v) * (1.0 - (1.0 - k) * (1.0 - k));
    }
    // JavaScript's Math.round.
    Some((v + 0.5).floor() as i32)
}

impl CombatPlan {
    /// The camera's place at `t`, when an engagement of the viewer's team is on stage: its number and its centre.
    pub fn beat(&self, t: f64) -> Option<(usize, Pt)> {
        let q = self.queue.as_deref().filter(|q| !q.skipped)?;
        let k = q.beat_at(t)?;
        Some((k, q.beats[k].center))
    }

    /// Skipped at `t`: every engagement not yet started starts now, all together. None when there is no queue to skip.
    pub fn skipped_at(&self, t: f64) -> Option<CombatPlan> {
        queue::skip_queue(self, t)
    }

    /// When the fight after this tile's takes the stage: its damage figure goes then (`cues_at`). None for the last
    /// fight and a tile outside the queue; once the queue is skipped, for every figure whose next fight had not taken the stage.
    pub fn cue_leave(&self, hex: Hex) -> Option<f64> {
        queue::cue_leave(self, hex)
    }

    /// When the queue is over (0 without one): what waits for the fights waits until then.
    pub fn queue_end(&self) -> f64 {
        self.queue.as_deref().map_or(0.0, |q| q.end)
    }

    /// When the camera may leave the fights: once the queue is over, or after a skip once the fights it started
    /// together have played.
    pub fn camera_free(&self) -> f64 {
        match self.queue.as_deref() {
            Some(q) if q.skipped => self.total,
            _ => self.queue_end(),
        }
    }
}

#[cfg(test)]
mod tests;
