//! Barbarians: Civ 6 style camps that raid the empires around them.
//!
//! # Representation
//!
//! Barbarian units are ordinary [`crate::state::Unit`]s owned by the reserved
//! [`PlayerId::BARBARIAN`], on the reserved [`TeamId::BARBARIAN`], which is at war with every
//! team (`GameState::teams_at_war`) and has no diplomatic relation. They are not in
//! `GameState::players`, so they never get VP, titles, a turn report, a brain, a diplomacy
//! row or a coalition, and they are never listed as an empire. Keeping them in
//! `GameState::units` lets movement, combat, civilian capture, sight and the fog-of-war views
//! handle them with no special cases; `GameState::player` returns a shared read-only record
//! (neutral India unit stats) for rules that read a unit owner's faction. The camps and raids
//! live here, in [`BarbarianState`], which is `None` when the game has barbarians off.
//!
//! # Rules (Civ 6, with sources in docs/sim-results/g10-barbarians.md)
//!
//! - **Camps** appear from turn [`FIRST_CAMP_TURN`] on unowned, passable land that
//!   no empire can see, at least [`CAMP_MIN_CITY_DISTANCE`] tiles from every city,
//!   [`CAMP_MIN_UNIT_DISTANCE`] from every empire's unit and [`CAMP_MIN_CAMP_DISTANCE`] from
//!   another camp. One appears every [`CAMP_INTERVAL`] turns, if a tile fits. There is no limit
//!   on their number.
//! - **Each camp** starts with a guard that never leaves and a scout. A slow timer replaces a
//!   lost guard or scout and adds one roaming raider. Roamers wander within [`ROAM_RADIUS`] of
//!   the camp but keep [`ROAM_CITY_DISTANCE`] from every city; only raids come close. Units
//!   of a cleared camp join the nearest camp with room.
//! - **Scouts** wander up to [`SCOUT_RANGE`] tiles from camp. A scout that sees a city turns
//!   for home; if it gets back alive the camp launches a raid on that city: [`RAID_SIZE`] units
//!   (melee, ranged, melee) muster at the camp, one per [`RAID_SPAWN_INTERVAL`] turns, and march on it.
//!   Killing the scout on its way home stops the raid, as in Civ 6. After a raid the camp
//!   waits [`RAID_COOLDOWN`] turns before its scout reports again (Civ 6's raid throttle).
//! - **Raiders** want Gold and want to live. Each turn a raider prices what it could take and
//!   takes the best prize worth more than the risk to itself (`raider_plan`): killing a unit pays
//!   half its cost ([`kill_gold`]), and raiders in reach of one target count on each other's
//!   blows. They also capture lone civilians. On a raid they wait at camp until all are raised and
//!   healed, then attack the city while its Walls can't fire and enough of them are in reach to
//!   break it. They burn a city they break into ([`burn_city`]) or loot a capital ([`loot_city`]),
//!   and otherwise pillage its improved tiles out of its Walls' reach. Kills, pillage, burning and
//!   looting fill the camp's plunder, which buys more raiders (up to [`MAX_ARMY`]). A scattered Byzantine
//!   town's camp starts with plunder and spends it on one long raid on its conqueror
//!   ([`scatter_town`]). A hurt raider
//!   with no prize worth it goes to a camp, the only place barbarians heal (besides pillaging a
//!   Farm or Pasture), rests, and then goes again. With no camp left on the map it fights to the
//!   death (`last_stand`). Captured civilians
//!   become barbarian and walk to a camp; clearing the camp (or catching them on the way)
//!   captures them back. Barbarians never explore ruins and never keep a city.
//! - **Clearing**: an empire's military unit ending its move on a camp destroys it and its
//!   owner gets [`CAMP_CLEAR_GOLD`] Gold (Civ 6's Prince value); the Inca, who use no Gold, get
//!   as much Food in their city nearest the camp (rules 144). Borders growing over a camp disperse it with no reward.
//! - **Units by era**: barbarians advance through the melee and ranged lines through Modern
//!   when half the living empires know each kind's required technology (Civ 6's
//!   `BARBARIAN_TECH_PERCENT` = 50). The two early intermediate kinds stay skipped.
//! - **Experience** (`rules::promotion::combat_xp`): fighting barbarians earns a unit full XP
//!   up to its first promotion ([`cap_barbarian_xp`], [`BARBARIAN_XP_MAX_LEVEL`] = 1) and half XP
//!   (rounded down, minimum 1) thereafter. Barbarian units never gain XP.
//! - **Knowledge**: barbarians decide from their own units' sight (`native_visible_tiles` of
//!   their team), and empires see camps only where they have sight, remembering the last
//!   known camps per team ([`BarbarianState::known`]).

use super::is_military;
use crate::bitset::BitSet;
use crate::combat;
use crate::data;
use crate::events::Event;
use crate::hex::Hex;
use crate::los;
use crate::rng::{Rng, purpose};
use crate::state::{City, GameState, Map, Unit};
use crate::types::*;
use crate::visibility;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// First turn a camp can appear.
pub const FIRST_CAMP_TURN: u32 = 10;
/// Turns between new camps.
pub const CAMP_INTERVAL: u32 = 6;
/// Civ 6 uses 4; our cities sit closer together (4 apart, 2-tile work radius), and at 4 a
/// camp's guard pinned many capitals' first settling sites (sims: 5-7% of empires never
/// founded a second city), so camps keep two more tiles away.
pub const CAMP_MIN_CITY_DISTANCE: i32 = 6;
pub const CAMP_MIN_UNIT_DISTANCE: i32 = 3;
pub const CAMP_MIN_CAMP_DISTANCE: i32 = 6;
/// The camp's slow timer (replace the guard or scout, or add a roamer), in turns.
pub const CAMP_SPAWN_INTERVAL: u32 = 20;
/// Units in a raid wave, mustered one per `RAID_SPAWN_INTERVAL` turns.
pub const RAID_SIZE: u8 = 3;
pub const RAID_SPAWN_INTERVAL: u32 = 2;
/// Raiders and roamers a camp can field at once (the guard and scout not included).
pub const MAX_RAIDERS: usize = 4;
pub const SCOUT_RANGE: i32 = 7;
pub const ROAM_RADIUS: i32 = 3;
/// Gold a barbarian strips from an empire's unit it kills, in percent of the unit's Production cost.
pub const KILL_GOLD_PERCENT: i32 = 50;
/// What wounds cost a raider, in percent of its replacement cost, by how near to death they bring
/// it. Healing is free, so this is well below the full price of dying. Chosen by paired games
/// (docs/learnings/2026-12/31-barbarians-weigh-gold.md).
const WOUND_PERCENT: i32 = 40;
/// Raiders attack a raided city only when those in reach would bring it to 0 HP in this many turns.
pub const SIEGE_TURNS: i32 = 3;
/// Raiders this close together share the enemy's attention (`Raider::danger`).
const BAND_RADIUS: i32 = 2;
/// Raiders prowl this far from the raided city.
pub const RAID_PROWL: i32 = 2;
/// Turns a raid lasts, once its raiders are raised, before they go home. Turns spent healing at
/// camp don't count, up to `RAID_PAUSE_MAX`.
pub const RAID_TURNS: u32 = 12;
/// The most turns healing can add to one raid.
pub const RAID_PAUSE_MAX: u32 = 2 * RAID_TURNS;
/// Turns a scattered Byzantine town's camp may raid the conqueror (`scatter_town`): the longest an
/// ordinary raid can last, healing included, counted from the fall whatever its raiders do.
pub const SCATTER_RAID_TURNS: u32 = RAID_TURNS + RAID_PAUSE_MAX;
/// Turns after a raid ends before the camp can raid again (Civ 6 throttles raids).
pub const RAID_COOLDOWN: u32 = 30;
/// Roamers (not raiding) keep at least this far from every city, so a camp's everyday
/// wandering never besieges a neighbour; only raids come close.
pub const ROAM_CITY_DISTANCE: i32 = 5;
/// Gold for clearing a camp.
pub const CAMP_CLEAR_GOLD: i32 = 50;
/// Fighting barbarians earns full XP up to this promotion level, and 50% XP thereafter.
pub const BARBARIAN_XP_MAX_LEVEL: u8 = 1;
/// Max distance from a Roman city considered part of Rome's Barbarian frontier.
pub const ROME_FRONTIER_RANGE: i32 = 10;
/// Spawn-site weight multiplier for valid fogged camp tiles on Rome's frontier.
const ROME_FRONTIER_WEIGHT: usize = 3;
/// Natural barbarian camps inside each living Roman empire's frontier on the opening wave.
pub const ROME_FRONTIER_OPENING_CAMPS: usize = 2;
/// A barbarian below this HP stops raiding and falls back to its camp to heal (or pillages a
/// Farm or Pasture it stands on, which heals it).
pub const RETREAT_HP: i32 = 40;
/// A barbarian resting beside its camp stays until it has this much HP back, unless a prize worth
/// the risk comes into reach.
pub const RESTED_HP: i32 = 80;
/// A walled city fires this far (`battle::resolve_ranged`); raiders keep out of it unless
/// they have a reason to come closer.
pub const CITY_FIRE_RANGE: i32 = 2;
/// A camp's army, plunder-bought raiders included, never grows past this.
pub const MAX_ARMY: usize = 6;
/// Plunder (camp Gold) from burning a city, per population.
pub const BURN_GOLD_PER_POP: i32 = 30;
/// Gold looted from a capital's treasury, per population (never more than the treasury holds).
pub const LOOT_GOLD_PER_POP: i32 = 20;
/// Turns a looted capital is left alone before barbarians may attack it again.
pub const LOOT_RESPITE: u32 = 20;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarbarianState {
    /// Live camps in id order.
    pub camps: Vec<Camp>,
    pub next_camp_id: u32,
    /// Turn a camp was last due, whether or not a tile fitted; 0 before the first.
    pub last_camp_turn: u32,
    /// Last-known camp tiles per team: what each team's fog of war shows.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub known: BTreeMap<TeamId, BTreeSet<Hex>>,
    /// Looted capitals and the turn barbarians may attack each again (`LOOT_RESPITE`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub looted: BTreeMap<CityId, u32>,
    /// Uprising units (`raise_uprising`) and the city each rose against. They have no camp: they
    /// raid that city until it falls or they die, then join the nearest camp.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uprisings: BTreeMap<UnitId, CityId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camp {
    pub id: u32,
    pub pos: Hex,
    pub founded_turn: u32,
    pub guard: Option<UnitId>,
    pub scout: Option<UnitId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raiders: Vec<UnitId>,
    /// A city the scout saw and is carrying home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scout_report: Option<CityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raid: Option<Raid>,
    /// No new raid before this turn (the cooldown after the last one).
    #[serde(default)]
    pub next_raid_turn: u32,
    pub next_spawn_turn: u32,
    /// Raised by this empire's Call the warbands rite (`Action::CallTheWild`): an ordinary camp in
    /// every way except that borders never disperse it and its raiser gets no Gold for clearing it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rite: Option<PlayerId>,
    /// Gold carried home from pillage, burned cities and looted capitals; the camp spends it on
    /// more raiders (`muster`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plunder: i32,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    pub city: CityId,
    /// Raiders still to muster.
    pub to_spawn: u8,
    pub next_spawn_turn: u32,
    /// The raiders go home at this turn and the camp can raid again.
    pub until_turn: u32,
    /// The conqueror a scattered Byzantine town's camp raids (`scatter_town`). When this raid can't
    /// go on against one of its cities it moves to the next (`muster`). `None` for any other raid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foe: Option<PlayerId>,
    /// Turns the raid's clock has stood still for healing (at most [`RAID_PAUSE_MAX`]).
    #[serde(default, skip_serializing_if = "is_zero_turns")]
    pub paused: u32,
}

impl Raid {
    /// Whether its raiders may march on its city now.
    fn on(&self, state: &GameState, looted: &BTreeMap<CityId, u32>) -> bool {
        !looted.contains_key(&self.city)
            && (state.cities.get(&self.city))
                .is_some_and(|c| self.foe.is_none_or(|foe| c.owner == foe))
    }
}

fn is_zero_turns(n: &u32) -> bool {
    *n == 0
}

impl BarbarianState {
    /// Update one team's camp memory from what it sees now (called by `update_explored`).
    pub fn remember(&mut self, team: TeamId, seen: &BitSet, map: &Map) {
        let visible = |h: Hex| map.index(h).is_some_and(|i| seen.get(i));
        let live: BTreeSet<Hex> = self.camps.iter().map(|c| c.pos).collect();
        let known = self.known.entry(team).or_default();
        known.retain(|h| !visible(*h) || live.contains(h));
        known.extend(live.iter().copied().filter(|h| visible(*h)));
        if known.is_empty() {
            self.known.remove(&team);
        }
    }

    pub fn camp_at(&self, h: Hex) -> Option<&Camp> {
        self.camps.iter().find(|c| c.pos == h)
    }
}

/// Of `gained` XP from a fight against a barbarian, what a unit with `xp_before` keeps:
/// full XP up to its first promotion (`first_promotion_xp`), and 50% (rounded down, min 1
/// when `gained > 0`) for XP earned after the first promotion. Used by `promotion::combat_xp`.
pub fn cap_barbarian_xp(xp_before: u32, gained: u32, first_promotion_xp: u32) -> u32 {
    if gained == 0 {
        return 0;
    }
    if xp_before >= first_promotion_xp {
        (gained / 2).max(1)
    } else {
        let full = gained.min(first_promotion_xp - xp_before);
        let overflow = gained - full;
        full + overflow / 2
    }
}

/// Whether `owner` is a Roman empire with the Barbarian Frontier rule active.
fn is_rome_frontier(state: &GameState, owner: PlayerId) -> bool {
    !owner.is_barbarian()
        && state.player(owner).faction == Faction::Rome
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::RomeBarbarianBonus)
}

/// Barbarians heal only beside a camp (or by pillaging a Farm or Pasture).
pub fn resting_heal(state: &GameState, u: &crate::state::Unit) -> Breakdown {
    let home = state
        .barbarians
        .as_ref()
        .is_some_and(|b| b.camps.iter().any(|c| c.pos.distance(u.pos) <= 1));
    if home {
        Breakdown {
            total: data::HEAL_FIELD,
            parts: vec![("At a camp".into(), data::HEAL_FIELD)],
        }
    } else {
        Breakdown {
            total: 0,
            parts: vec![("Barbarians heal only at a camp".into(), 0)],
        }
    }
}

/// Whether half the living empires know a technology. Barbarian equipment and indirect fire
/// share this threshold; eliminated empires do not count.
pub(crate) fn knows_tech(state: &GameState, tech: TechId) -> bool {
    let alive = state.players.iter().filter(|p| p.alive).count();
    alive > 0
        && state
            .players
            .iter()
            .filter(|p| p.alive && p.techs.contains(&tech))
            .count()
            * 2
            >= alive
}

/// The melee line barbarians advance through, newest first; Spearman before any of them.
pub const MELEE_LINE: &[UnitKind] = &[
    UnitKind::MechanisedInfantry,
    UnitKind::Infantry,
    UnitKind::TrenchInfantry,
    UnitKind::Rifleman,
    UnitKind::Musketman,
    UnitKind::Pikeman,
];
/// The ranged line barbarians advance through, newest first; Archer before any of them.
pub const RANGED_LINE: &[UnitKind] = &[
    UnitKind::RocketArtillery,
    UnitKind::Artillery,
    UnitKind::Howitzer,
    UnitKind::FieldCannon,
    UnitKind::Arquebusier,
    UnitKind::Crossbowman,
];

/// The melee and ranged unit types barbarians field now. Read each unlock from the same
/// design stats as empire units, and stop before the Future era. Phalangites and Composite
/// Archers remain skipped: they were never part of the existing barbarian progression.
pub fn unit_kinds(state: &GameState) -> (UnitKind, UnitKind) {
    let latest = |line: &[UnitKind], base| {
        line.iter()
            .copied()
            .find(|kind| {
                data::unit_requires(state.setup.rule_experiments, *kind)
                    .is_some_and(|tech| knows_tech(state, tech))
            })
            .unwrap_or(base)
    };
    let melee = latest(MELEE_LINE, UnitKind::Spearman);
    let ranged = latest(RANGED_LINE, UnitKind::Archer);
    (melee, ranged)
}

/// Compass direction from `from` toward `to` ("north-east", ...), for raid warnings that
/// must not reveal the camp's tile.
pub fn direction(from: Hex, to: Hex) -> &'static str {
    let (dq, dr) = (i64::from(to.q - from.q), i64::from(to.r - from.r));
    // Pointy-top hexes: x = sqrt(3) (q + r / 2), y = 1.5 r (south is +r). Scaled by 1000.
    let x = (2 * dq + dr) * 866;
    let y = dr * 1500;
    let (ax, ay) = (x.abs(), y.abs());
    // tan(22.5 deg) is about 2/5.
    if ax * 5 < ay * 2 {
        if y < 0 { "north" } else { "south" }
    } else if ay * 5 < ax * 2 {
        if x < 0 { "west" } else { "east" }
    } else {
        match (y < 0, x < 0) {
            (true, false) => "north-east",
            (true, true) => "north-west",
            (false, false) => "south-east",
            (false, true) => "south-west",
        }
    }
}

fn passable(state: &GameState, h: Hex) -> bool {
    state.map.move_cost(h).is_some()
}

/// A barbarian unit of this class may appear on `h`: passable, no city, and only barbarian
/// units of the other class there.
fn can_place(state: &GameState, h: Hex, military: bool) -> bool {
    passable(state, h)
        && state.city_at(h).is_none()
        && state
            .units_at(h)
            .all(|u| u.owner.is_barbarian() && is_military(u.kind) != military)
}

/// The nearest free tile around a camp (never the camp tile, which is the guard's).
fn place_near(state: &GameState, camp: Hex, military: bool) -> Option<Hex> {
    (1..=2).find_map(|radius| {
        let mut ring = camp.ring(radius);
        ring.sort();
        ring.into_iter().find(|h| can_place(state, *h, military))
    })
}

pub(crate) fn spawn(state: &mut GameState, kind: UnitKind, at: Hex) -> UnitId {
    crate::game::spawn_unit(state, PlayerId::BARBARIAN, kind, at)
}

fn alive_barbarian(state: &GameState, id: UnitId) -> bool {
    state.units.get(&id).is_some_and(|u| u.owner.is_barbarian())
}

/// Forget dead (or recaptured) units.
fn prune(state: &GameState, barb: &mut BarbarianState) {
    for camp in &mut barb.camps {
        camp.guard = camp.guard.filter(|id| alive_barbarian(state, *id));
        camp.scout = camp.scout.filter(|id| alive_barbarian(state, *id));
        // A scout's report dies with it: killing it on the way home stops the raid.
        if camp.scout.is_none() {
            camp.scout_report = None;
        }
        camp.raiders.retain(|id| alive_barbarian(state, *id));
    }
}

fn rng(state: &GameState, parts: &[u64]) -> Rng {
    let mut all = vec![state.turn as u64, purpose::BARBARIANS];
    all.extend_from_slice(parts);
    Rng::derive(state.dice_seed(), &all)
}

/// A random passable tile within `radius` of `center` (never `center` itself or a city, so
/// wandering never turns into an attack on one). `city_gap` keeps it that far from cities.
fn random_tile(
    state: &GameState,
    center: Hex,
    radius: i32,
    city_gap: i32,
    rng: &mut Rng,
) -> Option<Hex> {
    let tiles: Vec<Hex> = center
        .within(radius)
        .into_iter()
        .filter(|h| {
            *h != center
                && passable(state, *h)
                && state.city_at(*h).is_none()
                && state.units_at(*h).next().is_none()
        })
        .filter(|h| {
            state
                .cities
                .values()
                .all(|c| c.pos.distance(*h) >= city_gap)
        })
        .collect();
    (!tiles.is_empty()).then(|| tiles[rng.range(0, tiles.len() as i64 - 1) as usize])
}

/// The free passable tile next to `target` nearest to `from` (ties by tile order).
/// In particular, a camp guard does not leave its tile for a raider's raid or scout's return.
fn beside(state: &GameState, target: Hex, from: Hex, distance: i32) -> Option<Hex> {
    let mut ring = target.ring(distance);
    ring.sort();
    ring.into_iter()
        .filter(|h| {
            passable(state, *h)
                && state.city_at(*h).is_none()
                && state.units_at(*h).next().is_none()
        })
        .min_by_key(|h| h.distance(from))
}

/// Barbarians never attack the Celts, all game (designer, 2026-11-02): no unit of theirs attacks,
/// shoots or captures a Celtic unit or city, and no scout reports a Celtic city for a raid. It is
/// the Celtic empire only: a teammate or ally of the Celts gets no protection. The Celts may
/// still attack and clear camps.
pub fn spares(state: &GameState, owner: PlayerId) -> bool {
    !owner.is_barbarian()
        && state.player(owner).faction == Faction::Celts
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::CeltsBarbarianPeace)
}

/// What barbarians do this turn: ranged shots for the ranged phase and pillages for phase 4.5
/// (moves are set on the units as gotos).
#[derive(Debug, Default)]
pub struct BarbarianPlan {
    pub shots: Vec<(PlayerId, UnitId, Hex)>,
    pub pillage: Vec<(PlayerId, UnitId)>,
}

/// One barbarian unit's choice for the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Hold,
    Goto(Hex),
    Shoot(Hex),
    Pillage,
}

/// Phase 1 (with the players' orders): barbarian units choose their moves from what the
/// barbarians can see at the start of the turn. Scouts that got home launch raids. Returns
/// ranged attacks for the ranged phase and pillages for phase 4.5.
pub fn plan_turn(state: &mut GameState, events: &mut Vec<Event>) -> BarbarianPlan {
    let Some(mut barb) = state.barbarians.take() else {
        return BarbarianPlan::default();
    };
    prune(state, &mut barb);
    barb.looted
        .retain(|c, until| state.cities.contains_key(c) && *until > state.turn);
    barb.uprisings.retain(|u, c| {
        alive_barbarian(state, *u)
            && !barb.looted.contains_key(c)
            && state
                .cities
                .get(c)
                .is_some_and(|city| !uprising_spent(state, *u, city))
    });
    adopt_orphans(state, &mut barb);
    let sight = visibility::native_visible_tiles(state, TeamId::BARBARIAN);
    let mut plan = BarbarianPlan::default();
    let mut claimed = BTreeSet::new();
    let mut acts: BTreeMap<UnitId, Act> = BTreeMap::new();
    let looted = barb.looted.clone();
    let guards: BTreeSet<UnitId> = barb.camps.iter().filter_map(|c| c.guard).collect();
    let scene = Scene::new(state, &sight, &guards);
    for camp in &mut barb.camps {
        if let Some(g) = camp.guard {
            let act = if state.units[&g].pos != camp.pos {
                Act::Goto(camp.pos)
            } else {
                Act::Hold
            };
            acts.insert(g, act);
        }
        if let Some(s) = camp.scout {
            let goto = scout_goto(state, camp, s, events);
            acts.insert(s, goto.map_or(Act::Hold, Act::Goto));
        }
        let raid = camp
            .raid
            .as_ref()
            .filter(|r| r.on(state, &looted))
            .map(|r| r.city);
        let hurt_near =
            |u: &crate::state::Unit| u.hp < RESTED_HP && u.pos.distance(camp.pos) <= ROAM_RADIUS;
        let gathering = camp.raiders.iter().any(|id| hurt_near(&state.units[id]))
            || camp
                .raid
                .as_ref()
                .is_some_and(|r| r.to_spawn > 0 && camp.raiders.len() < MAX_RAIDERS);
        let crowded = beside(state, camp.pos, camp.pos, 1).is_none()
            && state.units.values().any(|u| {
                u.owner.is_barbarian()
                    && is_military(u.kind)
                    && hurt_near(u)
                    && u.pos.distance(camp.pos) > 1
            });
        for r in camp.raiders.clone() {
            let ctx = Raider {
                scene: &scene,
                id: r,
                home: Some(camp.pos),
                raid,
                gathering,
                crowded,
                desperate: false,
            };
            acts.insert(r, raider_plan(state, &ctx, &mut claimed));
        }
    }
    let homed: BTreeSet<UnitId> = barb
        .camps
        .iter()
        .flat_map(|c| c.guard.into_iter().chain(c.scout).chain(c.raiders.clone()))
        .collect();
    let loose: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| u.owner.is_barbarian() && !homed.contains(&u.id))
        .map(|u| u.id)
        .collect();
    let desperate = barb.camps.is_empty();
    for id in loose {
        let u = &state.units[&id];
        if is_military(u.kind) {
            // With no camp of its own it keeps to the nearest one.
            let nearest = barb
                .camps
                .iter()
                .min_by_key(|c| (c.pos.distance(u.pos), c.id))
                .map(|c| c.pos);
            let ctx = Raider {
                scene: &scene,
                id,
                home: nearest,
                raid: barb.uprisings.get(&id).copied().or_else(|| {
                    let near = state.cities.values().filter(|c| {
                        scene.sees(state, c.pos)
                            && !looted.contains_key(&c.id)
                            && !spares(state, c.owner)
                    });
                    near.filter(|_| desperate)
                        .min_by_key(|c| (c.pos.distance(u.pos), c.id))
                        .map(|c| c.id)
                }),
                gathering: false,
                crowded: false,
                desperate,
            };
            acts.insert(id, raider_plan(state, &ctx, &mut claimed));
        } else {
            // A captive walks to the nearest camp and waits there to be freed.
            let camp = barb
                .camps
                .iter()
                .min_by_key(|c| (c.pos.distance(u.pos), c.id))
                .map(|c| c.pos);
            acts.insert(
                id,
                camp.filter(|h| *h != u.pos).map_or(Act::Hold, Act::Goto),
            );
        }
    }
    for (id, act) in acts {
        let u = state.units.get_mut(&id).expect("barbarian unit");
        u.goto = match act {
            Act::Goto(h) => Some(h),
            _ => None,
        };
        u.path.clear();
        u.path_stop_on_block = false;
        match act {
            Act::Shoot(t) => plan.shots.push((PlayerId::BARBARIAN, id, t)),
            Act::Pillage => plan.pillage.push((PlayerId::BARBARIAN, id)),
            Act::Hold | Act::Goto(_) => {}
        }
    }
    state.barbarians = Some(barb);
    plan
}

/// An uprising ends for a unit that is hurt (below `RETREAT_HP`) or whose city's Walls can fire
/// with nothing of its land left to pillage: the unit then joins a camp like any homeless
/// barbarian (`adopt_orphans`), where it can heal, instead of besieging a walled city for good.
fn uprising_spent(state: &GameState, unit: UnitId, city: &City) -> bool {
    if state.units[&unit].hp < RETREAT_HP {
        return true;
    }
    let walled = combat::city_can_fire(
        data::has_building(&city.buildings, BuildingKind::Walls),
        city.hp,
    );
    walled
        && !state
            .map
            .tiles
            .iter()
            .enumerate()
            .any(|(i, t)| t.city == Some(city.id) && pillageable(state, state.map.hex_at(i)))
}

/// Military units whose camp is gone (or captured freed ones) join the nearest camp with room,
/// in unit id order, like Civ 6 raiders drifting back to a camp.
fn adopt_orphans(state: &GameState, barb: &mut BarbarianState) {
    let homed: BTreeSet<UnitId> = barb
        .camps
        .iter()
        .flat_map(|c| c.guard.into_iter().chain(c.scout).chain(c.raiders.clone()))
        .chain(barb.uprisings.keys().copied())
        .collect();
    let orphans: Vec<(UnitId, Hex)> = state
        .units
        .values()
        .filter(|u| u.owner.is_barbarian() && is_military(u.kind) && !homed.contains(&u.id))
        .map(|u| (u.id, u.pos))
        .collect();
    for (id, pos) in orphans {
        if let Some(camp) = barb
            .camps
            .iter_mut()
            .filter(|c| c.raiders.len() < MAX_RAIDERS)
            .min_by_key(|c| (c.pos.distance(pos), c.id))
        {
            camp.raiders.push(id);
        }
    }
}

fn scout_goto(
    state: &GameState,
    camp: &mut Camp,
    scout: UnitId,
    events: &mut Vec<Event>,
) -> Option<Hex> {
    let u = &state.units[&scout];
    if let Some(city) = camp.scout_report {
        match state.cities.get(&city) {
            None => camp.scout_report = None,
            Some(c) if spares(state, c.owner) => camp.scout_report = None,
            Some(c) if u.pos.distance(camp.pos) <= 1 => {
                camp.scout_report = None;
                if camp.raid.is_none() && state.turn >= camp.next_raid_turn {
                    camp.raid = Some(Raid {
                        city,
                        to_spawn: RAID_SIZE,
                        next_spawn_turn: state.turn,
                        until_turn: state.turn + RAID_TURNS,
                        foe: None,
                        paused: 0,
                    });
                    events.push(Event::BarbarianRaidLaunched {
                        camp: camp.id,
                        city,
                        owner: c.owner,
                        direction: direction(c.pos, camp.pos).into(),
                    });
                }
            }
            Some(_) => return beside(state, camp.pos, u.pos, 1),
        }
    }
    if needs_rest(u, Some(camp.pos)) {
        return if u.pos.distance(camp.pos) <= 1 {
            None
        } else {
            beside(state, camp.pos, u.pos, 1)
        };
    }
    if camp.raid.is_none() && state.turn >= camp.next_raid_turn {
        let sight = data::UNIT_SIGHT;
        if let Some(c) = state
            .cities
            .values()
            .filter(|c| c.pos.distance(u.pos) <= sight && !spares(state, c.owner))
            .min_by_key(|c| {
                (
                    !is_rome_frontier(state, c.owner),
                    c.pos.distance(camp.pos),
                    c.id,
                )
            })
        {
            camp.scout_report = Some(c.id);
            events.push(Event::BarbarianScoutSpotted {
                unit: scout,
                city: c.id,
                owner: c.owner,
                at: u.pos,
            });
            return beside(state, camp.pos, u.pos, 1);
        }
    }
    match u.goto {
        Some(g) if g != u.pos && g.distance(camp.pos) <= SCOUT_RANGE => Some(g),
        _ => {
            let mut r = rng(state, &[1, scout.0 as u64]);
            random_tile(state, camp.pos, SCOUT_RANGE, 1, &mut r)
        }
    }
}

/// Strength of empire unit `d` defending where it stands (its promotions, terrain and rest count).
fn defence_of(state: &GameState, d: &crate::state::Unit) -> i32 {
    let terrain = state.map.get(d.pos).map_or(Terrain::Plains, |t| t.terrain);
    let off = state.setup.rule_experiments.fighting_rules();
    let faction = state.player(d.owner).faction;
    let made_by = state.made_by(d);
    combat::unit_defense_total_rules(
        off,
        faction,
        made_by,
        d.kind,
        d.hp,
        terrain,
        d.fortify,
        super::promotion::level_for_rules(off, faction, d.xp),
    ) + combat::rome_barbarian_bonus_rules(off, faction, made_by, d.kind, false, true)
        + combat::cossack_homeland_bonus_rules(
            off,
            faction,
            made_by,
            d.kind,
            combat::in_or_adjacent_own_territory(state, d.owner, d.pos),
        )
        + crate::handicap::strength_change(
            crate::handicap::of(state, d.owner).strength,
            data::unit_stats_made_by_rules(off, faction, made_by, d.kind).strength,
        )
}

/// Strength of barbarian `u` attacking (barbarians never promote: level 0).
fn attack_of(state: &GameState, u: &crate::state::Unit) -> i32 {
    let off = state.setup.rule_experiments.faction_rules_off;
    let stats = data::unit_stats(u.kind);
    let total = if stats.ranged > 0 {
        combat::unit_ranged_total_rules
    } else {
        combat::unit_attack_total_rules
    };
    total(off, Faction::India, Faction::India, u.kind, u.hp, 0)
        + level_cut(
            state,
            if stats.ranged > 0 {
                stats.ranged
            } else {
                stats.strength
            },
        )
}

/// What an easier game takes from a barbarian's `base` strength (zero or negative).
fn level_cut(state: &GameState, base: i32) -> i32 {
    let cut = crate::handicap::of(state, PlayerId::BARBARIAN).strength;
    crate::handicap::strength_change(cut, base)
}

/// Expected damage to unit `d` and back to barbarian `u` if `u` attacks it. A shot takes no reply.
fn unit_odds(state: &GameState, u: &crate::state::Unit, d: &crate::state::Unit) -> (i32, i32) {
    odds(u, attack_of(state, u), defence_of(state, d))
}

fn odds(u: &crate::state::Unit, attack: i32, defence: i32) -> (i32, i32) {
    let reply = if data::unit_stats(u.kind).ranged > 0 {
        0
    } else {
        combat::base_damage(defence, attack)
    };
    (combat::base_damage(attack, defence), reply)
}

/// Expected damage empire unit `v` deals to barbarian `u` standing at `at`.
fn blow(state: &GameState, v: &crate::state::Unit, u: &crate::state::Unit, at: Hex) -> i32 {
    let off = state.setup.rule_experiments.fighting_rules();
    let faction = state.player(v.owner).faction;
    let made_by = state.made_by(v);
    let level = super::promotion::level_for_rules(off, faction, v.xp);
    let stats = data::unit_stats_made_by_rules(off, faction, made_by, v.kind);
    let ranged = stats.ranged > 0;
    let total = if ranged {
        combat::unit_ranged_total_rules
    } else {
        combat::unit_attack_total_rules
    };
    let attack = total(off, faction, made_by, v.kind, v.hp, level)
        + combat::rome_barbarian_bonus_rules(off, faction, made_by, v.kind, ranged, true)
        + combat::cossack_homeland_bonus_rules(
            off,
            faction,
            made_by,
            v.kind,
            combat::in_or_adjacent_own_territory(state, v.owner, v.pos),
        )
        + crate::handicap::strength_change(
            crate::handicap::of(state, v.owner).strength,
            if ranged { stats.ranged } else { stats.strength },
        );
    combat::base_damage(attack, stand(state, u, at))
}

/// How far empire unit `v` can strike next turn.
fn strike_reach(state: &GameState, v: &crate::state::Unit) -> i32 {
    let off = state.setup.rule_experiments.faction_rules_off;
    let faction = state.player(v.owner).faction;
    let stats = data::unit_stats_made_by_rules(off, faction, state.made_by(v), v.kind);
    if stats.ranged > 0 {
        stats.range
    } else {
        stats.moves
    }
}

/// Strength of barbarian `u` defending at `at`.
fn stand(state: &GameState, u: &crate::state::Unit, at: Hex) -> i32 {
    combat::unit_defense_total_rules(
        state.setup.rule_experiments.faction_rules_off,
        Faction::India,
        Faction::India,
        u.kind,
        u.hp,
        state.map.get(at).map_or(Terrain::Plains, |t| t.terrain),
        0,
        0,
    ) + level_cut(state, data::unit_stats(u.kind).strength)
}

/// Strength of `city`, defending or firing.
fn city_strength(state: &GameState, city: &City) -> i32 {
    combat::city_defense_vs_total(
        state.setup.rule_experiments,
        state.player(city.owner).faction,
        city.population,
        city.wall_defense(),
        0,
        city.hp,
        state.era_of(city.owner),
    )
}

/// Whether `city` has Walls that can fire.
fn fires(city: &City) -> bool {
    combat::city_can_fire(
        data::has_building(&city.buildings, BuildingKind::Walls),
        city.hp,
    )
}

/// Gold barbarians strip from an empire's unit of `kind` when they kill it.
pub fn kill_gold(kind: UnitKind) -> i32 {
    data::unit_stats(kind).cost * KILL_GOLD_PERCENT / 100
}

/// `gold` for getting `part` of the way through `whole`. It grows with the square, so a scratch
/// counts for little and finishing the job counts in full, for a prize and for a raider's life.
fn progress(gold: i32, part: i32, whole: i32) -> i32 {
    let (part, whole) = (part.clamp(0, whole.max(1)), whole.max(1));
    gold * part * part / (whole * whole)
}

/// Whether barbarian `u` should be at its camp healing: badly hurt, or already there and not rested.
fn needs_rest(u: &crate::state::Unit, home: Option<Hex>) -> bool {
    u.hp < RETREAT_HP || (u.hp < RESTED_HP && home.is_some_and(|h| h.distance(u.pos) <= 1))
}

/// What every raider plans from this turn, gathered once: what the barbarians see and who is fit
/// to fight.
struct Scene<'a> {
    sight: &'a BitSet,
    /// Empire units in sight that barbarians would fight or capture.
    foes: Vec<&'a crate::state::Unit>,
    /// Barbarians fit to press an attack (`RETREAT_HP` or more). Scouts don't fight and camp
    /// guards never leave their camp.
    band: Vec<&'a crate::state::Unit>,
    /// Cities in sight whose Walls can fire at barbarians.
    walls: Vec<&'a City>,
}

impl<'a> Scene<'a> {
    fn new(state: &'a GameState, sight: &'a BitSet, guards: &BTreeSet<UnitId>) -> Self {
        let mut scene = Scene {
            sight,
            foes: Vec::new(),
            band: Vec::new(),
            walls: Vec::new(),
        };
        for v in state.units.values() {
            if !v.owner.is_barbarian() {
                if !spares(state, v.owner) && scene.sees(state, v.pos) {
                    scene.foes.push(v);
                }
            } else if is_military(v.kind)
                && v.kind != UnitKind::Scout
                && v.hp >= RETREAT_HP
                && !guards.contains(&v.id)
            {
                scene.band.push(v);
            }
        }
        for c in state.cities.values() {
            if !spares(state, c.owner) && fires(c) && scene.sees(state, c.pos) {
                scene.walls.push(c);
            }
        }
        scene
    }

    fn sees(&self, state: &GameState, h: Hex) -> bool {
        state.map.index(h).is_some_and(|i| self.sight.get(i))
    }

    /// The damage every raider in reach of `at` would deal together, `me` always counted.
    fn blows(
        &self,
        state: &GameState,
        me: &crate::state::Unit,
        at: Hex,
        dealt: impl Fn(&crate::state::Unit) -> i32,
    ) -> i32 {
        let others: i32 = self
            .band
            .iter()
            .filter(|v| v.id != me.id && in_reach(state, v, at))
            .map(|v| dealt(v))
            .sum();
        dealt(me) + others
    }
}

/// What one barbarian military unit plans with: the shared scene, its home camp (None once the
/// camp is gone) and the city its camp is raiding.
struct Raider<'a> {
    scene: &'a Scene<'a>,
    id: UnitId,
    home: Option<Hex>,
    raid: Option<CityId>,
    /// The camp is still raising or healing raiders for this raid: the ones at camp wait for them.
    gathering: bool,
    /// Another raider of the camp needs a place beside it to heal and has none.
    crowded: bool,
    /// No camp is left on the map: with nowhere to heal it no longer counts its own life, and
    /// fights whatever it can reach until it dies (`last_stand`).
    desperate: bool,
}

impl Raider<'_> {
    /// Whether `city`'s Walls can fire, as far as barbarians know. Walls are public, so out of
    /// sight a city with Walls counts as firing.
    fn walled(&self, state: &GameState, city: &City) -> bool {
        if self.scene.sees(state, city.pos) {
            fires(city)
        } else {
            data::has_building(&city.buildings, BuildingKind::Walls)
        }
    }

    /// Whether Walls the barbarians know of (in sight, or the raided city's) reach `h`.
    fn under_fire(&self, state: &GameState, raided: Option<&City>, h: Hex) -> bool {
        let near = |c: &City| (1..=CITY_FIRE_RANGE).contains(&c.pos.distance(h));
        self.scene.walls.iter().any(|c| near(c))
            || raided.is_some_and(|c| near(c) && self.walled(state, c))
    }

    /// Expected damage at `at` from every enemy in sight that reaches it: military units, `slain`
    /// left out, and Walls. Raiders fighting side by side share it: there is safety in numbers.
    fn danger(&self, state: &GameState, at: Hex, slain: Option<UnitId>) -> i32 {
        let u = &state.units[&self.id];
        let units: i32 = self
            .scene
            .foes
            .iter()
            .filter(|v| is_military(v.kind) && Some(v.id) != slain)
            .filter(|v| v.pos.distance(at) <= strike_reach(state, v))
            .map(|v| blow(state, v, u, at))
            .sum();
        let walls: i32 = self
            .scene
            .walls
            .iter()
            .filter(|c| (1..=CITY_FIRE_RANGE).contains(&c.pos.distance(at)))
            .map(|c| combat::base_damage(city_strength(state, c), stand(state, u, at)))
            .sum();
        let total = units + walls;
        if total == 0 {
            return 0;
        }
        let friends = self
            .scene
            .band
            .iter()
            .filter(|v| v.id != u.id && v.pos.distance(at) <= BAND_RADIUS)
            .count() as i32;
        total / (1 + friends)
    }

    /// Gold this raider expects to lose from `hurt` more damage: its full replacement cost if that
    /// would kill it, less for wounds (`WOUND_PERCENT`).
    fn loss(&self, state: &GameState, hurt: i32) -> i32 {
        if self.desperate {
            return 0;
        }
        let u = &state.units[&self.id];
        let cost = data::unit_stats(u.kind).cost;
        if hurt >= u.hp {
            cost
        } else {
            progress(cost * WOUND_PERCENT / 100, hurt, u.hp)
        }
    }

    /// `loss` from `taken` now and the danger at `at`.
    fn risk(&self, state: &GameState, taken: i32, at: Hex, slain: Option<UnitId>) -> i32 {
        self.loss(state, taken + self.danger(state, at, slain))
    }

    /// The net Gold of attacking a target at `at` with `hp` left worth `prize`: `dealt` and
    /// `taken` are this raider's own blow and the reply, `band` what every raider in reach would
    /// deal together. None when the reply alone would kill a raider that has a camp to live for.
    #[allow(clippy::too_many_arguments)]
    fn attack(
        &self,
        state: &GameState,
        prize: i32,
        (dealt, taken): (i32, i32),
        band: i32,
        hp: i32,
        at: Hex,
        victim: Option<UnitId>,
    ) -> Option<i32> {
        let u = &state.units[&self.id];
        if taken >= u.hp && !self.desperate {
            return None;
        }
        // A melee raider that kills steps into its victim's place; any other stays where it is.
        let ends = if data::unit_stats(u.kind).ranged == 0 && dealt >= hp {
            at
        } else {
            u.pos
        };
        let slain = victim.filter(|_| band >= hp);
        // Even a scratch is worth something when it is free.
        Some(progress(prize, band, hp).max(prize.min(1)) - self.risk(state, taken, ends, slain))
    }
}

/// Whether barbarian `u` can strike a target at `at` this turn.
fn in_reach(state: &GameState, u: &crate::state::Unit, at: Hex) -> bool {
    let stats = data::unit_stats(u.kind);
    let d = at.distance(u.pos);
    if stats.ranged > 0 {
        (1..=stats.range).contains(&d) && clear_shot(state, u, at)
    } else {
        d <= stats.moves
    }
}

/// Whether barbarians may pillage `h`: an intact improvement (not Aquaculture) on land an
/// empire owns, outside a city centre, and never the Celts' land.
pub fn pillageable(state: &GameState, h: Hex) -> bool {
    let Some(t) = state.map.get(h) else {
        return false;
    };
    let Some(owner) = t.owner else {
        return false;
    };
    t.improved
        && !t.pillaged
        && !spares(state, owner)
        && state.city_at(h).is_none()
        && crate::improvements::tile_kind(state, t).is_some_and(|k| {
            !matches!(
                k,
                ImprovementKind::Aquaculture | ImprovementKind::FishingBoats
            )
        })
}

/// Whether pillaging `h` heals (a Farm or Pasture).
fn pillage_heals(state: &GameState, h: Hex) -> bool {
    state
        .map
        .get(h)
        .and_then(|t| crate::improvements::tile_kind(state, t))
        .is_some_and(|k| crate::improvements::pillage_payout(k, 0).0 > 0)
}

/// Barbarians burn a city they break into, except a capital (or an empire's original capital),
/// which they loot instead.
pub fn burns(city: &City) -> bool {
    !city.is_capital && !city.original_capital
}

/// Expected damage to `city` and back to barbarian `u` if `u` attacks it. A shot takes no reply.
fn city_odds(state: &GameState, u: &crate::state::Unit, city: &City) -> (i32, i32) {
    odds(u, attack_of(state, u), city_strength(state, city))
}

/// Gold for breaking into `city`: burned, or looted when it is a capital.
fn sack_prize(state: &GameState, city: &City) -> i32 {
    if burns(city) {
        BURN_GOLD_PER_POP * city.population.max(1)
    } else {
        (LOOT_GOLD_PER_POP * city.population.max(1)).min(state.player(city.owner).gold.max(0))
    }
}

/// One raider's choice. Everything it could take this turn is priced in Gold: what the camp
/// would gain, less what the raider expects to lose of itself (`Raider::risk`). It takes the best
/// prize that beats waiting. With none, it falls back to its camp when hurt or about to be
/// killed; on a raid it closes in and waits for the others; otherwise it roams near the camp.
/// `claimed` keeps two raiders off one captive or one tile.
fn raider_plan(state: &GameState, r: &Raider, claimed: &mut BTreeSet<Hex>) -> Act {
    let u = &state.units[&r.id];
    let raided = r
        .raid
        .and_then(|c| state.cities.get(&c))
        .filter(|c| !spares(state, c.owner));
    if r.desperate {
        return last_stand(state, r, raided, claimed);
    }
    // A raider that must run or rest compares a prize with safety. A healthy one is in the danger
    // where it stands whether it acts or waits, so only extra danger counts against a prize.
    let here = r.danger(state, u.pos, None);
    let run = needs_rest(u, r.home) || here >= u.hp;
    let wait = if run { 0 } else { -r.loss(state, here) };
    let (act, takes) = prizes(state, r, raided, here, claimed)
        .into_iter()
        .filter(|(gold, _, _)| *gold > wait)
        // The richest; ties go to the option listed first.
        .rev()
        .max_by_key(|(gold, _, _)| *gold)
        .map_or((None, None), |(_, act, takes)| (Some(act), takes));
    if let Some(act) = act {
        claimed.extend(takes);
        return act;
    }
    // Not winning: a hurt raider goes to a camp to heal, and stays there until it has recovered.
    // It never wanders off hurt.
    if run || u.hp < RESTED_HP {
        return match r.home {
            Some(home) if home.distance(u.pos) <= 1 => Act::Hold,
            Some(home) => beside(state, home, u.pos, 1)
                .or_else(|| beside(state, home, u.pos, 2))
                .map_or(Act::Hold, Act::Goto),
            None => Act::Hold,
        };
    }
    if let Some(home) = r.home.filter(|h| h.distance(u.pos) <= ROAM_RADIUS) {
        // Recovered: give the place beside the camp to one that needs it.
        if r.crowded && home.distance(u.pos) == 1 {
            return beside(state, home, u.pos, 2).map_or(Act::Hold, Act::Goto);
        }
        // Set out together, once everyone is raised and healed.
        if raided.is_some() && r.gathering {
            return Act::Hold;
        }
    }
    if let Some(c) = raided {
        return prowl(state, u, c, r.walled(state, c));
    }
    // Roam near home (or wander if homeless), away from cities.
    let center = r.home.unwrap_or(u.pos);
    let off_cities = |h: Hex| {
        state
            .cities
            .values()
            .all(|c| c.pos.distance(h) >= ROAM_CITY_DISTANCE)
    };
    if let Some(g) = u.goto.filter(|g| {
        *g != u.pos
            && g.distance(center) <= ROAM_RADIUS
            && off_cities(*g)
            && state.units_at(*g).next().is_none()
    }) {
        return Act::Goto(g);
    }
    let mut rnd = rng(state, &[2, r.id.0 as u64]);
    if r.home.is_some_and(|h| h.distance(u.pos) > ROAM_RADIUS)
        || !off_cities(u.pos)
        || rnd.chance(34)
    {
        let radius = if r.home.is_some() {
            ROAM_RADIUS
        } else {
            SCOUT_RANGE
        };
        return random_tile(state, center, radius, ROAM_CITY_DISTANCE, &mut rnd)
            .map_or(Act::Hold, Act::Goto);
    }
    Act::Hold
}

/// No camp is left to go home to: attack whatever in reach is worth most, whatever it costs. With
/// nothing in reach, wreck the improvement underfoot, else close in on the nearest enemy unit or
/// city in sight, else go looking for one.
fn last_stand(
    state: &GameState,
    r: &Raider,
    raided: Option<&City>,
    claimed: &mut BTreeSet<Hex>,
) -> Act {
    let u = &state.units[&r.id];
    let best = attacks(state, r, raided, claimed)
        .into_iter()
        .rev()
        .max_by_key(|(gold, _, _)| *gold);
    if let Some((_, act, takes)) = best {
        claimed.extend(takes);
        return act;
    }
    if super::units::pillage_capable(u.kind) && pillageable(state, u.pos) {
        return Act::Pillage;
    }
    let reach = data::unit_stats(u.kind).range.max(1);
    let foes = r.scene.foes.iter().map(|v| v.pos);
    let target = foes
        .filter(|h| state.city_at(*h).is_none())
        .chain(raided.map(|c| c.pos))
        .min_by_key(|h| (h.distance(u.pos), *h));
    if let Some(h) = target {
        return (1..=reach)
            .rev()
            .find_map(|d| beside(state, h, u.pos, d))
            .map_or(Act::Hold, Act::Goto);
    }
    if let Some(g) = u.goto.filter(|g| {
        *g != u.pos
            && passable(state, *g)
            && state.city_at(*g).is_none()
            && state.units_at(*g).next().is_none()
    }) {
        return Act::Goto(g);
    }
    let mut rnd = rng(state, &[2, r.id.0 as u64]);
    random_tile(state, u.pos, SCOUT_RANGE, 1, &mut rnd).map_or(Act::Hold, Act::Goto)
}

/// Whether ranged barbarian `u` has a clear shot at `to`.
fn clear_shot(state: &GameState, u: &crate::state::Unit, to: Hex) -> bool {
    los::ranged_clear_with_tech(
        u.kind,
        knows_tech(state, TechId::Steel),
        false,
        u.pos,
        to,
        |h| state.map.get(h).map(|t| t.terrain),
    )
}

/// What a raider could attack or capture this turn: its net Gold, the act, and the tile it claims
/// if any.
fn attacks(
    state: &GameState,
    r: &Raider,
    raided: Option<&City>,
    claimed: &BTreeSet<Hex>,
) -> Vec<(i32, Act, Option<Hex>)> {
    let u = &state.units[&r.id];
    let stats = data::unit_stats(u.kind);
    let ranged = stats.ranged > 0;
    let strike = |h: Hex| if ranged { Act::Shoot(h) } else { Act::Goto(h) };
    let mut out = Vec::new();
    for &v in &r.scene.foes {
        if state.city_at(v.pos).is_some() {
            continue;
        }
        if is_military(v.kind) {
            if in_reach(state, u, v.pos) {
                let band = r.scene.blows(state, u, v.pos, |b| unit_odds(state, b, v).0);
                let gold = r.attack(
                    state,
                    kill_gold(v.kind),
                    unit_odds(state, u, v),
                    band,
                    v.hp,
                    v.pos,
                    Some(v.id),
                );
                out.extend(gold.map(|g| (g, strike(v.pos), None)));
            }
        } else if !ranged
            && v.pos.distance(u.pos) <= stats.moves
            && !claimed.contains(&v.pos)
            && state
                .map
                .get(v.pos)
                .is_some_and(|t| t.terrain != Terrain::Mountains)
            && !r
                .scene
                .foes
                .iter()
                .any(|w| w.pos == v.pos && is_military(w.kind))
        {
            // A lone civilian is worth as much alive as a dead unit of the same cost.
            let gold = kill_gold(v.kind) - r.risk(state, 0, v.pos, None);
            out.push((gold, Act::Goto(v.pos), Some(v.pos)));
        }
    }
    if let Some(c) = raided {
        out.extend(city_prize(state, r, c).map(|(g, act)| (g, act, None)));
    }
    out
}

/// Everything a raider could take this turn, by fighting (`attacks`) or by pillage. `here` is the
/// danger where it stands.
fn prizes(
    state: &GameState,
    r: &Raider,
    raided: Option<&City>,
    here: i32,
    claimed: &BTreeSet<Hex>,
) -> Vec<(i32, Act, Option<Hex>)> {
    let u = &state.units[&r.id];
    let stats = data::unit_stats(u.kind);
    let mut out = attacks(state, r, raided, claimed);
    if !super::units::pillage_capable(u.kind) {
        return out;
    }
    let plunder = |h: Hex| {
        let owner = state.map.get(h).and_then(|t| t.owner);
        owner.map_or(0, |p| {
            crate::improvements::PILLAGE_GOLD_PER_ERA * (i32::from(state.era_of(p)) + 1)
        })
    };
    // Pillage underfoot, out of the Walls' reach. A Farm or Pasture heals, so it is also open to
    // a hurt raider and under the Walls. Pillaging comes after the turn's fighting, so a raider
    // about to be killed gets nothing.
    let hurt = u.hp < RETREAT_HP;
    let heals = pillage_heals(state, u.pos);
    if pillageable(state, u.pos)
        && here < u.hp
        && if hurt {
            heals
        } else {
            raided.is_some() && (heals || !r.under_fire(state, raided, u.pos))
        }
    {
        let life = if hurt { stats.cost } else { 0 };
        let gold = plunder(u.pos) + life - r.loss(state, here);
        out.push((gold, Act::Pillage, None));
    }
    // Walk to an unclaimed improvement of the raided city that barbarians see, out of its Walls'
    // reach. Its Gold is spread over the turns it takes to get there and pillage.
    if let Some(c) = raided.filter(|_| !needs_rest(u, r.home)) {
        for (i, _) in state
            .map
            .tiles
            .iter()
            .enumerate()
            .filter(|(i, t)| t.city == Some(c.id) && r.scene.sight.get(*i))
        {
            let h = state.map.hex_at(i);
            if h == u.pos
                || claimed.contains(&h)
                || !pillageable(state, h)
                || !passable(state, h)
                || r.under_fire(state, raided, h)
                || state.units_at(h).next().is_some()
            {
                continue;
            }
            let turns = (h.distance(u.pos) + stats.moves - 1) / stats.moves.max(1);
            let gold = plunder(h) / (1 + turns) - r.risk(state, 0, h, None);
            out.push((gold, Act::Goto(h), Some(h)));
        }
    }
    out
}

/// What attacking the raided city is worth while its Walls can't fire (none, or breached), or to a
/// desperate raider whatever its Walls do.
/// Raiders wear it down together, then one walks in (or beats the garrison left at 0 HP).
fn city_prize(state: &GameState, r: &Raider, city: &City) -> Option<(i32, Act)> {
    let u = &state.units[&r.id];
    let ranged = data::unit_stats(u.kind).ranged > 0;
    // Out of sight, barbarians know neither its health nor its garrison: they close in first.
    if !r.scene.sees(state, city.pos)
        || (!r.desperate && (fires(city) || u.hp < RETREAT_HP))
        || !in_reach(state, u, city.pos)
    {
        return None;
    }
    let prize = sack_prize(state, city);
    let gold = if city.hp > 0 {
        let band = r
            .scene
            .blows(state, u, city.pos, |b| city_odds(state, b, city).0);
        // Not enough of them to break it: wait for the others.
        if band * SIEGE_TURNS < city.hp && !r.desperate {
            return None;
        }
        let odds = city_odds(state, u, city);
        r.attack(state, prize, odds, band, city.hp, city.pos, None)?
    } else if let Some(g) = state
        .units_at(city.pos)
        .find(|v| is_military(v.kind) && !v.owner.is_barbarian())
        .filter(|_| !ranged || r.desperate)
    {
        let band = r
            .scene
            .blows(state, u, city.pos, |b| unit_odds(state, b, g).0);
        let prize = prize + kill_gold(g.kind);
        r.attack(
            state,
            prize,
            unit_odds(state, u, g),
            band,
            g.hp,
            city.pos,
            Some(g.id),
        )?
    } else if ranged {
        return None;
    } else {
        prize - r.risk(state, 0, city.pos, None)
    };
    let act = if ranged {
        Act::Shoot(city.pos)
    } else {
        Act::Goto(city.pos)
    };
    Some((gold, act))
}

/// Nothing worth taking yet: wait near the raided city for the others, just outside the reach
/// of Walls that can fire.
fn prowl(state: &GameState, u: &crate::state::Unit, city: &City, walled: bool) -> Act {
    let distance = if walled {
        CITY_FIRE_RANGE + 1
    } else {
        RAID_PROWL
    };
    if city.pos.distance(u.pos) == distance {
        return Act::Hold;
    }
    beside(state, city.pos, u.pos, distance).map_or(Act::Hold, Act::Goto)
}

/// A rite camp never stands on its city's own tile; it takes the farthest free tile of the
/// territory, which is next to a young city (its territory is the one ring) and farther out as
/// the city grows.
pub const RITE_MIN_CITY_DISTANCE: i32 = 1;
/// Rite camps keep this far from every other camp.
pub const RITE_MIN_CAMP_DISTANCE: i32 = 2;

/// Where Call the warbands would raise a camp for `city`, or None when its territory has no valid
/// tile: the farthest tile from the city (ties: the lowest hex, never the city's own) of its own territory,
/// passable, free of cities, ruins, units and camps, with a passable neighbour for the scout
/// and `RITE_MIN_CAMP_DISTANCE` from every camp (`taken` are camps raised earlier in the same
/// call).
fn rite_site(state: &GameState, p: PlayerId, city: &City, taken: &[Hex]) -> Option<Hex> {
    let camps: Vec<Hex> = state
        .barbarians
        .iter()
        .flat_map(|b| b.camps.iter().map(|c| c.pos))
        .chain(taken.iter().copied())
        .collect();
    city.pos
        .within(data::CITY_WORK_RADIUS)
        .into_iter()
        .filter(|h| {
            let Some(t) = state.map.get(*h) else {
                return false;
            };
            t.owner == Some(p)
                && t.city == Some(city.id)
                && !t.ruin
                && passable(state, *h)
                && city.pos.distance(*h) >= RITE_MIN_CITY_DISTANCE
                && state.city_at(*h).is_none()
                && state.units_at(*h).next().is_none()
                && camps
                    .iter()
                    .all(|c| c.distance(*h) >= RITE_MIN_CAMP_DISTANCE)
                && h.neighbors().iter().any(|n| passable(state, *n))
        })
        .min_by_key(|h| (std::cmp::Reverse(city.pos.distance(*h)), *h))
}

/// What Call the warbands raises now: one camp per city without a camp and with a valid tile,
/// in city-id order.
/// Validation, the view's preview and resolution all read this.
pub fn rite_plan(state: &GameState, p: PlayerId) -> Vec<(CityId, Hex)> {
    let mut taken = Vec::new();
    let mut plan = Vec::new();
    for city in crate::limited_wars::owned_cities(state, p) {
        if has_camp(state, city.id) {
            continue;
        }
        if let Some(h) = rite_site(state, p, city, &taken) {
            taken.push(h);
            plan.push((city.id, h));
        }
    }
    plan
}

/// Whether the next turn a camp may appear in Celtic land is this one (`hire`).
fn land_camp_due(turn: u32) -> bool {
    turn.is_multiple_of(CAMP_INTERVAL)
}

/// The first turn from `turn` on whose end may bring a camp to Celtic land.
pub fn next_land_camp_turn(turn: u32) -> u32 {
    turn.next_multiple_of(CAMP_INTERVAL)
}

/// Where a camp can appear on the land of `p`, who hires soldiers at camps (`hire`), even in
/// sight: a free tile of its own, `CAMP_MIN_CAMP_DISTANCE` from every camp and
/// `CAMP_MIN_CITY_DISTANCE` from every other team's city.
pub fn land_camp_sites(state: &GameState, p: PlayerId) -> Vec<Hex> {
    let camps = state.barbarians.iter().flat_map(|b| &b.camps);
    let camps: Vec<Hex> = camps.map(|c| c.pos).collect();
    land_camp_sites_with(state, p, &camps, |_| true)
}

/// [`land_camp_sites`] as far as `p` knows: only the camps and cities it has seen keep one off.
pub fn known_land_camp_sites(state: &GameState, p: PlayerId) -> Vec<Hex> {
    let known = (state.barbarians.iter()).filter_map(|b| b.known.get(&state.team_of(p)));
    let camps: Vec<Hex> = known.flatten().copied().collect();
    let explored = &state.player(p).explored;
    land_camp_sites_with(state, p, &camps, |h| {
        state.map.index(h).is_some_and(|i| explored.get(i))
    })
}

fn land_camp_sites_with(
    state: &GameState,
    p: PlayerId,
    camps: &[Hex],
    counts: impl Fn(Hex) -> bool,
) -> Vec<Hex> {
    if !state.setup.barbarians {
        return Vec::new();
    }
    (0..state.map.len())
        .filter(|&i| state.map.tiles[i].owner == Some(p))
        .map(|i| state.map.hex_at(i))
        .filter(|h| can_stand(state, *h))
        .filter(|h| {
            (camps.iter()).all(|c| c.distance(*h) >= CAMP_MIN_CAMP_DISTANCE)
                && state.cities.values().filter(|c| counts(c.pos)).all(|c| {
                    state.same_team(c.owner, p) || c.pos.distance(*h) >= CAMP_MIN_CITY_DISTANCE
                })
        })
        .collect()
}

/// Free ground for a camp: passable, no city, unit or ruin, and a way in.
fn can_stand(state: &GameState, h: Hex) -> bool {
    passable(state, h)
        && state.map.get(h).is_some_and(|t| !t.ruin)
        && state.city_at(h).is_none()
        && state.units_at(h).next().is_none()
        && h.neighbors().iter().any(|n| passable(state, *n))
}

/// Every `CAMP_INTERVAL` turns a camp appears on the land of each empire that hires soldiers at
/// camps (`hire`), besides the camp in the fog.
fn spawn_land_camps(state: &mut GameState, events: &mut Vec<Event>) {
    if !land_camp_due(state.turn) {
        return;
    }
    for p in hirers(state) {
        let sites = land_camp_sites(state, p);
        if !sites.is_empty() {
            let mut r = rng(state, &[5295, p.0 as u64]);
            let pos = sites[r.range(0, sites.len() as i64 - 1) as usize];
            let camp = raise_camp(state, pos, Some(p), Vec::new(), None, events);
            reveal_camp(state, p, camp, pos, events);
        }
    }
}

/// Every team that sees the new camp at `pos` knows of it at once, its host's always: the turn's
/// sight was taken before it rose.
fn reveal_camp(state: &mut GameState, p: PlayerId, camp: u32, at: Hex, events: &mut Vec<Event>) {
    let Some(i) = state.map.index(at) else {
        return;
    };
    let living = state.players.iter().filter(|q| q.alive);
    let teams: BTreeSet<TeamId> = living.map(|q| q.team).collect();
    for team in teams {
        if team == state.team_of(p) || crate::visibility::visible_tiles(state, team).get(i) {
            let barb = state.barbarians.as_mut().expect("just raised");
            if barb.known.entry(team).or_default().insert(at) {
                events.push(Event::BarbarianCampDiscovered { camp, team, at });
            }
        }
    }
}

/// `p`'s team has learned that no camp stands at `at` any more.
pub(crate) fn forget_camp(state: &mut GameState, p: PlayerId, at: Hex) {
    let team = state.team_of(p);
    let Some(barb) = state.barbarians.as_mut() else {
        return;
    };
    if let Some(known) = barb.known.get_mut(&team) {
        known.remove(&at);
        if known.is_empty() {
            barb.known.remove(&team);
        }
    }
}

fn hirers(state: &GameState) -> Vec<PlayerId> {
    let living = state.players.iter().filter(|q| q.alive).map(|q| q.id);
    living.filter(|p| crate::hire::on(state, *p)).collect()
}

/// The camp an empire that hires soldiers starts with: 3 tiles from its capital, or 2, on ground
/// its army can reach and never on a tile that would shut the capital in.
pub(crate) fn raise_start_camps(state: &mut GameState) {
    if !state.setup.barbarians {
        return;
    }
    for p in hirers(state) {
        let Some(home) = state.capital_of(p).map(|c| c.pos) else {
            continue;
        };
        let open = reachable(state, home, None);
        let candidates: Vec<Hex> = (open.iter().copied())
            .filter(|h| (2..=crate::hire::HIRE_RANGE).contains(&h.distance(home)))
            .filter(|h| can_stand(state, *h))
            .filter(|h| {
                (state.map.get(*h))
                    .is_some_and(|t| t.resource.is_none() && t.owner.is_none_or(|o| o == p))
            })
            .filter(|h| reachable(state, home, Some(*h)).len() + 1 == open.len())
            .filter(|h| {
                crate::rules::cities::spawn_neighbour_tile(state, p, *h, UnitKind::Spearman)
                    .is_some()
            })
            .collect();
        let Some(far) = candidates.iter().map(|h| h.distance(home)).max() else {
            continue;
        };
        let ring: Vec<Hex> = (candidates.into_iter())
            .filter(|h| h.distance(home) == far)
            .collect();
        let mut r = rng(state, &[5295, 1, p.0 as u64]);
        let pos = ring[r.range(0, ring.len() as i64 - 1) as usize];
        raise_rite_camp(state, p, pos, &mut Vec::new());
        let team = state.team_of(p);
        let barb = state.barbarians.as_mut().expect("just raised");
        barb.known.entry(team).or_default().insert(pos);
    }
}

/// The ground within 5 tiles an army can walk to from `home`, going round `without`.
fn reachable(state: &GameState, home: Hex, without: Option<Hex>) -> BTreeSet<Hex> {
    let mut seen = BTreeSet::from([home]);
    let mut todo = vec![home];
    while let Some(at) = todo.pop() {
        for next in at.neighbors() {
            if next.distance(home) <= 5
                && passable(state, next)
                && Some(next) != without
                && seen.insert(next)
            {
                todo.push(next);
            }
        }
    }
    seen
}

/// A barbarian camp stands on `city`'s land.
pub fn has_camp(state: &GameState, city: CityId) -> bool {
    state.barbarians.iter().flat_map(|b| &b.camps).any(|camp| {
        state
            .map
            .get(camp.pos)
            .is_some_and(|tile| tile.city == Some(city))
    })
}

/// Call the warbands: raise the planned camps, each with its guard and scout, as ordinary barbarian
/// camps. A game with barbarians off gets its camp state here (natural camps stay off).
/// Returns what was raised.
pub fn call_the_wild(
    state: &mut GameState,
    p: PlayerId,
    events: &mut Vec<Event>,
) -> Vec<(CityId, Hex)> {
    let plan = rite_plan(state, p);
    for (_, pos) in &plan {
        raise_rite_camp(state, p, *pos, events);
    }
    plan
}

/// Raise one camp of `p`'s rite at `pos`: the camp Call the warbands and a Celtic sack both raise.
pub(crate) fn raise_rite_camp(
    state: &mut GameState,
    p: PlayerId,
    pos: Hex,
    events: &mut Vec<Event>,
) {
    raise_camp(state, pos, Some(p), Vec::new(), None, events);
}

/// Raise a camp at `pos` with its guard and scout, and any `raiders` and `raid` it starts with. A
/// game with barbarians off gets its camp state here. Returns its id.
fn raise_camp(
    state: &mut GameState,
    pos: Hex,
    rite: Option<PlayerId>,
    raiders: Vec<UnitId>,
    raid: Option<Raid>,
    events: &mut Vec<Event>,
) -> u32 {
    let mut barb = state.barbarians.take().unwrap_or_default();
    let (melee, _) = unit_kinds(state);
    let id = barb.next_camp_id;
    barb.next_camp_id += 1;
    let guard = spawn(state, melee, pos);
    let scout = place_near(state, pos, true).map(|h| spawn(state, UnitKind::Scout, h));
    barb.camps.push(Camp {
        id,
        pos,
        founded_turn: state.turn,
        guard: Some(guard),
        scout,
        raiders,
        scout_report: None,
        raid,
        next_raid_turn: 0,
        next_spawn_turn: state.turn + CAMP_SPAWN_INTERVAL,
        rite,
        plunder: 0,
    });
    state.barbarians = Some(barb);
    events.push(Event::BarbarianCampSpawned { camp: id, at: pos });
    id
}

/// Whether this game has barbarians. A Celtic rite or sack raises warband camps even without them.
pub fn on(state: &GameState) -> bool {
    state.setup.barbarians && state.barbarians.is_some()
}

/// The nearest city of `foe` to a camp at `at` that its raiders may march on: none of an empire
/// barbarians spare, and none they looted lately.
fn foe_city<'a>(
    state: &'a GameState,
    looted: &BTreeMap<CityId, u32>,
    foe: PlayerId,
    at: Hex,
) -> Option<&'a City> {
    state
        .cities_of(foe)
        .filter(|c| !spares(state, foe) && !looted.contains_key(&c.id))
        .min_by_key(|c| (c.pos.distance(at), c.id))
}

/// A town the fall of Constantinople leaves behind (`buy_city::collapse`): it is destroyed, and a
/// camp stands where it stood and raids `captor`'s nearest city. The town's garrison marches out as
/// the first of the `RAID_SIZE` raiders. The camp starts with plunder for one raider of the day per
/// population. Its raid is on the empire, not one city, and lasts at most `SCATTER_RAID_TURNS`,
/// whatever plunder is left (`muster`). Another empire's units leave first, as they leave a city
/// that is sold. There is no raid on an empire barbarians spare (the Celts), and no camp with
/// barbarians off.
pub fn scatter_town(
    state: &mut GameState,
    town: CityId,
    captor: PlayerId,
    events: &mut Vec<Event>,
) {
    let (from, at) = (state.cities[&town].owner, state.cities[&town].pos);
    let price = data::unit_stats(unit_kinds(state).0).cost;
    let plunder = state.cities[&town].population * price;
    let camp = on(state);
    if camp {
        let guests: Vec<UnitId> = state
            .units_at(at)
            .filter(|u| u.owner != from)
            .map(|u| u.id)
            .collect();
        crate::buy_city::send_away(state, guests, events);
    }
    super::cities::remove_city(state, town, events);
    if camp {
        let garrison: Vec<UnitId> = state
            .units_at(at)
            .filter(|u| is_military(u.kind) && u.kind != UnitKind::Scout)
            .map(|u| u.id)
            .collect();
        let mut raiders = Vec::new();
        for id in garrison {
            if let Some(h) = place_near(state, at, true) {
                let u = state.units.get_mut(&id).expect("garrison");
                turn_barbarian(u);
                u.pos = h;
                raiders.push(id);
                events.push(Event::UnitMoved {
                    unit: id,
                    owner: PlayerId::BARBARIAN,
                    from: at,
                    to: h,
                });
            }
        }
        let looted = state.barbarians.as_ref().map(|b| b.looted.clone());
        let target =
            foe_city(state, &looted.unwrap_or_default(), captor, at).map(|c| (c.id, c.pos));
        let raid = target.map(|(city, _)| Raid {
            city,
            to_spawn: RAID_SIZE.saturating_sub(raiders.len() as u8),
            next_spawn_turn: state.turn,
            until_turn: state.turn + SCATTER_RAID_TURNS,
            foe: Some(captor),
            // No more time for healing: `until_turn` already has it all.
            paused: RAID_PAUSE_MAX,
        });
        let id = raise_camp(state, at, None, raiders, raid, events);
        let camps = state.barbarians.iter_mut().flat_map(|b| &mut b.camps);
        for c in camps.filter(|c| c.id == id) {
            c.plunder = plunder;
        }
        if let Some((city, pos)) = target {
            events.push(Event::BarbarianRaidLaunched {
                camp: id,
                city,
                owner: captor,
                direction: direction(pos, at).into(),
            });
        }
    }
    events.push(Event::CityRazed {
        food: None,
        city: town,
        from,
        by: PlayerId::BARBARIAN,
        at,
        original_capital: false,
        sack_gold: None,
        camp: camp.then_some(at),
        ordered: false,
        occupied: false,
        legal: None,
    });
}

/// `u` changes sides where it stands, with every order it had cleared.
fn turn_barbarian(u: &mut Unit) {
    u.owner = PlayerId::BARBARIAN;
    u.goto = None;
    u.path.clear();
    u.path_stop_on_block = false;
    u.automation = None;
    u.standing_order = None;
    u.needs_orders = false;
    u.blocked_turns = 0;
    u.attack_target = None;
    u.fortify = 0;
    u.attack_revealed_to.clear();
    u.attack_revealed_turn = None;
    u.attack_revealed_at = None;
}

/// How far from a sacked city's site its warband camp may stand.
pub const SACK_CAMP_RADIUS: i32 = 3;

/// Where a sack of the city that stood at `site` raises `p`'s warband camp, or None when no tile
/// qualifies: a tile within `SACK_CAMP_RADIUS` of the site that is passable, free of cities,
/// ruins, units and camps, with a passable neighbour for the scout, `RITE_MIN_CAMP_DISTANCE` from
/// every camp, and owned by nobody or by `p`. A tile in the territory of a city of `p` that has no
/// camp yet comes first (it completes Raise the Warbands for that city), then the nearest to the
/// site; ties go to the lowest hex.
pub fn sack_camp_site(state: &GameState, p: PlayerId, site: Hex) -> Option<Hex> {
    let camps: Vec<Hex> = state
        .barbarians
        .iter()
        .flat_map(|b| b.camps.iter().map(|c| c.pos))
        .collect();
    let campless: BTreeSet<CityId> = crate::limited_wars::owned_cities(state, p)
        .filter(|c| {
            !camps
                .iter()
                .any(|h| state.map.get(*h).is_some_and(|t| t.city == Some(c.id)))
        })
        .map(|c| c.id)
        .collect();
    site.within(SACK_CAMP_RADIUS)
        .into_iter()
        .filter(|h| {
            let Some(t) = state.map.get(*h) else {
                return false;
            };
            t.owner.is_none_or(|o| o == p)
                && !t.ruin
                && passable(state, *h)
                && state.city_at(*h).is_none()
                && state.units_at(*h).next().is_none()
                && camps
                    .iter()
                    .all(|c| c.distance(*h) >= RITE_MIN_CAMP_DISTANCE)
                && h.neighbors().iter().any(|n| passable(state, *n))
        })
        .min_by_key(|h| {
            let completes = state
                .map
                .get(*h)
                .and_then(|t| t.city)
                .is_some_and(|c| campless.contains(&c));
            (!completes, site.distance(*h), *h)
        })
}

/// A sack raises its warband camp: one rite camp at `sack_camp_site`. Returns where, if one stood.
pub fn raise_sack_camp(
    state: &mut GameState,
    p: PlayerId,
    site: Hex,
    events: &mut Vec<Event>,
) -> Option<Hex> {
    let pos = sack_camp_site(state, p, site)?;
    raise_rite_camp(state, p, pos, events);
    Some(pos)
}

/// The camp barbarian `unit` belongs to, or the nearest camp to `at` for a homeless one.
fn camp_of(barb: &mut BarbarianState, unit: UnitId, at: Hex) -> Option<&mut Camp> {
    let i = barb
        .camps
        .iter()
        .position(|c| c.guard == Some(unit) || c.scout == Some(unit) || c.raiders.contains(&unit))
        .or_else(|| {
            barb.camps
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| (c.pos.distance(at), c.id))
                .map(|(i, _)| i)
        })?;
    barb.camps.get_mut(i)
}

/// Barbarian `unit` carries `gold` home: its camp's plunder grows (lost when no camp stands).
pub fn add_plunder(state: &mut GameState, unit: UnitId, at: Hex, gold: i32) {
    if let Some(camp) = state.barbarians.as_mut().and_then(|b| camp_of(b, unit, at)) {
        camp.plunder = camp.plunder.saturating_add(gold.max(0));
    }
}

/// An empire's unit of `kind` died at `at` to `killers`: a barbarian among them that lived strips
/// it and carries the Gold to its camp. Called once per dead unit, after the dead are removed.
pub(super) fn strip_fallen(
    state: &mut GameState,
    kind: UnitKind,
    at: Hex,
    killers: impl Iterator<Item = UnitId>,
) {
    let survivor = killers
        .filter(|id| alive_barbarian(state, *id))
        .min_by_key(|id| (state.units[id].pos.distance(at), *id));
    if let Some(id) = survivor {
        add_plunder(state, id, at, kill_gold(kind));
    }
}

/// A raid that took its prize ends: the raiders go home with the loot. A scattered town's camp
/// looks for the conqueror's next city instead (`muster`).
fn end_raid(state: &mut GameState, unit: UnitId, at: Hex) {
    let turn = state.turn;
    if let Some(camp) = state
        .barbarians
        .as_mut()
        .and_then(|b| camp_of(b, unit, at))
        .filter(|c| c.raid.as_ref().is_some_and(|r| r.foe.is_none()))
    {
        camp.raid = None;
        camp.next_raid_turn = turn + RAID_COOLDOWN;
    }
}

/// Barbarian `unit` broke into `city` (0 HP, no garrison) and stands on its tile: the city
/// burns, and its camp carries off `BURN_GOLD_PER_POP` Gold per population. Movement calls
/// this only when `burns` holds; a capital is looted instead (`loot_city`).
pub fn burn_city(state: &mut GameState, city: CityId, unit: UnitId, events: &mut Vec<Event>) {
    let Some(victim) = state.cities.get(&city) else {
        return;
    };
    let (from, at, original_capital) = (victim.owner, victim.pos, victim.original_capital);
    let legal = crate::limited_wars::legal_if_occupied(state, victim);
    let gold = BURN_GOLD_PER_POP * victim.population.max(1);
    super::cities::remove_city(state, city, events);
    add_plunder(state, unit, at, gold);
    end_raid(state, unit, at);
    events.push(Event::CityRazed {
        food: None,
        city,
        from,
        by: PlayerId::BARBARIAN,
        at,
        original_capital,
        sack_gold: Some(gold),
        camp: None,
        ordered: false,
        occupied: false,
        legal,
    });
}

/// Barbarian `unit` broke into a capital (0 HP, no garrison): instead of burning it, they loot
/// it. The owner loses `LOOT_GOLD_PER_POP` Gold per population (no more than it holds) and one
/// population (never below 1); the camp carries the Gold off, the raid ends, and barbarians
/// leave the city alone for `LOOT_RESPITE` turns. The raider stays where it attacked from.
pub fn loot_city(state: &mut GameState, city: CityId, unit: UnitId, events: &mut Vec<Event>) {
    let Some(c) = state.cities.get(&city) else {
        return;
    };
    let (owner, at, population) = (c.owner, c.pos, c.population);
    let gold = (LOOT_GOLD_PER_POP * population.max(1)).min(state.player(owner).gold.max(0));
    state.player_mut(owner).gold -= gold;
    let lost = i32::from(population > 1);
    if lost > 0 {
        let c = state.cities.get_mut(&city).expect("city");
        c.population -= lost;
        c.food_stored = 0;
        super::cities::settle_territory(state, city, events);
    }
    add_plunder(state, unit, at, gold);
    end_raid(state, unit, at);
    let until = state.turn + LOOT_RESPITE;
    if let Some(b) = state.barbarians.as_mut() {
        b.looted.insert(city, until);
    }
    events.push(Event::CityLooted {
        city,
        owner,
        at,
        gold,
        population_lost: lost,
    });
}

/// An uprising against `city`: `count` barbarian units (melee and ranged in turn, the kinds
/// camps field now) rise on free tiles of its territory, nearest the city first, and raid it
/// with the ordinary raider plan (pillage, attack while its Walls can't fire, fall back when
/// hurt). They belong to no camp until the city falls, is looted or they are the last of it.
/// Returns the units raised (fewer than `count` when the territory has too few free tiles).
pub fn raise_uprising(state: &mut GameState, city: CityId, count: usize) -> Vec<UnitId> {
    let Some(c) = state.cities.get(&city) else {
        return Vec::new();
    };
    let center = c.pos;
    let mut tiles: Vec<Hex> = state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.city == Some(city))
        .map(|(i, _)| state.map.hex_at(i))
        .filter(|h| {
            *h != center && can_place(state, *h, true) && state.units_at(*h).next().is_none()
        })
        .collect();
    tiles.sort_by_key(|h| (h.distance(center), *h));
    let (melee, ranged) = unit_kinds(state);
    let mut raised = Vec::new();
    for (i, h) in tiles.into_iter().take(count).enumerate() {
        let kind = if i % 3 == 1 { ranged } else { melee };
        raised.push(spawn(state, kind, h));
    }
    let barb = state.barbarians.get_or_insert_with(BarbarianState::default);
    for id in &raised {
        barb.uprisings.insert(*id, city);
    }
    raised
}

/// A defeated empire's army turns rebel (rules 134): when `p` loses its last city, each of its
/// military units (Scouts excepted) standing on open land passes to the barbarians where it
/// stands, keeping its kind, HP, experience, promotions and name, with its orders cleared. Each
/// rebel rises against the nearest city `p` founded and another empire now owns (ties by city id),
/// so it raids that city like an uprising (`raise_uprising`) until the city falls, is looted or
/// the uprising is spent (`uprising_spent`), then joins a camp like any homeless barbarian. A city held by
/// the Celts is never a target (barbarians spare them); with no target a rebel joins the nearest
/// camp with room, or roams. A unit standing in a city or sharing a tile with another empire's
/// unit (a teammate's) is not raised. Returns the rebels; none when barbarians are off.
pub fn raise_rebels(state: &mut GameState, p: PlayerId) -> Vec<UnitId> {
    if state.barbarians.is_none() || p.is_barbarian() {
        return Vec::new();
    }
    let targets: Vec<(CityId, Hex)> = state
        .cities
        .values()
        .filter(|c| c.founder == p && c.owner != p && !spares(state, c.owner))
        .map(|c| (c.id, c.pos))
        .collect();
    let mut rebels: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| u.owner == p && is_military(u.kind) && u.kind != UnitKind::Scout)
        .filter(|u| passable(state, u.pos) && state.city_at(u.pos).is_none())
        .filter(|u| state.units_at(u.pos).all(|v| v.owner == p))
        .map(|u| u.id)
        .collect();
    rebels.sort();
    let mut uprisings = Vec::new();
    for id in &rebels {
        let u = state.units.get_mut(id).expect("rebel");
        turn_barbarian(u);
        let pos = u.pos;
        if let Some((city, _)) = targets.iter().min_by_key(|(c, h)| (h.distance(pos), *c)) {
            uprisings.push((*id, *city));
        }
    }
    let barb = state.barbarians.as_mut().expect("barbarians on");
    barb.uprisings.extend(uprisings);
    rebels
}

/// After movement: an empire's military unit standing on a camp clears it, and its owner
/// collects the Gold (an empire with no Gold, the Inca, the same amount as Food in its city
/// nearest the camp).
pub fn clear_camps(state: &mut GameState, events: &mut Vec<Event>) {
    let Some(mut barb) = state.barbarians.take() else {
        return;
    };
    let gold = CAMP_CLEAR_GOLD;
    let mut found_cities: Vec<(PlayerId, Hex)> = Vec::new();
    let mut kept = Vec::new();
    for camp in std::mem::take(&mut barb.camps) {
        let clearer = state
            .units_at(camp.pos)
            .filter(|u| is_military(u.kind) && !u.owner.is_barbarian())
            .min_by_key(|u| u.id)
            .map(|u| (u.id, u.owner, u.kind));
        match clearer {
            Some((unit, by, kind)) => {
                // The Celts (and their team) get nothing for a camp their own rite raised.
                let reward = match camp.rite {
                    Some(raiser) if state.team_of(raiser) == state.team_of(by) => 0,
                    _ => gold,
                };
                // Rome turns any legal cleared camp (including a Celtic sack camp on open
                // ruins, excluding allied rite camps where reward == 0) into a pop-1 city
                // instead of collecting the Gold payout.
                let settles_camp = reward > 0
                    && kind != UnitKind::Scout
                    && is_rome_frontier(state, by)
                    && state.map.get(camp.pos).is_some_and(|tile| {
                        tile.wonder.is_none()
                            && crate::settlement::legal_site(
                                by,
                                state.setup.rule_experiments.min_city_gap(Faction::Rome),
                                tile.terrain,
                                tile.owner,
                                camp.pos,
                                state
                                    .cities
                                    .values()
                                    .map(|c| c.pos)
                                    .chain(found_cities.iter().map(|(_, h)| *h)),
                            )
                    });
                let reward = if settles_camp {
                    found_cities.push((by, camp.pos));
                    0
                } else {
                    reward
                };
                // An empire with no Gold (the Inca) takes it as Food in its nearest city.
                let food = super::gold_as_food_target(state, by, camp.pos, reward);
                let gold = if crate::data::no_gold_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    state.player(by).faction,
                ) {
                    0
                } else {
                    reward
                };
                if let Some(f) = food {
                    super::credit_food_reward(state, f);
                }
                let p = state.player_mut(by);
                p.gold = crate::validation::credit_gold(p.gold, gold);
                events.push(Event::BarbarianCampCleared {
                    camp: camp.id,
                    at: camp.pos,
                    by,
                    unit: Some(unit),
                    gold,
                    bombed: false,
                    food,
                });
            }
            None => kept.push(camp),
        }
    }
    barb.camps = kept;
    state.barbarians = Some(barb);
    for (by, pos) in found_cities {
        super::cities::found_city_at(state, by, pos, false, false, events);
    }
}

/// End of turn, after the last sight update: report newly seen camps, disperse camps under
/// new borders, place new camps and muster units. New camps and units appear only where no
/// empire looks, or at their camp.
pub fn end_of_turn(before: &GameState, state: &mut GameState, events: &mut Vec<Event>) {
    let Some(mut barb) = state.barbarians.take() else {
        return;
    };
    let old = before.barbarians.as_ref().map(|b| &b.known);
    for (team, known) in &barb.known {
        for h in known {
            if old.is_some_and(|o| o.get(team).is_some_and(|k| k.contains(h))) {
                continue;
            }
            if let Some(c) = barb.camp_at(*h) {
                events.push(Event::BarbarianCampDiscovered {
                    camp: c.id,
                    team: *team,
                    at: *h,
                });
            }
        }
    }
    prune(state, &mut barb);
    let mut kept = Vec::new();
    for camp in std::mem::take(&mut barb.camps) {
        // A rite camp stands inside its raiser's borders by design, and a people that hires
        // soldiers at camps keeps every camp its borders reach.
        let owner = state
            .map
            .get(camp.pos)
            .and_then(|t| t.owner)
            .filter(|o| camp.rite.is_none() && !crate::hire::on(state, *o));
        match owner {
            Some(by) => events.push(Event::BarbarianCampCleared {
                camp: camp.id,
                at: camp.pos,
                by,
                unit: None,
                gold: 0,
                bombed: false,
                food: None,
            }),
            None => kept.push(camp),
        }
    }
    barb.camps = kept;
    spawn_camps(state, &mut barb, events);
    muster(state, &mut barb, events);
    state.barbarians = Some(barb);
    spawn_land_camps(state, events);
}

fn spawn_camps(state: &mut GameState, barb: &mut BarbarianState, events: &mut Vec<Event>) {
    // A game with barbarians off still holds a camp state once a Celts rite raised a wild camp.
    if !state.setup.barbarians || state.turn < FIRST_CAMP_TURN {
        return;
    }
    let first_wave = barb.last_camp_turn == 0;
    if !first_wave && state.turn < barb.last_camp_turn + CAMP_INTERVAL {
        return;
    }
    barb.last_camp_turn = state.turn;
    let mut rome_players: BTreeMap<PlayerId, Vec<Hex>> = BTreeMap::new();
    for c in state.cities.values() {
        if is_rome_frontier(state, c.owner) {
            rome_players.entry(c.owner).or_default().push(c.pos);
        }
    }
    let mut seen = BitSet::new(state.map.len());
    for team in state.teams() {
        for i in visibility::native_visible_tiles(state, team).iter_ones() {
            seen.set(i);
        }
    }
    // One opening garrison per stretch of frontier. Clearing these camps is permanent.
    if first_wave && state.setup.rule_experiments.colonies {
        for _ in 0..state.map.height / 5 {
            let sites = valid_sites(state, barb, &seen, true);
            if sites.is_empty() {
                break;
            }
            let mut r = rng(state, &[4035, barb.next_camp_id as u64]);
            spawn_camp_at(
                state,
                barb,
                sites[r.range(0, sites.len() as i64 - 1) as usize],
                events,
            );
        }
    }
    // On each camp wave, guarantee each living Roman empire plausible-city frontier camps
    // (2 on the opening wave, 1 on subsequent waves if empty). If any is placed, the wave has no
    // separate random camp.
    let mut placed = false;
    let desired = if first_wave {
        ROME_FRONTIER_OPENING_CAMPS
    } else {
        1
    };
    for (&owner, cities) in &rome_players {
        let mut near = barb
            .camps
            .iter()
            .filter(|camp| {
                camp.rite.is_none()
                    && cities
                        .iter()
                        .any(|rc| rc.distance(camp.pos) <= ROME_FRONTIER_RANGE)
            })
            .count();
        while near < desired {
            let Some(pos) = pick_rome_frontier_site(state, barb, &seen, owner, cities) else {
                break;
            };
            spawn_camp_at(state, barb, pos, events);
            placed = true;
            near += 1;
        }
    }
    if !placed && let Some(pos) = pick_site(state, barb, &seen) {
        spawn_camp_at(state, barb, pos, events);
    }
}

fn spawn_camp_at(
    state: &mut GameState,
    barb: &mut BarbarianState,
    pos: Hex,
    events: &mut Vec<Event>,
) {
    let id = barb.next_camp_id;
    barb.next_camp_id += 1;
    let (melee, _) = unit_kinds(state);
    let guard = spawn(state, melee, pos);
    let scout = place_near(state, pos, true).map(|h| spawn(state, UnitKind::Scout, h));
    barb.camps.push(Camp {
        id,
        pos,
        founded_turn: state.turn,
        guard: Some(guard),
        scout,
        raiders: Vec::new(),
        scout_report: None,
        raid: None,
        next_raid_turn: 0,
        next_spawn_turn: state.turn + CAMP_SPAWN_INTERVAL,
        rite: None,
        plunder: 0,
    });
    events.push(Event::BarbarianCampSpawned { camp: id, at: pos });
}

fn valid_sites(
    state: &GameState,
    barb: &BarbarianState,
    seen: &BitSet,
    overseas: bool,
) -> Vec<Hex> {
    let cities: Vec<Hex> = state.cities.values().map(|c| c.pos).collect();
    let units: Vec<Hex> = state
        .units
        .values()
        .filter(|u| !u.owner.is_barbarian())
        .map(|u| u.pos)
        .collect();
    (0..state.map.len())
        .filter(|&i| !seen.get(i) && state.overseas(state.map.hex_at(i)) == overseas)
        .filter_map(|i| {
            let t = &state.map.tiles[i];
            // Never on a resource (G11), so camps can't sit on a start's guaranteed Iron.
            (t.terrain.move_cost().is_some()
                && t.owner.is_none()
                && !t.ruin
                && t.resource.is_none())
            .then(|| state.map.hex_at(i))
        })
        .filter(|h| state.units_at(*h).next().is_none())
        .filter(|h| {
            cities
                .iter()
                .all(|c| c.distance(*h) >= CAMP_MIN_CITY_DISTANCE)
        })
        .filter(|h| {
            units
                .iter()
                .all(|u| u.distance(*h) >= CAMP_MIN_UNIT_DISTANCE)
        })
        .filter(|h| {
            barb.camps
                .iter()
                .all(|c| c.pos.distance(*h) >= CAMP_MIN_CAMP_DISTANCE)
        })
        .filter(|h| h.neighbors().iter().any(|n| passable(state, *n)))
        .collect()
}

fn frontier_site_score(state: &GameState, pos: Hex) -> i32 {
    pos.within(1)
        .into_iter()
        .filter_map(|h| state.map.get(h))
        .map(|t| {
            let y = data::terrain_yields(Faction::Rome, t.terrain);
            let res = if t.resource.is_some() { 3 } else { 0 };
            y.food * 2 + y.production * 2 + y.gold + res
        })
        .sum()
}

fn pick_rome_frontier_site(
    state: &GameState,
    barb: &BarbarianState,
    seen: &BitSet,
    owner: PlayerId,
    centers: &[Hex],
) -> Option<Hex> {
    let gap = state.setup.rule_experiments.min_city_gap(Faction::Rome);
    let mut sites: Vec<(i32, Hex)> = valid_sites(state, barb, seen, false)
        .into_iter()
        .filter(|h| {
            centers
                .iter()
                .any(|c| c.distance(*h) <= ROME_FRONTIER_RANGE)
        })
        .filter(|h| {
            state.map.get(*h).is_some_and(|t| {
                t.wonder.is_none()
                    && crate::settlement::legal_site(
                        owner,
                        gap,
                        t.terrain,
                        t.owner,
                        *h,
                        state.cities.values().map(|c| c.pos),
                    )
            })
        })
        .map(|h| (frontier_site_score(state, h), h))
        .collect();
    if sites.is_empty() {
        return None;
    }
    sites.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| (a.1.q, a.1.r).cmp(&(b.1.q, b.1.r)))
    });
    let pool = sites.len().div_ceil(2).clamp(1, 6);
    let mut r = rng(state, &[3, barb.next_camp_id as u64]);
    Some(sites[r.range(0, pool as i64 - 1) as usize].1)
}

fn pick_site(state: &GameState, barb: &BarbarianState, seen: &BitSet) -> Option<Hex> {
    let sites = valid_sites(state, barb, seen, false);
    if sites.is_empty() {
        return None;
    }
    let rome_cities: Vec<Hex> = state
        .cities
        .values()
        .filter(|c| is_rome_frontier(state, c.owner))
        .map(|c| c.pos)
        .collect();
    let mut r = rng(state, &[3, barb.next_camp_id as u64]);
    if rome_cities.is_empty() {
        return Some(sites[r.range(0, sites.len() as i64 - 1) as usize]);
    }
    let total_weight: usize = sites
        .iter()
        .map(|h| {
            if rome_cities
                .iter()
                .any(|rc| rc.distance(*h) <= ROME_FRONTIER_RANGE)
            {
                ROME_FRONTIER_WEIGHT
            } else {
                1
            }
        })
        .sum();
    let mut roll = r.range(0, total_weight as i64 - 1) as usize;
    for h in sites {
        let w = if rome_cities
            .iter()
            .any(|rc| rc.distance(h) <= ROME_FRONTIER_RANGE)
        {
            ROME_FRONTIER_WEIGHT
        } else {
            1
        };
        if roll < w {
            return Some(h);
        }
        roll -= w;
    }
    None
}

/// Raid waves and each camp's slow timer.
fn muster(state: &mut GameState, barb: &mut BarbarianState, events: &mut Vec<Event>) {
    let (melee, ranged) = unit_kinds(state);
    let price = data::unit_stats(melee).cost;
    for camp in &mut barb.camps {
        let healing = camp.raiders.iter().any(|id| {
            let u = state.units.get(id);
            u.is_some_and(|u| u.hp < RESTED_HP && u.pos.distance(camp.pos) <= 1)
        });
        if let Some(raid) = &mut camp.raid {
            // The raid's clock stands still while raiders heal, so they regroup and go again. The
            // limit ends a raid that keeps limping home.
            if healing && raid.paused < RAID_PAUSE_MAX {
                raid.paused += 1;
                raid.until_turn += 1;
            }
            // Nobody left to raid with, nobody still to come and no plunder to hire anyone.
            let spent = raid.to_spawn == 0
                && camp.raiders.is_empty()
                && (raid.foe.is_none() || camp.plunder < price);
            // A scattered town's raid moves on when its city is lost, sold or looted.
            if let Some(foe) = raid.foe
                && !spent
                && !raid.on(state, &barb.looted)
            {
                match foe_city(state, &barb.looted, foe, camp.pos) {
                    Some(city) if state.turn < raid.until_turn => {
                        raid.city = city.id;
                        events.push(Event::BarbarianRaidLaunched {
                            camp: camp.id,
                            city: city.id,
                            owner: foe,
                            direction: direction(city.pos, camp.pos).into(),
                        });
                    }
                    _ => raid.until_turn = state.turn,
                }
            }
            if !state.cities.contains_key(&raid.city) || state.turn >= raid.until_turn {
                camp.raid = None;
                camp.next_raid_turn = state.turn + RAID_COOLDOWN;
            } else if raid.to_spawn > 0 {
                if state.turn >= raid.next_spawn_turn && camp.raiders.len() < MAX_RAIDERS {
                    let kind = if raid.to_spawn == 2 { ranged } else { melee };
                    if let Some(h) = place_near(state, camp.pos, true) {
                        camp.raiders.push(spawn(state, kind, h));
                        raid.to_spawn -= 1;
                        raid.next_spawn_turn = state.turn + RAID_SPAWN_INTERVAL;
                        // The last to join starts the clock, except on a conqueror (`scatter_town`).
                        if raid.foe.is_none() {
                            raid.until_turn = state.turn + RAID_TURNS;
                        }
                    }
                }
            } else if spent {
                camp.raid = None;
                camp.next_raid_turn = state.turn + RAID_COOLDOWN;
            }
        }
        // Plunder buys more raiders, up to `MAX_ARMY`: melee, with one ranged unit in the army.
        while camp.plunder >= price && camp.raiders.len() < MAX_ARMY {
            let has_ranged = camp
                .raiders
                .iter()
                .any(|id| state.units.get(id).is_some_and(|u| u.kind == ranged));
            let kind = if has_ranged { melee } else { ranged };
            let Some(h) = place_near(state, camp.pos, true) else {
                break;
            };
            camp.raiders.push(spawn(state, kind, h));
            camp.plunder -= price;
        }
        if state.turn < camp.next_spawn_turn {
            continue;
        }
        camp.next_spawn_turn = state.turn + CAMP_SPAWN_INTERVAL;
        if camp.guard.is_none() {
            if can_place(state, camp.pos, true) {
                camp.guard = Some(spawn(state, melee, camp.pos));
            }
        } else if camp.scout.is_none() {
            camp.scout =
                place_near(state, camp.pos, true).map(|h| spawn(state, UnitKind::Scout, h));
        } else if camp.raiders.is_empty()
            && let Some(h) = place_near(state, camp.pos, true)
        {
            camp.raiders.push(spawn(state, melee, h));
        }
    }
}

#[cfg(test)]
mod tests;
