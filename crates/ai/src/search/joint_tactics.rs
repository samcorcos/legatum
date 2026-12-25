//! Layer 2 Joint-Army Tactical Search (`SearchConfig::joint_tactics`, opt-in).
//!
//! Covers every active combat theater (attacking enemy cities, defending threatened own cities,
//! and active field clashes within 3 hexes of enemies at War) using Portfolio Greedy Search
//! (PGS) + per-unit coordinate descent directly on a local `PlayerView`-only tactical arena
//! stepped with `legatum_core::rules::play_tactical_turn` + lightweight city healing.
//!
//! Design invariants:
//! - **Zero fog cheating:** builds its local tactical arena strictly from `PlayerView` (visible
//!   terrain, visible cities/units, and recent remembered threats). Never reads hidden `GameState`.
//! - **Deterministic:** integer maths, `BTreeMap`/`BTreeSet` iteration, seeded `Rng::derive`.
//! - **Simultaneous-turn aware:** precomputes plausible Turn-1 opponent responses once per theater
//!   (since Turn 1 resolves simultaneously), then evaluates squad restarts and per-unit portfolio
//!   improvements over a 2-turn lookahead with Common Random Numbers (CRN), gated by a
//!   12-sample disjoint out-of-sample Stage 3 confirmation test (`HORIZON = 2`).
//! - **Strictly budgeted & WASM-fast:** Turn 2..H continuation orders operate directly on
//!   `&GameState` (zero `PlayerView` or economy-yield allocations per rollout step), keeping
//!   median turn latency well under WASM responsiveness limits.

use super::determinize;
use super::{PlanKind, SearchConfig, SearchEvent, SearchOption};
use crate::ScriptedBrain;
use legatum_core::data;
use legatum_core::flat_map::FlatMap;
use legatum_core::forecast::{AttackMode, forecast_attack_mode_quiet, ranged_shot_clear};
use legatum_core::game::blank_game;
use legatum_core::kind_set::KindSet;
use legatum_core::rng::Rng;
use legatum_core::rules::units::order_unit;
use legatum_core::rules::{is_military, play_tactical_turn};
use legatum_core::state::Map;
use legatum_core::view::UnitView;
use legatum_core::{
    AiDifficulty, CityId, GameState, Hex, Order, PlayerId, PlayerView, TechId, Terrain, UnitId,
    UnitKind,
};
use std::collections::{BTreeMap, BTreeSet};

/// RNG stream for Layer 2 joint-army tactical search.
const JOINT_STREAM: u64 = 0x4A54_A002;
/// Engagement distance for theater detection.
const ENGAGE_DIST: i32 = 3;
/// Radius of the local tactical arena cutout (11x11 hexes).
const ARENA_WINDOW: i32 = 5;
/// Maximum theaters searched in one turn.
const MAX_THEATERS: usize = 2;
/// Maximum friendly combat units searched per theater.
const MAX_THEATER_UNITS: usize = 7;
/// Default total arena rollout budget per turn.
const DEFAULT_BUDGET: usize = 140;
/// Screening CRN samples during coordinate descent (1 Hard-foe + 1 Sortie-foe).
const SCREEN_SAMPLES: usize = 2;
/// Search CRN samples for squad restarts and descent confirmation (2 Hard-foe + 2 Sortie-foe).
const SEARCH_SAMPLES: usize = 4;
/// Disjoint out-of-sample confirmation samples (6 Hard-foe + 6 Sortie-foe) to eliminate
/// winner's curse when deciding whether to override Hard's orders.
const CONFIRM_SAMPLES: usize = 12;
/// Rollout horizon in turns (Turn 1 candidate + Turn 2 strength-aware tactical continuation).
const HORIZON: u32 = 2;
/// Minimum Production-equivalent improvement over Hard on fresh confirmation seeds.
const MIN_GAIN: i64 = 20;
/// Maximum age (in turns) of remembered fog threats included in the arena.
const MAX_THREAT_AGE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TheaterKind {
    Defend,
    Attack,
    Field,
}

#[derive(Clone, Debug)]
struct Theater {
    kind: TheaterKind,
    center: Hex,
    city: Option<CityId>,
    enemy: PlayerId,
    units: Vec<UnitId>,
}

fn is_combat_unit(kind: UnitKind) -> bool {
    is_military(kind) && kind != UnitKind::Scout && !data::is_aircraft(kind)
}

fn most_common_owner(owners: impl Iterator<Item = PlayerId>) -> Option<PlayerId> {
    let mut counts: BTreeMap<PlayerId, usize> = BTreeMap::new();
    for o in owners {
        *counts.entry(o).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(id, n)| (*n, std::cmp::Reverse(*id)))
        .map(|(id, _)| id)
}

/// Detect active combat theaters strictly from `view` (Defend > Attack > Field).
fn find_theaters(view: &PlayerView) -> Vec<Theater> {
    let me = view.me;
    let mine: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| u.owner == me && is_combat_unit(u.kind))
        .collect();
    if mine.is_empty() {
        return Vec::new();
    }
    let enemies: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| {
            u.owner != me
                && !u.owner.is_barbarian()
                && view.at_war(me, u.owner)
                && is_combat_unit(u.kind)
        })
        .collect();

    let mut raw: Vec<(i32, Theater)> = Vec::new();

    // 1. Defend: own cities with visible enemy combat units within ENGAGE_DIST.
    for c in view.cities.iter().filter(|c| c.owner == me) {
        let near_foes: Vec<&UnitView> = enemies
            .iter()
            .copied()
            .filter(|e| e.pos.distance(c.pos) <= ENGAGE_DIST)
            .collect();
        if near_foes.is_empty() {
            continue;
        }
        let has_defender = mine.iter().any(|u| u.pos.distance(c.pos) <= ENGAGE_DIST);
        if !has_defender {
            continue;
        }
        let enemy = most_common_owner(near_foes.iter().map(|e| e.owner)).unwrap();
        let dmg_prio = (c.max_hp - c.hp).max(0) / 10;
        let prio = 10_000 + near_foes.len() as i32 * 100 + dmg_prio * 10 + c.population;
        raw.push((
            prio,
            Theater {
                kind: TheaterKind::Defend,
                center: c.pos,
                city: Some(c.id),
                enemy,
                units: Vec::new(),
            },
        ));
    }

    // 2. Attack: visible enemy cities (at war, non-barbarian) with a real attacking force
    // (>=2 combat units within ENGAGE_DIST, or >=1 if the city is already low-HP / capturable).
    for c in view.cities.iter().filter(|c| {
        c.visible && !c.owner.is_barbarian() && c.owner != me && view.at_war(me, c.owner)
    }) {
        let near_mine = mine
            .iter()
            .filter(|u| u.pos.distance(c.pos) <= ENGAGE_DIST)
            .count();
        if near_mine == 0 || (near_mine < 2 && c.hp > 50) {
            continue;
        }
        let close_mine = mine.iter().filter(|u| u.pos.distance(c.pos) <= 2).count();
        let dmg_prio = (c.max_hp - c.hp).max(0) / 10;
        let prio = 5_000 + close_mine as i32 * 120 + near_mine as i32 * 40 + dmg_prio * 15;
        raw.push((
            prio,
            Theater {
                kind: TheaterKind::Attack,
                center: c.pos,
                city: Some(c.id),
                enemy: c.owner,
                units: Vec::new(),
            },
        ));
    }

    // 3. Field: active multi-unit field clashes (>=2 friendly combat units within ENGAGE_DIST).
    for e in &enemies {
        if raw.iter().any(|(_, t)| t.center.distance(e.pos) <= 4) {
            continue;
        }
        let near_mine = mine
            .iter()
            .filter(|u| u.pos.distance(e.pos) <= ENGAGE_DIST)
            .count();
        if near_mine < 2 {
            continue;
        }
        let near_foes = enemies
            .iter()
            .filter(|o| o.pos.distance(e.pos) <= 2)
            .count();
        let prio = 1_000 + near_mine as i32 * 60 + near_foes as i32 * 40;
        raw.push((
            prio,
            Theater {
                kind: TheaterKind::Field,
                center: e.pos,
                city: None,
                enemy: e.owner,
                units: Vec::new(),
            },
        ));
    }

    raw.sort_by_key(|(prio, t)| (std::cmp::Reverse(*prio), t.center));

    // Deduplicate overlapping theaters (within 4 hexes of an already-chosen higher-priority one).
    let mut theaters: Vec<Theater> = Vec::new();
    for (_, t) in raw {
        if theaters.len() >= MAX_THEATERS {
            break;
        }
        if theaters.iter().any(|k| k.center.distance(t.center) <= 4) {
            continue;
        }
        theaters.push(t);
    }

    // Assign each friendly combat unit within ENGAGE_DIST to its closest theater.
    for u in &mine {
        if let Some(t) = theaters
            .iter_mut()
            .filter(|t| t.center.distance(u.pos) <= ENGAGE_DIST)
            .min_by_key(|t| (t.center.distance(u.pos), t.center))
        {
            t.units.push(u.id);
        }
    }

    // Sort units inside each theater: ranged/Siege first (ranged resolves before movement!),
    // then closest to center, then highest strength, then UnitId, and cap to MAX_THEATER_UNITS.
    let by_id: BTreeMap<UnitId, &UnitView> = mine.iter().map(|u| (u.id, *u)).collect();
    for t in &mut theaters {
        t.units.sort_by_key(|id| {
            let u = by_id[id];
            let is_ranged = u.ranged > 0;
            (
                !is_ranged,
                u.pos.distance(t.center),
                std::cmp::Reverse(u.strength.max(u.ranged)),
                u.id,
            )
        });
        t.units.truncate(MAX_THEATER_UNITS);
    }
    theaters.retain(|t| match t.kind {
        TheaterKind::Field => t.units.len() >= 2,
        TheaterKind::Attack | TheaterKind::Defend => !t.units.is_empty(),
    });
    theaters
}

/// Local tactical arena built strictly from `PlayerView`.
/// Offset `(c0, r0)` has even `r0` so odd-r hex adjacency is preserved identically.
#[derive(Clone)]
struct ViewArena {
    state: GameState,
    c0: i32,
    r0: i32,
}

impl ViewArena {
    fn from_view(view: &PlayerView, theater: &Theater, seed: u64) -> Self {
        let (cc, cr) = theater.center.to_offset();
        let span = 2 * ARENA_WINDOW + 1;
        let w = span.min(view.width);
        let c0 = (cc - ARENA_WINDOW).clamp(0, view.width - w);
        let mut r0 = (cr - ARENA_WINDOW).clamp(0, (view.height - span).max(0));
        r0 -= r0 & 1; // keep even row parity for odd-r coordinates
        let h = (span + 1).min(view.height - r0);

        let me = view.me;
        let inside = |p: Hex| {
            let (c, r) = p.to_offset();
            c >= c0 && c < c0 + w && r >= r0 && r < r0 + h
        };
        let shift = |p: Hex| {
            let (c, r) = p.to_offset();
            Hex::from_offset(c - c0, r - r0)
        };
        let enemy_team = view.team_of(theater.enemy);
        let is_hostile = |owner: PlayerId| {
            owner != me
                && !owner.is_barbarian()
                && view.team_of(owner) == enemy_team
                && view.at_war(me, owner)
        };
        let is_combatant = |owner: PlayerId| owner == me || is_hostile(owner);

        // Cities inside the window belonging to me or at-war enemies.
        let mut cities = FlatMap::new();
        for c in &view.cities {
            if is_combatant(c.owner) && inside(c.pos) {
                let mut city = determinize::city_from_view(c, view.turn, me);
                city.pos = shift(city.pos);
                city.grown_tiles = city
                    .grown_tiles
                    .iter()
                    .filter(|t| inside(**t))
                    .map(|t| shift(*t))
                    .collect();
                cities.insert(city.id, city);
            }
        }

        // Neutral/allied cities inside the window are treated as impassable so we never step in.
        let blocked_cities: BTreeSet<Hex> = view
            .cities
            .iter()
            .filter(|c| !is_combatant(c.owner) && inside(c.pos))
            .map(|c| c.pos)
            .collect();

        // Tiles: strictly from view.tiles. Unexplored tiles or closed neutral land -> Ocean.
        let mut map = Map::new(w, h, Terrain::Ocean);
        for r in 0..h {
            for c in 0..w {
                let real_c = c + c0;
                let real_r = r + r0;
                let real_hex = Hex::from_offset(real_c, real_r);
                let idx = (real_r * view.width + real_c) as usize;
                let tv = &view.tiles[idx];
                let tile = &mut map.tiles[(r * w + c) as usize];
                if let Some(terrain) = tv.terrain {
                    let closed_neutral = tv.owner.is_some_and(|o| !is_combatant(o))
                        || blocked_cities.contains(&real_hex);
                    if closed_neutral {
                        tile.terrain = Terrain::Ocean;
                    } else {
                        tile.terrain = terrain;
                        tile.owner = tv.owner.filter(|o| is_combatant(*o));
                        tile.road = tv.road;
                        tile.improved = tv.improvement.is_some();
                        tile.pillaged = tv.improvement.is_some_and(|imp| imp.pillaged);
                    }
                }
            }
        }
        map.roaded = map.tiles.iter().any(|t| t.road != 0);

        for city in cities.values() {
            if let Some(t) = map.get_mut(city.pos) {
                t.city = Some(city.id);
                t.owner = Some(city.owner);
            }
        }

        let mut setup = determinize::setup_for(view, seed);
        for ps in &mut setup.players {
            ps.name.clear();
        }
        setup.legacy_all_war = true;
        setup.barbarians = false;
        setup.width = w;
        setup.height = h;

        let mut s = blank_game(&setup, map);
        s.turn = view.turn;
        let my_techs: KindSet<_> = view.research.known.iter().copied().collect();
        let tiles_len = s.map.len();
        for p in &view.players {
            let alive = p.alive && is_combatant(p.id);
            let player = s.player_mut(p.id);
            player.alive = alive;
            player.name.clear();
            player.tile_memory.clear();
            if alive {
                player.techs = my_techs.clone();
                for i in 0..tiles_len {
                    player.explored.set(i);
                }
            } else {
                player.explored = legatum_core::bitset::BitSet::new(0);
            }
        }
        s.cities = cities;
        s.next_city_id = view.cities.iter().map(|c| c.id.0 + 1).max().unwrap_or(1);

        // Visible units belonging to combatants (non-aircraft).
        let mut occupied: BTreeSet<Hex> = BTreeSet::new();
        let mut next_unit = 1u32;
        for u in &view.units {
            next_unit = next_unit.max(u.id.0 + 1);
            if !is_combatant(u.owner) || !inside(u.pos) || data::is_aircraft(u.kind) {
                continue;
            }
            let mut unit = determinize::unit_from_view(u, view);
            unit.pos = shift(unit.pos);
            unit.goto = unit.goto.filter(|g| inside(*g)).map(shift);
            if unit.path.iter().all(|p| inside(*p)) {
                unit.path = unit.path.iter().map(|p| shift(*p)).collect();
            } else {
                unit.path.clear();
                unit.path_stop_on_block = false;
            }
            unit.automation = None;
            occupied.insert(unit.pos);
            s.units.insert(unit.id, unit);
        }

        // Recent remembered fog threats inside the window (on non-visible tiles).
        for o in &view.observed_threats {
            next_unit = next_unit.max(o.unit.0 + 1);
            if !is_hostile(o.owner)
                || !inside(o.pos)
                || view.turn.saturating_sub(o.seen_turn) > MAX_THREAT_AGE
                || s.units.contains_key(&o.unit)
                || !is_combat_unit(o.kind)
            {
                continue;
            }
            let (rc, rr) = o.pos.to_offset();
            if view.tiles[(rr * view.width + rc) as usize].visible {
                continue;
            }
            let pos = shift(o.pos);
            if occupied.contains(&pos) || s.map.move_cost(pos).is_none() {
                continue;
            }
            let unit = determinize::fresh_unit(&s, o.unit, o.owner, o.kind, pos);
            occupied.insert(pos);
            s.units.insert(o.unit, unit);
        }
        s.next_unit_id = next_unit;

        Self { state: s, c0, r0 }
    }

    fn to_arena(&self, h: Hex) -> Option<Hex> {
        let (c, r) = h.to_offset();
        let at = Hex::from_offset(c - self.c0, r - self.r0);
        self.state.map.contains(at).then_some(at)
    }

    fn to_real(&self, h: Hex) -> Hex {
        let (c, r) = h.to_offset();
        Hex::from_offset(c + self.c0, r + self.r0)
    }

    fn order_in(&self, o: &Order) -> Option<Order> {
        let mapped = match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if self.to_arena(*to).is_none() =>
            {
                Order::MoveUnit {
                    unit: *unit,
                    to: self.toward(*to)?,
                }
            }
            Order::MoveUnit { unit, to } => Order::MoveUnit {
                unit: *unit,
                to: self.to_arena(*to)?,
            },
            Order::MoveUnitPath {
                unit,
                to,
                path,
                stop_on_block,
            } => match path
                .iter()
                .map(|h| self.to_arena(*h))
                .collect::<Option<_>>()
            {
                Some(path) => Order::MoveUnitPath {
                    unit: *unit,
                    to: self.to_arena(*to)?,
                    path,
                    stop_on_block: *stop_on_block,
                },
                None => Order::MoveUnit {
                    unit: *unit,
                    to: self.to_arena(*to)?,
                },
            },
            Order::RangedAttack { unit, target } => Order::RangedAttack {
                unit: *unit,
                target: self.to_arena(*target)?,
            },
            Order::SleepUnit { .. } | Order::SkipUnit { .. } => o.clone(),
            _ => return None,
        };
        order_unit(&mapped)
            .is_some_and(|u| self.state.units.contains_key(&u))
            .then_some(mapped)
    }

    fn order_out(&self, o: &Order) -> Order {
        match o {
            Order::MoveUnit { unit, to } => Order::MoveUnit {
                unit: *unit,
                to: self.to_real(*to),
            },
            Order::RangedAttack { unit, target } => Order::RangedAttack {
                unit: *unit,
                target: self.to_real(*target),
            },
            other => other.clone(),
        }
    }

    /// Whether an arena order can stand in the real game. The arena turns closed neutral land
    /// into Ocean and gives every unit its moves back, so a shot can look clear there that the
    /// core refuses: fired from closed foreign land, across a neutral Forest or Mountains, or by
    /// a unit with no moves left this turn. Shots are checked on the real view.
    fn shot_ok(&self, view: &PlayerView, o: &Order) -> bool {
        let Order::RangedAttack { unit, target } = *o else {
            return true;
        };
        view.units
            .iter()
            .find(|u| u.id == unit)
            .is_none_or(|u| u.moves_left > 0 && ranged_shot_clear(view, u, self.to_real(target)))
    }

    fn toward(&self, real: Hex) -> Option<Hex> {
        self.state
            .map
            .hexes()
            .filter(|h| self.state.map.move_cost(*h).is_some())
            .filter(|h| !self.state.units.values().any(|u| u.pos == *h))
            .min_by_key(|h| (self.to_real(*h).distance(real), *h))
    }
}

/// Lightweight city healing matching `legatum_core::rules::cities::heal_cities` without running
/// economy/production/growth. Called right after `play_tactical_turn` (when `state.turn` has
/// just been incremented, so `prev_turn = state.turn - 1`).
fn heal_arena_cities(state: &mut GameState) {
    let prev_turn = state.turn.saturating_sub(1);
    let ids: Vec<CityId> = state.cities.keys().copied().collect();
    for id in ids {
        let c = &state.cities[&id];
        if c.hp >= data::CITY_HP || c.last_attacked_turn == Some(prev_turn) {
            continue;
        }
        let cpos = c.pos;
        let cowner = c.owner;
        let adjacent_enemy = state.units.values().any(|u| {
            u.owner != cowner
                && is_military(u.kind)
                && !data::is_aircraft(u.kind)
                && u.pos.distance(cpos) == 1
        });
        if !adjacent_enemy {
            let city = state.cities.get_mut(&id).expect("city exists");
            city.hp = (city.hp + data::CITY_HEAL).min(data::CITY_HP);
        }
    }
}

/// Ultra-fast continuation policy directly on `&GameState` (zero `PlayerView` allocation!).
/// Focus-fires low-HP enemies, breaches/storms target cities, holds threatened garrisons, and
/// advances melee units toward the objective so multi-turn sieges play out realistically.
fn fast_tactical_orders_state(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
) -> Vec<Order> {
    let faction = state.player(me).faction;
    let foes: Vec<(UnitId, Hex, i32, i32)> = state
        .units
        .values()
        .filter(|u| u.owner != me && is_combat_unit(u.kind))
        .map(|u| {
            let f = state.player(u.owner).faction;
            let st = data::unit_stats_for(f, u.kind);
            (u.id, u.pos, u.hp, st.strength.max(1))
        })
        .collect();
    let enemy_city = target_city
        .and_then(|id| state.cities.get(&id))
        .filter(|c| c.owner != me)
        .map(|c| (c.pos, c.hp));
    let own_cities: Vec<Hex> = state
        .cities
        .values()
        .filter(|c| c.owner == me)
        .map(|c| c.pos)
        .collect();
    let occupied: Vec<Hex> = state.units.values().map(|u| u.pos).collect();
    let knows_steel = state.player(me).techs.contains(&TechId::Steel);

    let mut out = Vec::new();
    let mut est_city_dmg = 0i32;

    // Pass 1: Ranged units.
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && is_combat_unit(u.kind))
    {
        let stats = data::unit_stats_for(faction, u.kind);
        if stats.ranged <= 0
            || state
                .map
                .get(u.pos)
                .is_some_and(|t| t.terrain == legatum_core::Terrain::Coast)
        {
            continue;
        }
        let walled_garrison = own_cities.contains(&u.pos)
            && state
                .cities
                .values()
                .any(|c| c.owner == me && c.pos == u.pos && c.wall_tier() > 0);
        let can_fire = |target| {
            u.pos.distance(target) <= stats.range
                && legatum_core::los::ranged_clear_with_tech(
                    u.kind,
                    knows_steel,
                    walled_garrison,
                    u.pos,
                    target,
                    |h| state.map.get(h).map(|t| t.terrain),
                )
        };
        let low_foe = foes
            .iter()
            .filter(|&&(_, pos, _, _)| can_fire(pos))
            .min_by_key(|&&(id, _, hp, _)| (hp, id));
        if let Some(&(_, fpos, fhp, _)) = low_foe
            && fhp <= 40
        {
            out.push(Order::RangedAttack {
                unit: u.id,
                target: fpos,
            });
            continue;
        }
        if let Some((cpos, _)) = enemy_city
            && can_fire(cpos)
        {
            est_city_dmg += (stats.ranged * 2 / 3).max(15);
            out.push(Order::RangedAttack {
                unit: u.id,
                target: cpos,
            });
            continue;
        }
        if let Some(&(_, fpos, _, _)) = low_foe {
            out.push(Order::RangedAttack {
                unit: u.id,
                target: fpos,
            });
        }
    }

    // Pass 2: Melee units (strength-aware attacks, breach/storm, hold garrison, or advance).
    let mut claimed: Vec<Hex> = Vec::new();
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && is_combat_unit(u.kind))
    {
        let stats = data::unit_stats_for(faction, u.kind);
        if stats.ranged > 0 && !crate::composition::charges(u.kind) {
            continue;
        }
        if stats.ranged > 0 && out.iter().any(|o| order_unit(o) == Some(u.id)) {
            continue;
        }
        let moves = data::unit_moves_for(faction, u.kind).max(1);
        let my_str = stats.strength.max(1);

        // Garrison in own threatened city holds the city.
        if own_cities.contains(&u.pos)
            && foes
                .iter()
                .any(|&(_, fpos, _, _)| fpos.distance(u.pos) <= 3)
        {
            out.push(Order::SkipUnit { unit: u.id });
            continue;
        }

        // Storm enemy city only if breachable or very low HP with healthy attacker.
        if let Some((cpos, chp)) = enemy_city
            && u.pos.distance(cpos) <= moves
            && (chp <= est_city_dmg || (u.hp >= 65 && chp <= 45))
        {
            out.push(Order::MoveUnit {
                unit: u.id,
                to: cpos,
            });
            continue;
        }

        // Attack lowest-HP reachable enemy only at reasonable strength-adjusted odds.
        if let Some(&(_, fpos, _, _)) = foes
            .iter()
            .filter(|&&(_, fpos, fhp, fstr)| {
                fpos.distance(u.pos) <= moves
                    && (fhp <= 30 || my_str * u.hp * 100 >= fstr * fhp * 70)
            })
            .min_by_key(|&&(id, _, hp, _)| (hp, id))
        {
            out.push(Order::MoveUnit {
                unit: u.id,
                to: fpos,
            });
            continue;
        }

        // Otherwise advance 1 step toward objective (enemy city or nearest foe).
        let goal = enemy_city.map(|(p, _)| p).or_else(|| {
            foes.iter()
                .min_by_key(|&&(id, p, _, _)| (p.distance(u.pos), id))
                .map(|&(_, p, _, _)| p)
        });
        if let Some(goal) = goal
            && u.hp >= 45
        {
            let cur_d = u.pos.distance(goal);
            if let Some(step) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    state.map.move_cost(*n).is_some()
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && n.distance(goal) < cur_d
                })
                .min_by_key(|n| (n.distance(goal), *n))
            {
                claimed.push(step);
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: step,
                });
            }
        }
    }
    out
}

/// Tactical unit preservation & veteran-valuation weights derived from `DecisionParams`.
#[derive(Clone, Copy, Debug)]
struct PreservationWeights {
    own_loss_pct: i64,
    veteran_value_pct: i64,
    celt_sack_score: bool,
}

impl PreservationWeights {
    fn from_decisions(d: &crate::DecisionParams) -> Self {
        Self {
            own_loss_pct: i64::from(d.unit_preservation.max(100)),
            veteran_value_pct: i64::from(d.veteran_value_percent.max(0)),
            celt_sack_score: d.celt_sack_score > 0,
        }
    }

    fn effective_cost(self, base_cost: i32, level: u8) -> i64 {
        i64::from(base_cost.max(1)) * (100 + i64::from(level) * self.veteran_value_pct) / 100
    }
}

/// Tactical evaluation of an arena rollout outcome in Production-equivalent points.
/// When `value_ctx` is `Some` (Layer 3 `SearchConfig::value_fn`), adds a calibrated
/// win-probability bonus from the arena's net city, population, capital, and army deltas.
#[allow(clippy::too_many_arguments)]
fn score_arena(
    start: &GameState,
    end: &GameState,
    me: PlayerId,
    theater: &Theater,
    center_arena: Hex,
    decided_turn: Option<u32>,
    value_ctx: Option<&super::value_fn::PositionFeatures>,
    preservation: PreservationWeights,
) -> i64 {
    let mut total = 0i64;
    let early_turns = i64::from(HORIZON + 1 - decided_turn.unwrap_or(HORIZON + 1).min(HORIZON + 1));

    let mut d_own_cities = 0i32;
    let mut d_own_pop = 0i32;
    let mut d_enemy_cities = 0i32;
    let mut d_capitals_pts = 0i32;
    let mut d_own_army = 0i32;
    let mut d_enemy_army = 0i32;

    // 1. City ownership changes (captures and losses).
    let my_faction = start.player(me).faction;
    for c in start.cities.values() {
        let was_mine = c.owner == me;
        let now_city = end.cities.get(&c.id);
        let now_owner = now_city.map(|e| e.owner);
        let now_mine = now_owner == Some(me);
        let is_target = Some(c.id) == theater.city;
        let mongol_unwalled = my_faction == legatum_core::Faction::Mongols
            && !legatum_core::data::has_building(&c.buildings, legatum_core::BuildingKind::Walls);
        if !was_mine && now_mine {
            let base = if is_target { 600 } else { 520 } + 80 * i64::from(c.population);
            total += base + early_turns * 60;
            d_own_cities += 1;
            d_own_pop += c.population;
            d_enemy_cities -= 1;
            if c.original_capital {
                d_capitals_pts += 250;
            }
        } else if !was_mine
            && now_owner.is_none()
            && preservation.celt_sack_score
            && my_faction == legatum_core::Faction::Celts
        {
            // Celts sack non-capitals on capture (`celt_sack_score > 0`); reward the city kill.
            let base = if is_target { 520 } else { 440 } + 70 * i64::from(c.population);
            total += base + early_turns * 60;
            d_enemy_cities -= 1;
        } else if was_mine && !now_mine {
            let base = if is_target { 750 } else { 650 }
                + 100 * i64::from(c.population)
                + if mongol_unwalled { 250 } else { 0 };
            total -= base + early_turns * 60;
            d_own_cities -= 1;
            d_own_pop -= c.population;
            d_enemy_cities += 1;
            if c.original_capital {
                d_capitals_pts -= 250;
            }
        } else if is_target {
            let hp_delta = i64::from(c.hp - now_city.map_or(0, |e| e.hp));
            let walls_delta = now_city.map_or(0, |e| i64::from(e.walls_damage - c.walls_damage));
            match theater.kind {
                TheaterKind::Attack => total += hp_delta / 2 + walls_delta,
                TheaterKind::Defend => {
                    let (hp_mult, min_hp, gar_bonus) = if mongol_unwalled {
                        (3, 25, 120)
                    } else {
                        (2, 40, 40)
                    };
                    total -= hp_delta * hp_mult + walls_delta;
                    if end
                        .units
                        .values()
                        .any(|u| u.owner == me && u.pos == c.pos && u.hp >= min_hp)
                    {
                        total += gar_bonus;
                    }
                }
                TheaterKind::Field => {}
            }
        }
    }

    // 2. Unit kills & HP deltas (veteran-adjusted Production cost + asymmetric own-loss preservation).
    for u in start.units.values().filter(|u| is_combat_unit(u.kind)) {
        let u_faction = start.player(u.owner).faction;
        let stats = data::unit_stats_for(u_faction, u.kind);
        let u_level = legatum_core::rules::promotion::level_for_rules(
            start.setup.rule_experiments.faction_rules_off,
            u_faction,
            u.xp,
        );
        let cost = preservation.effective_cost(stats.cost, u_level);
        let army_val = stats.strength.max(stats.ranged) * 10;
        let end_u = end.units.get(&u.id).filter(|e| e.owner == u.owner);
        if u.owner == me {
            match end_u {
                None => {
                    total -= (cost + 25) * preservation.own_loss_pct / 100;
                    d_own_army -= army_val;
                }
                Some(e) => {
                    let hp_lost = i64::from(u.hp - e.hp);
                    total -= (cost * hp_lost * 75 / (i64::from(data::UNIT_HP) * 100))
                        * preservation.own_loss_pct
                        / 100;
                    d_own_army -= army_val * (u.hp - e.hp) / data::UNIT_HP;
                    // Small positional progress incentive on Attack so units don't stall.
                    if theater.kind == TheaterKind::Attack {
                        let progress =
                            i64::from(u.pos.distance(center_arena) - e.pos.distance(center_arena));
                        total += progress * 4;
                    }
                }
            }
        } else {
            match end_u {
                None => {
                    total += cost + 25;
                    d_enemy_army -= army_val;
                }
                Some(e) => {
                    let hp_lost = i64::from(u.hp - e.hp);
                    total += cost * hp_lost * 75 / (i64::from(data::UNIT_HP) * 100);
                    d_enemy_army -= army_val * (u.hp - e.hp) / data::UNIT_HP;
                }
            }
        }
    }

    if let Some(base_feats) = value_ctx {
        total += super::value_fn::tactical_calibration_bonus(
            base_feats,
            d_own_cities,
            d_own_pop,
            d_own_army,
            d_enemy_cities,
            d_enemy_army,
            d_capitals_pts,
        );
    }

    total
}

/// Precomputed Turn-1 opponent responses (simultaneous-turn: independent of our Turn-1 orders).
struct PrecomputedFoes {
    hard: BTreeMap<PlayerId, Vec<Order>>,
    sortie: BTreeMap<PlayerId, Vec<Order>>,
}

fn precompute_foes(
    arena: &GameState,
    public: &legatum_core::PublicView,
    me: PlayerId,
    theater: &Theater,
    seed: u64,
) -> PrecomputedFoes {
    let mut hard = BTreeMap::new();
    let mut sortie = BTreeMap::new();
    let foe_target = match theater.kind {
        TheaterKind::Defend => theater.city,
        _ => None,
    };
    for p in arena.players.iter().filter(|p| p.alive && p.id != me) {
        let view = legatum_core::tactical_view(arena, p.id, public);
        let b = ScriptedBrain::with_difficulty(
            p.faction,
            Rng::derive(seed, &[JOINT_STREAM, 1, p.id.0 as u64]).next_u64(),
            p.id,
            AiDifficulty::Hard,
        );
        hard.insert(p.id, b.tactical_orders(&view, foe_target));
        sortie.insert(p.id, fast_tactical_orders_state(arena, p.id, foe_target));
    }
    PrecomputedFoes { hard, sortie }
}

/// Reset a tactical arena scratch `GameState` to match `src` (with `dice_seed` set)
/// while reusing heap allocations for `map.tiles`, `players`, `units`, and `cities`.
/// Exhaustively destructures `GameState`, `Map`, and `Player` so newly added fields
/// fail to compile until handled here.
fn reset_arena_state(dst: &mut GameState, src: &GameState, dice_seed: u64) {
    let GameState {
        dice_seed: src_dice_seed,
        wonders_discovered,
        barbarians,
        diplomacy,
        setup: _,
        turn,
        map,
        players,
        units,
        cities,
        next_unit_id,
        next_city_id,
        winner,
        finished,
        continued_after_victory,
        vp_holds,
        era_firsts,
        aircraft,
        air_recons,
        air_contacts,
        history,
    } = src;
    let legatum_core::state::Map {
        width: _,
        height: _,
        tiles,
        road_hub,
        roaded,
        .. // crate-private `sight` cache is shared across clones of the arena map
    } = map;
    dst.dice_seed = *src_dice_seed;
    dst.turn = *turn;
    dst.map.tiles.clone_from(tiles);
    dst.map.road_hub = *road_hub;
    dst.map.roaded = *roaded;
    dst.units.clone_from(units);
    dst.cities.clone_from(cities);
    dst.next_unit_id = *next_unit_id;
    dst.next_city_id = *next_city_id;
    dst.winner = *winner;
    dst.finished = *finished;
    dst.continued_after_victory = *continued_after_victory;
    if dst.wonders_discovered != *wonders_discovered {
        dst.wonders_discovered.clone_from(wonders_discovered);
    }
    if dst.vp_holds != *vp_holds {
        dst.vp_holds.clone_from(vp_holds);
    }
    if dst.era_firsts != *era_firsts {
        dst.era_firsts.clone_from(era_firsts);
    }
    if dst.aircraft != *aircraft {
        dst.aircraft.clone_from(aircraft);
    }
    if dst.air_recons != *air_recons {
        dst.air_recons.clone_from(air_recons);
    }
    if dst.air_contacts != *air_contacts {
        dst.air_contacts.clone_from(air_contacts);
    }
    if dst.history != *history {
        dst.history.clone_from(history);
    }
    if dst.barbarians != *barbarians {
        dst.barbarians.clone_from(barbarians);
    }
    if dst.diplomacy != *diplomacy {
        dst.diplomacy.clone_from(diplomacy);
    }
    for (dp, sp) in dst.players.iter_mut().zip(players) {
        if !sp.alive && !dp.alive {
            continue;
        }
        let legatum_core::state::Player {
            id: _,
            name: _,
            faction: _,
            team: _,
            is_human: _,
            alive,
            gold,
            science_stored,
            science_conversion,
            researching,
            research_queue,
            research_goal,
            techs,
            explored,
            tile_memory,
            observed_threats,
            failed_city_sites,
            campaigns,
            ruins_explored,
            settlers_trained,
            military_purchases,
            science_history,
            power_history,
            decadence_percent,
            fight,
            eras,
            great_work_completed,
            great_work_holder,
            faction_goal_done,
            faction_goal_reached_before,
            goal_holder,
            hall_city,
            diwan_city,
            colonia_city,
            tomb_work,
            tomb_turns,
            tomb_city,
            scorched_earth_used,
            free_techs_pending,
            free_techs_from,
            free_techs_captured,
            free_techs_pool,
            veterans_retired,
            sakoku_turns,
            goal_rule,
            supply,
            treatise,
            food_tribute,
            levy,
            cities_bought,
            wild_called_turn,
        } = sp;
        dp.alive = *alive;
        dp.gold = *gold;
        dp.science_stored = *science_stored;
        dp.science_conversion = *science_conversion;
        dp.researching = *researching;
        dp.research_goal = *research_goal;
        dp.techs = techs.clone();
        dp.ruins_explored = *ruins_explored;
        dp.settlers_trained = *settlers_trained;
        dp.military_purchases = *military_purchases;
        dp.decadence_percent = *decadence_percent;
        dp.fight = *fight;
        dp.great_work_completed = *great_work_completed;
        dp.great_work_holder = *great_work_holder;
        dp.faction_goal_done = *faction_goal_done;
        dp.faction_goal_reached_before = *faction_goal_reached_before;
        dp.goal_holder = *goal_holder;
        dp.hall_city = *hall_city;
        dp.diwan_city = *diwan_city;
        dp.colonia_city = *colonia_city;
        dp.tomb_work = *tomb_work;
        dp.tomb_turns = *tomb_turns;
        dp.tomb_city = *tomb_city;
        dp.scorched_earth_used = *scorched_earth_used;
        dp.free_techs_pending = *free_techs_pending;
        dp.free_techs_from = *free_techs_from;
        dp.free_techs_captured = *free_techs_captured;
        dp.free_techs_pool = free_techs_pool.clone();
        dp.veterans_retired = *veterans_retired;
        dp.sakoku_turns = *sakoku_turns;
        dp.goal_rule = *goal_rule;
        dp.cities_bought = *cities_bought;
        dp.wild_called_turn = *wild_called_turn;
        if dp.explored != *explored {
            dp.explored.clone_from(explored);
        }
        if dp.tile_memory != *tile_memory {
            dp.tile_memory.clone_from(tile_memory);
        }
        if !dp.research_queue.is_empty() || !research_queue.is_empty() {
            dp.research_queue.clone_from(research_queue);
        }
        if !dp.observed_threats.is_empty() || !observed_threats.is_empty() {
            dp.observed_threats.clone_from(observed_threats);
        }
        if !dp.failed_city_sites.is_empty() || !failed_city_sites.is_empty() {
            dp.failed_city_sites.clone_from(failed_city_sites);
        }
        if !dp.campaigns.is_empty() || !campaigns.is_empty() {
            dp.campaigns.clone_from(campaigns);
        }
        if !dp.science_history.is_empty() || !science_history.is_empty() {
            dp.science_history.clone_from(science_history);
        }
        if !dp.power_history.is_empty() || !power_history.is_empty() {
            dp.power_history.clone_from(power_history);
        }
        if !dp.eras.is_empty() || !eras.is_empty() {
            dp.eras.clone_from(eras);
        }
        if !dp.supply.is_empty() || !supply.is_empty() {
            dp.supply.clone_from(supply);
        }
        if dp.treatise != *treatise {
            dp.treatise.clone_from(treatise);
        }
        if dp.food_tribute != *food_tribute {
            dp.food_tribute.clone_from(food_tribute);
        }
        if dp.levy != *levy {
            dp.levy.clone_from(levy);
        }
    }
    debug_assert_eq!(dst, src, "arena scratch reset diverged from arena state");
    dst.dice_seed = Some(dice_seed);
}

/// One theater's rollouts: the fixed inputs, and the scores already worked out.
struct Rollouts<'a> {
    arena: &'a GameState,
    scratch: Option<GameState>,
    my_orders: Vec<Order>,
    me: PlayerId,
    theater: &'a Theater,
    center_arena: Hex,
    base_other: &'a [Order],
    foes: &'a PrecomputedFoes,
    value_ctx: Option<&'a super::value_fn::PositionFeatures>,
    preservation: PreservationWeights,
    /// Per candidate (`unit_orders`), its scores so far.
    known: Vec<(Vec<Order>, Vec<KnownScore>)>,
}

struct KnownScore {
    /// Which Turn-1 foe response it met.
    sortie: bool,
    /// The dice seed it holds for; `None` when the rollout drew no lots, so it holds for all.
    seed: Option<u64>,
    score: i64,
}

impl Rollouts<'_> {
    /// Play `unit_orders` (combined with `base_other`) out against one foe response and score.
    fn play(&mut self, unit_orders: &[Order], sortie: bool, dice_seed: u64) -> i64 {
        let (me, theater) = (self.me, self.theater);
        let foe_t1 = if sortie {
            &self.foes.sortie
        } else {
            &self.foes.hard
        };
        let s = match &mut self.scratch {
            Some(s) => {
                reset_arena_state(s, self.arena, dice_seed);
                s
            }
            slot => {
                let mut fresh = self.arena.clone();
                fresh.dice_seed = Some(dice_seed);
                slot.insert(fresh)
            }
        };
        self.my_orders.clear();
        self.my_orders.extend_from_slice(self.base_other);
        self.my_orders.extend_from_slice(unit_orders);
        let my_target = match theater.kind {
            TheaterKind::Attack => theater.city,
            _ => None,
        };
        let foe_target = match theater.kind {
            TheaterKind::Defend => theater.city,
            _ => None,
        };
        let mut decided = None;
        for t in 1..=HORIZON {
            let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
            if t == 1 {
                orders.insert(me, self.my_orders.clone());
                for (pid, fo) in foe_t1 {
                    orders.insert(*pid, fo.clone());
                }
            } else {
                orders.insert(me, fast_tactical_orders_state(s, me, my_target));
                for p in s.players.iter().filter(|p| p.alive && p.id != me) {
                    orders.insert(p.id, fast_tactical_orders_state(s, p.id, foe_target));
                }
            }
            play_tactical_turn(s, &orders);
            heal_arena_cities(s);

            if let Some(cid) = theater.city {
                let owner = s.cities.get(&cid).map(|c| c.owner);
                let done = match theater.kind {
                    TheaterKind::Attack => owner == Some(me) || owner.is_none(),
                    TheaterKind::Defend => owner != Some(me),
                    TheaterKind::Field => false,
                };
                if done {
                    decided = Some(t);
                    break;
                }
            }
        }
        score_arena(
            self.arena,
            s,
            me,
            theater,
            self.center_arena,
            decided,
            self.value_ctx,
            self.preservation,
        )
    }

    /// The score of one candidate on sample `i` (even samples meet the Hard foe, odd ones the
    /// sortie). Combat has no dice, so most rollouts never read the seed and one answers for
    /// every seed; the search also asks for the same candidate again and again.
    fn score(&mut self, unit_orders: &[Order], i: usize, dice_seed: u64) -> i64 {
        let sortie = i % 2 == 1;
        let at = self
            .known
            .iter()
            .position(|(orders, _)| orders == unit_orders);
        let found = at.and_then(|at| {
            self.known[at]
                .1
                .iter()
                .find(|k| k.sortie == sortie && k.seed.is_none_or(|s| s == dice_seed))
                .map(|k| k.score)
        });
        if let Some(score) = found
            && !cfg!(debug_assertions)
        {
            return score;
        }
        let reads = legatum_core::dice_reads();
        let score = self.play(unit_orders, sortie, dice_seed);
        let seed = (legatum_core::dice_reads() != reads).then_some(dice_seed);
        if let Some(found) = found {
            debug_assert_eq!(found, score, "reused rollout score");
            return found;
        }
        let entry = KnownScore {
            sortie,
            seed,
            score,
        };
        match at {
            Some(at) => self.known[at].1.push(entry),
            None => self.known.push((unit_orders.to_vec(), vec![entry])),
        }
        score
    }

    /// Mean score of a candidate Turn-1 order vector on the first `n_samples` CRN seeds. A known
    /// score still spends budget, so the budget counts samples, not playouts.
    fn eval(
        &mut self,
        unit_orders: &[Order],
        seeds: &[u64],
        n_samples: usize,
        budget_left: &mut usize,
    ) -> i64 {
        let count = n_samples.min(seeds.len()).min(*budget_left);
        if count == 0 {
            return i64::MIN;
        }
        *budget_left -= count;
        let sum: i64 = seeds
            .iter()
            .take(count)
            .enumerate()
            .map(|(i, &seed)| self.score(unit_orders, i, seed))
            .sum();
        sum / count as i64
    }
}

/// Threat score for prioritizing enemy targets (Siege/ranged/high-strength/adjacent-to-our-city).
fn threat_score(e: &UnitView, theater: &Theater) -> i32 {
    let mut s = e.strength.max(e.ranged) * 3;
    if e.ranged > 0 {
        s += 40;
    }
    if data::siege_city_bonus(e.kind) > 0 {
        s += 60;
    }
    if theater.kind == TheaterKind::Defend && e.pos.distance(theater.center) <= 2 {
        s += 60;
    }
    s += (100 - e.hp) / 3;
    s
}

/// Focused legal tactical portfolio for one theater unit (in arena coordinates).
#[allow(clippy::too_many_arguments)]
fn unit_portfolio(
    arena: &ViewArena,
    arena_view: &PlayerView,
    real_view: &PlayerView,
    unit: UnitId,
    theater: &Theater,
    hard_order: &Order,
    pinned: bool,
    preservation: PreservationWeights,
) -> Vec<Order> {
    let Some(u) = arena_view.units.iter().find(|u| u.id == unit) else {
        return vec![hard_order.clone()];
    };
    let faction = arena.state.player(u.owner).faction;
    let mut out: Vec<Order> = Vec::with_capacity(8);
    let mut push_unique = |o: Order| {
        if !out.contains(&o) {
            out.push(o);
        }
    };

    push_unique(hard_order.clone());

    let foes: Vec<&UnitView> = arena_view
        .units
        .iter()
        .filter(|e| e.owner != u.owner && arena_view.at_war(u.owner, e.owner))
        .collect();
    let enemy_city = theater
        .city
        .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
        .filter(|c| arena_view.at_war(u.owner, c.owner));
    let own_city = theater
        .city
        .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
        .filter(|c| c.owner == u.owner);

    // 1. Ranged attack options (target city, lowest-HP foe, highest-threat foe).
    if u.ranged > 0 {
        if let Some(c) = enemy_city
            && c.pos.distance(u.pos) <= u.range
            && forecast_attack_mode_quiet(arena_view, unit, c.pos, AttackMode::Ranged).is_some()
        {
            push_unique(Order::RangedAttack {
                unit,
                target: c.pos,
            });
        }
        if let Some(low) = foes
            .iter()
            .filter(|e| e.pos.distance(u.pos) <= u.range)
            .filter(|e| {
                forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged).is_some()
            })
            .min_by_key(|e| (e.hp, e.id))
        {
            push_unique(Order::RangedAttack {
                unit,
                target: low.pos,
            });
        }
        if let Some(hi) = foes
            .iter()
            .filter(|e| e.pos.distance(u.pos) <= u.range)
            .filter(|e| {
                forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged).is_some()
            })
            .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
        {
            push_unique(Order::RangedAttack {
                unit,
                target: hi.pos,
            });
        }
    }

    // 2. Melee attacks & movement (only if not occupation-locked or garrison-pinned).
    if !pinned {
        let moves = data::unit_moves_for(faction, u.kind).max(1);
        let charges = u.ranged == 0 || crate::composition::charges(u.kind);
        if charges {
            if let Some(c) = enemy_city
                && c.pos.distance(u.pos) <= moves
                && forecast_attack_mode_quiet(arena_view, unit, c.pos, AttackMode::Melee).is_some()
            {
                push_unique(Order::MoveUnit { unit, to: c.pos });
            }
            if let Some(low) = foes
                .iter()
                .filter(|e| e.pos.distance(u.pos) <= moves)
                .filter(|e| {
                    forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Melee)
                        .is_some_and(|f| f.win_chance >= 35 || (e.hp <= 35 && f.win_chance >= 20))
                })
                .min_by_key(|e| (e.hp, e.id))
            {
                push_unique(Order::MoveUnit { unit, to: low.pos });
            }
            if let Some(hi) = foes
                .iter()
                .filter(|e| e.pos.distance(u.pos) <= moves)
                .filter(|e| {
                    forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Melee)
                        .is_some_and(|f| f.win_chance >= 40)
                })
                .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
            {
                push_unique(Order::MoveUnit { unit, to: hi.pos });
            }
        }

        // Reachable empty passable tiles within 1 turn's moves.
        let occupied: BTreeSet<Hex> = arena_view.units.iter().map(|o| o.pos).collect();
        let enemy_cities: BTreeSet<Hex> = arena_view
            .cities
            .iter()
            .filter(|c| arena_view.at_war(u.owner, c.owner))
            .map(|c| c.pos)
            .collect();
        let mut dist_cost: BTreeMap<Hex, i32> = BTreeMap::from([(u.pos, 0)]);
        let mut frontier = vec![u.pos];
        while let Some(at) = frontier.pop() {
            let spent = dist_cost[&at];
            if spent >= moves {
                continue;
            }
            for n in at.neighbors() {
                let Some(step) = arena.state.map.move_cost(n) else {
                    continue;
                };
                if occupied.contains(&n) || enemy_cities.contains(&n) {
                    continue;
                }
                let real_n = arena.to_real(n);
                if real_view.cities.iter().any(|c| {
                    c.pos == real_n && c.owner != u.owner && !real_view.at_war(u.owner, c.owner)
                }) {
                    continue;
                }
                let next = spent + step;
                if dist_cost.get(&n).is_none_or(|c| next < *c) {
                    dist_cost.insert(n, next);
                    frontier.push(n);
                }
            }
        }

        let center_arena = arena.to_arena(theater.center).unwrap_or(u.pos);
        let my_faction = arena.state.players[u.owner.0 as usize].faction;
        let terrain_def = |h: Hex| -> i32 {
            arena.state.map.get(h).map_or(0, |t| {
                legatum_core::data::terrain_defense_rules(
                    arena.state.setup.rule_experiments.faction_rules_off,
                    my_faction,
                    t.terrain,
                )
            })
        };

        // Garrison swap: if defending and our city is empty & reachable, offer moving into it.
        // Unwalled Mongol cities need even wounded units (hp >= 25) to prevent instant capture.
        let garrison_min_hp = if my_faction == legatum_core::Faction::Mongols
            && own_city.is_some_and(|oc| !oc.walls)
        {
            25
        } else {
            50
        };
        if let Some(oc) = own_city
            && u.pos != oc.pos
            && u.hp >= garrison_min_hp
            && dist_cost.contains_key(&oc.pos)
        {
            push_unique(Order::MoveUnit { unit, to: oc.pos });
        }

        // Best advance tile closer to objective/center (preferring defense terrain).
        let cur_dist = u.pos.distance(center_arena);
        if let Some(&adv) = dist_cost
            .keys()
            .filter(|h| **h != u.pos && h.distance(center_arena) < cur_dist)
            .min_by_key(|h| {
                (
                    h.distance(center_arena),
                    std::cmp::Reverse(terrain_def(**h)),
                    **h,
                )
            })
        {
            push_unique(Order::MoveUnit { unit, to: adv });
        }

        // Best retreat/safe tile (graded smoothly with preservation/veteran weights, or ranged adjacent to melee).
        let adj_enemy = foes.iter().any(|e| e.pos.distance(u.pos) == 1);
        let pres_bonus = ((preservation.own_loss_pct - 100) / 4).clamp(0, 20) as i32;
        let vet_bonus =
            ((i64::from(u.level) * preservation.veteran_value_pct) / 7).clamp(0, 15) as i32;
        let retreat_hp = 50 + pres_bonus + vet_bonus;
        if u.hp < retreat_hp || (u.ranged > 0 && adj_enemy) {
            let safety = |h: Hex| foes.iter().map(|e| e.pos.distance(h)).min().unwrap_or(99);
            if let Some(&ret) = dist_cost
                .keys()
                .filter(|h| **h != u.pos && safety(**h) > safety(u.pos))
                .max_by_key(|h| (safety(**h), terrain_def(**h), std::cmp::Reverse(**h)))
            {
                push_unique(Order::MoveUnit { unit, to: ret });
            }
        }
    }

    // 3. Hold / Fortify (and Heal if critically wounded).
    // Never stall a healthy unit that Hard ordered to march/reposition (non-attack MoveUnit)
    // into a passive SkipUnit: a short-horizon local arena cannot see the macro destination
    // (e.g. reinforcing a threatened city 4 hexes away).
    let hard_is_non_attack_move = match hard_order {
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
            !foes.iter().any(|e| e.pos == *to) && !enemy_city.is_some_and(|c| c.pos == *to)
        }
        _ => false,
    };
    let heal_hp = 55 + ((preservation.own_loss_pct - 100) / 4).clamp(0, 20) as i32;
    if !hard_is_non_attack_move || u.hp <= 45 {
        push_unique(Order::SkipUnit { unit });
        if u.hp < heal_hp {
            push_unique(Order::SleepUnit {
                unit,
                until_healed: true,
            });
        }
    }

    out
}

/// Build squad-level coherent restarts for `theater.units` (in arena coordinates).
/// Index 0 is always `hard_unit_orders`.
fn squad_restarts(
    arena: &ViewArena,
    arena_view: &PlayerView,
    theater: &Theater,
    hard_unit_orders: &[Order],
    pinned_units: &BTreeSet<UnitId>,
    fixed_units: &BTreeSet<UnitId>,
) -> Vec<(&'static str, Vec<Order>)> {
    let me = arena_view.me;
    let faction = arena.state.player(me).faction;
    let by_id: BTreeMap<UnitId, &UnitView> = arena_view
        .units
        .iter()
        .filter(|u| u.owner == me)
        .map(|u| (u.id, u))
        .collect();
    let foes: Vec<&UnitView> = arena_view
        .units
        .iter()
        .filter(|e| e.owner != me && arena_view.at_war(me, e.owner))
        .collect();
    let enemy_city = theater
        .city
        .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
        .filter(|c| arena_view.at_war(me, c.owner));

    let mut restarts: Vec<(&'static str, Vec<Order>)> = vec![("hard", hard_unit_orders.to_vec())];

    let build = |f: &dyn Fn(&UnitView, &Order) -> Order| -> Vec<Order> {
        theater
            .units
            .iter()
            .zip(hard_unit_orders)
            .map(|(id, hard_o)| {
                if fixed_units.contains(id) {
                    return hard_o.clone();
                }
                by_id
                    .get(id)
                    .map_or_else(|| hard_o.clone(), |u| f(u, hard_o))
            })
            .collect()
    };

    // 1. Breach / Storm (Attack only).
    if theater.kind == TheaterKind::Attack
        && let Some(c) = enemy_city
    {
        let mut expected_ranged = 0i32;
        for id in &theater.units {
            if let Some(u) = by_id.get(id)
                && u.ranged > 0
                && u.pos.distance(c.pos) <= u.range
                && let Some(f) =
                    forecast_attack_mode_quiet(arena_view, u.id, c.pos, AttackMode::Ranged)
            {
                expected_ranged += f.expected_damage_to_defender;
            }
        }
        let breachable = expected_ranged >= c.hp;
        let storm = build(&|u, hard_o| {
            let moves = data::unit_moves_for(faction, u.kind).max(1);
            let can_charge = !pinned_units.contains(&u.id)
                && (u.ranged == 0 || crate::composition::charges(u.kind));
            if u.ranged > 0
                && u.pos.distance(c.pos) <= u.range
                && forecast_attack_mode_quiet(arena_view, u.id, c.pos, AttackMode::Ranged).is_some()
            {
                Order::RangedAttack {
                    unit: u.id,
                    target: c.pos,
                }
            } else if can_charge
                && u.pos.distance(c.pos) <= moves
                && forecast_attack_mode_quiet(arena_view, u.id, c.pos, AttackMode::Melee)
                    .is_some_and(|f| breachable || f.win_chance >= 35)
            {
                Order::MoveUnit {
                    unit: u.id,
                    to: c.pos,
                }
            } else {
                hard_o.clone()
            }
        });
        if storm != hard_unit_orders {
            restarts.push(("storm", storm));
        }

        // 2. Siege: ranged hits city, melee holds/protects unless city is at 0 HP.
        let siege = build(&|u, hard_o| {
            let moves = data::unit_moves_for(faction, u.kind).max(1);
            let can_charge = !pinned_units.contains(&u.id)
                && (u.ranged == 0 || crate::composition::charges(u.kind));
            if u.ranged > 0
                && u.pos.distance(c.pos) <= u.range
                && forecast_attack_mode_quiet(arena_view, u.id, c.pos, AttackMode::Ranged).is_some()
            {
                Order::RangedAttack {
                    unit: u.id,
                    target: c.pos,
                }
            } else if c.hp == 0
                && can_charge
                && u.pos.distance(c.pos) <= moves
                && forecast_attack_mode_quiet(arena_view, u.id, c.pos, AttackMode::Melee).is_some()
            {
                Order::MoveUnit {
                    unit: u.id,
                    to: c.pos,
                }
            } else {
                hard_o.clone()
            }
        });
        if siege != hard_unit_orders && !restarts.iter().any(|(_, r)| *r == siege) {
            restarts.push(("siege", siege));
        }
    }

    // 3. FocusKill: focus-fire lowest-HP enemy unit in range/reach.
    if !foes.is_empty() {
        let focus_kill = build(&|u, hard_o| {
            let moves = data::unit_moves_for(faction, u.kind).max(1);
            let can_charge = !pinned_units.contains(&u.id)
                && (u.ranged == 0 || crate::composition::charges(u.kind));
            if u.ranged > 0
                && let Some(t) = foes
                    .iter()
                    .filter(|e| e.pos.distance(u.pos) <= u.range)
                    .filter(|e| {
                        forecast_attack_mode_quiet(arena_view, u.id, e.pos, AttackMode::Ranged)
                            .is_some()
                    })
                    .min_by_key(|e| (e.hp, e.id))
            {
                return Order::RangedAttack {
                    unit: u.id,
                    target: t.pos,
                };
            }
            if can_charge
                && let Some(t) = foes
                    .iter()
                    .filter(|e| e.pos.distance(u.pos) <= moves)
                    .filter(|e| {
                        forecast_attack_mode_quiet(arena_view, u.id, e.pos, AttackMode::Melee)
                            .is_some_and(|f| f.win_chance >= 25)
                    })
                    .min_by_key(|e| (e.hp, e.id))
            {
                return Order::MoveUnit {
                    unit: u.id,
                    to: t.pos,
                };
            }
            hard_o.clone()
        });
        if focus_kill != hard_unit_orders && !restarts.iter().any(|(_, r)| *r == focus_kill) {
            restarts.push(("focus_kill", focus_kill));
        }

        // 4. FocusThreat: focus-fire highest-threat enemy unit (Siege/ranged/city-attacker).
        let focus_threat = build(&|u, hard_o| {
            let moves = data::unit_moves_for(faction, u.kind).max(1);
            let can_charge = !pinned_units.contains(&u.id)
                && (u.ranged == 0 || crate::composition::charges(u.kind));
            if u.ranged > 0
                && let Some(t) = foes
                    .iter()
                    .filter(|e| e.pos.distance(u.pos) <= u.range)
                    .filter(|e| {
                        forecast_attack_mode_quiet(arena_view, u.id, e.pos, AttackMode::Ranged)
                            .is_some()
                    })
                    .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
            {
                return Order::RangedAttack {
                    unit: u.id,
                    target: t.pos,
                };
            }
            if can_charge
                && let Some(t) = foes
                    .iter()
                    .filter(|e| e.pos.distance(u.pos) <= moves)
                    .filter(|e| {
                        forecast_attack_mode_quiet(arena_view, u.id, e.pos, AttackMode::Melee)
                            .is_some_and(|f| f.win_chance >= 30)
                    })
                    .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
            {
                return Order::MoveUnit {
                    unit: u.id,
                    to: t.pos,
                };
            }
            hard_o.clone()
        });
        if focus_threat != hard_unit_orders && !restarts.iter().any(|(_, r)| *r == focus_threat) {
            restarts.push(("focus_threat", focus_threat));
        }
    }

    restarts
}

/// Entry point: search all active combat theaters and return the improved order set + optional log.
pub(crate) fn choose(
    brain: &ScriptedBrain,
    config: &SearchConfig,
    view: &PlayerView,
    mut scripted: Vec<Order>,
) -> (Vec<Order>, Option<SearchEvent>) {
    let theaters = find_theaters(view);
    if theaters.is_empty() {
        return (scripted, None);
    }

    let total_budget = if config.joint_tactics_budget > 0 {
        config.joint_tactics_budget as usize
    } else {
        DEFAULT_BUDGET
    };
    let per_theater_budget = (total_budget / theaters.len()).max(24);
    let value_feats = config
        .value_fn
        .then(|| super::value_fn::PositionFeatures::extract(view));
    let preservation = PreservationWeights::from_decisions(&brain.planner_decisions());

    // Pinned units: occupation-locked units OR garrisons currently defending a threatened own city.
    let mut pinned_positions: BTreeSet<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me && c.occupation_lock.is_some())
        .map(|c| c.pos)
        .collect();
    for c in view.cities.iter().filter(|c| c.owner == view.me) {
        let threatened = view.units.iter().any(|e| {
            e.owner != view.me
                && !e.owner.is_barbarian()
                && view.at_war(view.me, e.owner)
                && is_combat_unit(e.kind)
                && e.pos.distance(c.pos) <= ENGAGE_DIST
        });
        if threatened {
            pinned_positions.insert(c.pos);
        }
    }
    let pinned_units: BTreeSet<UnitId> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && pinned_positions.contains(&u.pos))
        .map(|u| u.id)
        .collect();
    let mut fixed_units: BTreeSet<UnitId> = BTreeSet::new();
    let me_faction = view.faction_of(view.me);
    if matches!(
        me_faction,
        legatum_core::Faction::Rome | legatum_core::Faction::Inca
    ) {
        for o in &scripted {
            if let Order::FoundCity { unit, .. }
            | Order::UpgradeUnit { unit, .. }
            | Order::UpgradeSiege { unit, .. } = o
            {
                fixed_units.insert(*unit);
            }
        }
    }
    if me_faction == legatum_core::Faction::Rome {
        let own_cities = view.cities.iter().filter(|c| c.owner == view.me).count();
        if own_cities <= 3 {
            for &uid in &brain.rome_founders_now {
                if let Some(&site) = brain.campaigns.rome_found_sites.get(&uid)
                    && scripted.iter().any(
                        |o| matches!(o, Order::MoveUnit { unit, to } if *unit == uid && *to == site),
                    )
                {
                    fixed_units.insert(uid);
                }
            }
        }
    }

    let mut summary_options: Vec<SearchOption> = Vec::new();
    let mut any_changed = false;

    for (t_idx, theater) in theaters.iter().enumerate() {
        let base_seed = Rng::derive(
            brain.seed,
            &[
                JOINT_STREAM,
                view.turn as u64,
                view.me.0 as u64,
                t_idx as u64,
            ],
        )
        .next_u64();

        let arena = ViewArena::from_view(view, theater, base_seed);
        let center_arena = arena.to_arena(theater.center).unwrap_or(Hex::new(0, 0));
        let public = legatum_core::tactical_public_view(&arena.state);
        let arena_view = legatum_core::tactical_view(&arena.state, view.me, &public);
        let foes = precompute_foes(&arena.state, &public, view.me, theater, base_seed);

        let search_seeds: Vec<u64> = (0..SEARCH_SAMPLES as u64)
            .map(|k| Rng::derive(base_seed, &[JOINT_STREAM, 99, k]).next_u64())
            .collect();
        let confirm_seeds: Vec<u64> = (0..CONFIRM_SAMPLES as u64)
            .map(|k| Rng::derive(base_seed, &[JOINT_STREAM, 199, k]).next_u64())
            .collect();

        let theater_set: BTreeSet<UnitId> = theater.units.iter().copied().collect();
        let base_other: Vec<Order> = scripted
            .iter()
            .filter(|o| order_unit(o).is_some_and(|u| !theater_set.contains(&u)))
            .filter_map(|o| arena.order_in(o))
            .collect();

        let hard_unit_orders: Vec<Order> = theater
            .units
            .iter()
            .map(|&uid| {
                scripted
                    .iter()
                    .find(|o| order_unit(o) == Some(uid))
                    .and_then(|o| arena.order_in(o))
                    .unwrap_or(Order::SkipUnit { unit: uid })
            })
            .collect();

        let mut budget = per_theater_budget;
        let mut rollouts = Rollouts {
            arena: &arena.state,
            scratch: None,
            my_orders: Vec::new(),
            me: view.me,
            theater,
            center_arena,
            base_other: &base_other,
            foes: &foes,
            value_ctx: value_feats.as_ref(),
            preservation,
            known: Vec::new(),
        };

        // Stage 1: Evaluate squad restarts on SEARCH_SAMPLES.
        let mut restarts: Vec<(&'static str, Vec<Order>)> = Vec::new();
        for (name, cand) in squad_restarts(
            &arena,
            &arena_view,
            theater,
            &hard_unit_orders,
            &pinned_units,
            &fixed_units,
        ) {
            // A shot the real game refuses keeps that unit's Hard order instead.
            let cand: Vec<Order> = cand
                .into_iter()
                .zip(&hard_unit_orders)
                .map(|(o, hard_o)| {
                    if arena.shot_ok(view, &o) {
                        o
                    } else {
                        hard_o.clone()
                    }
                })
                .collect();
            if restarts.is_empty() || !restarts.iter().any(|(_, r)| *r == cand) {
                restarts.push((name, cand));
            }
        }
        let hard_score = rollouts.eval(&restarts[0].1, &search_seeds, SEARCH_SAMPLES, &mut budget);
        let mut best_orders = restarts[0].1.clone();
        let mut best_score = hard_score;
        let mut best_name = restarts[0].0;

        for (name, cand) in restarts.iter().skip(1) {
            if budget < SEARCH_SAMPLES {
                break;
            }
            let sc = rollouts.eval(cand, &search_seeds, SEARCH_SAMPLES, &mut budget);
            if sc > best_score {
                best_score = sc;
                best_orders = cand.clone();
                best_name = name;
            }
        }

        // Stage 2: Per-unit coordinate descent (up to 2 passes) with 2-stage CRN screening.
        let portfolios: Vec<Vec<Order>> = theater
            .units
            .iter()
            .zip(&hard_unit_orders)
            .map(|(&uid, hard_o)| {
                if fixed_units.contains(&uid) {
                    return vec![hard_o.clone()];
                }
                let mut opts = unit_portfolio(
                    &arena,
                    &arena_view,
                    view,
                    uid,
                    theater,
                    hard_o,
                    pinned_units.contains(&uid),
                    preservation,
                );
                // The Hard order stays first; other options must stand in the real game.
                let mut first = true;
                opts.retain(|o| std::mem::take(&mut first) || arena.shot_ok(view, o));
                opts
            })
            .collect();

        for _pass in 0..2 {
            let mut improved_pass = false;
            for (u_idx, opts) in portfolios.iter().enumerate() {
                if budget < SCREEN_SAMPLES + SEARCH_SAMPLES {
                    break;
                }
                if opts.len() <= 1 {
                    if fixed_units.contains(&theater.units[u_idx]) {
                        continue;
                    }
                    break;
                }
                let current_screen =
                    rollouts.eval(&best_orders, &search_seeds, SCREEN_SAMPLES, &mut budget);
                let mut best_u_opt: Option<(i64, Order)> = None;
                let mut trial = best_orders.clone();
                for opt in opts {
                    if *opt == best_orders[u_idx] {
                        continue;
                    }
                    if budget < SCREEN_SAMPLES {
                        break;
                    }
                    trial[u_idx] = opt.clone();
                    let sc = rollouts.eval(&trial, &search_seeds, SCREEN_SAMPLES, &mut budget);
                    if sc > current_screen && best_u_opt.as_ref().is_none_or(|(b, _)| sc > *b) {
                        best_u_opt = Some((sc, opt.clone()));
                    }
                }
                if let Some((_, cand_opt)) = best_u_opt
                    && budget >= SEARCH_SAMPLES
                {
                    trial[u_idx] = cand_opt.clone();
                    let confirmed =
                        rollouts.eval(&trial, &search_seeds, SEARCH_SAMPLES, &mut budget);
                    if confirmed > best_score {
                        best_score = confirmed;
                        best_orders[u_idx] = cand_opt;
                        improved_pass = true;
                    }
                }
            }
            if !improved_pass {
                break;
            }
        }

        // Stage 3: Disjoint out-of-sample paired confirmation (eliminates winner's curse!).
        // Only override Hard if the candidate wins on 12 unseen paired dice seeds with
        // mean_diff >= MIN_GAIN and positive paired t-statistic (mean^2 * n >= 2 * var, t >= 1.41).
        let mut final_gain = 0i64;
        let adopted = if best_score > hard_score && best_orders != hard_unit_orders {
            let mut diffs: [i64; CONFIRM_SAMPLES] = [0; CONFIRM_SAMPLES];
            let mut sum_d = 0i64;
            for (i, &seed) in confirm_seeds.iter().enumerate() {
                let s_hard = rollouts.score(&hard_unit_orders, i, seed);
                let s_best = rollouts.score(&best_orders, i, seed);
                let d = s_best - s_hard;
                diffs[i] = d;
                sum_d += d;
            }
            let n = CONFIRM_SAMPLES as i64;
            let mean_d = sum_d / n;
            final_gain = mean_d;
            let ss: i128 = diffs
                .iter()
                .map(|&d| {
                    let e = i128::from(d - mean_d);
                    e * e
                })
                .sum();
            // Sample variance = ss / (n - 1). Require mean_d >= MIN_GAIN and
            // mean_d^2 * n >= 2 * (ss / (n - 1)), i.e. t >= sqrt(2) ~= 1.41.
            let lhs = i128::from(mean_d) * i128::from(mean_d) * i128::from(n) * i128::from(n - 1);
            mean_d >= MIN_GAIN && lhs >= 2 * ss
        } else {
            false
        };

        if adopted {
            any_changed = true;
            for (uid, (new_arena_order, orig_arena_order)) in theater
                .units
                .iter()
                .zip(best_orders.iter().zip(&hard_unit_orders))
            {
                if fixed_units.contains(uid) || new_arena_order == orig_arena_order {
                    continue;
                }
                let real_order = arena.order_out(new_arena_order);
                scripted.retain(|o| order_unit(o) != Some(*uid));
                scripted.push(real_order);
            }
        }

        let kind_tag = match theater.kind {
            TheaterKind::Defend => "defend",
            TheaterKind::Attack => "attack",
            TheaterKind::Field => "field",
        };
        summary_options.push(SearchOption {
            kind: PlanKind::Economy,
            opening: None,
            posture: Some(format!(
                "jt:{kind_tag}:{best_name}{}",
                if adopted { "*" } else { "=hard" }
            )),
            value: theater.units.len() as i32,
            mean: final_gain.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            samples: vec![
                hard_score.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                best_score.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            ],
            beyond: 0,
        });
    }

    let event = SearchEvent {
        turn: view.turn,
        chance: crate::winchance::WinFacts::of(view).chance(),
        options: summary_options,
        chosen: usize::from(any_changed),
        analytic: 0,
        omniscient: false,
        trigger: "joint_tactics".into(),
        horizon: HORIZON,
    };
    (scripted, Some(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder};

    #[test]
    fn rollout_ranged_orders_skip_a_weaker_target_behind_terrain() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{Faction, GameSetup};

        let mut setup = GameSetup::all_ai(123);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        let blocker = Hex::new(6, 6);
        let hidden_target = Hex::new(7, 6);
        let clear_target = Hex::new(5, 7);
        state.map.get_mut(blocker).unwrap().terrain = Terrain::Forest;
        let archer = spawn_unit(&mut state, ME, UnitKind::Archer, Hex::new(5, 6));
        let weakened = spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, hidden_target);
        spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, clear_target);
        state.units.get_mut(&weakened).unwrap().hp = 20;

        assert_eq!(
            fast_tactical_orders_state(&state, ME, None),
            vec![Order::RangedAttack {
                unit: archer,
                target: clear_target,
            }]
        );
        state.map.get_mut(blocker).unwrap().terrain = Terrain::Plains;
        assert_eq!(
            fast_tactical_orders_state(&state, ME, None),
            vec![Order::RangedAttack {
                unit: archer,
                target: hidden_target,
            }]
        );
    }

    #[test]
    fn detects_attack_defend_and_field_theaters_from_player_view_only() {
        let own_city = Hex::new(4, 4);
        let enemy_city = Hex::new(16, 4);
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, own_city, 3)
            .city(2, ENEMY, enemy_city, 3)
            .unit(10, ME, UnitKind::Spearman, own_city)
            .unit(11, ENEMY, UnitKind::Spearman, Hex::new(5, 4))
            .unit(20, ME, UnitKind::Archer, Hex::new(14, 4))
            .unit(22, ME, UnitKind::Spearman, Hex::new(15, 4))
            .unit(21, ENEMY, UnitKind::Spearman, enemy_city)
            .build();
        v.diplomacy.legacy = true;
        let theaters = find_theaters(&v);
        assert_eq!(theaters.len(), 2);
        assert_eq!(theaters[0].kind, TheaterKind::Defend);
        assert_eq!(theaters[1].kind, TheaterKind::Attack);
    }

    #[test]
    fn joint_tactics_focus_fires_or_breaches_and_is_deterministic() {
        let city = Hex::new(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .city(9, ENEMY, city, 3)
            .unit(1, ME, UnitKind::Archer, Hex::new(8, 8))
            .unit(2, ME, UnitKind::Archer, Hex::new(9, 7))
            .unit(3, ME, UnitKind::Pikeman, Hex::new(9, 8))
            .unit(20, ENEMY, UnitKind::Archer, Hex::new(11, 8))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = 25;
        let brain = ScriptedBrain::with_difficulty(
            legatum_core::Faction::India,
            42,
            ME,
            AiDifficulty::Hard,
        );
        let cfg = SearchConfig::experimental_tactics();
        let idle = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
        ];
        let (o1, e1) = choose(&brain, &cfg, &v, idle.clone());
        let (o2, e2) = choose(&brain, &cfg, &v, idle);
        assert_eq!(o1, o2, "joint tactics must be deterministic");
        assert_eq!(e1, e2);
        assert!(e1.is_some());
        assert!(
            o1.contains(&Order::MoveUnit {
                unit: UnitId(3),
                to: city
            }),
            "expected melee breach into low-HP city, got {o1:?}, event={e1:?}"
        );
    }

    /// The arena turns a neutral empire's land into open Ocean, so a Forest there blocks nothing
    /// in the arena's forecast. The real game refuses that shot, and `shot_ok` must too.
    #[test]
    fn arena_shot_across_neutral_forest_is_refused_on_the_real_view() {
        let city = Hex::new(10, 8);
        let forest = Hex::new(9, 8);
        let mut v = ViewBuilder::new(24, 16)
            .city(9, ENEMY, city, 3)
            .unit(1, ME, UnitKind::Archer, Hex::new(8, 8))
            .unit(3, ME, UnitKind::Pikeman, Hex::new(9, 7))
            .terrain(forest, Terrain::Forest)
            .owner(forest, PlayerId(3))
            .build();
        v.diplomacy.legacy = true;
        let archer = UnitId(1);
        assert!(forecast_attack_mode_quiet(&v, archer, city, AttackMode::Ranged).is_none());

        let theater = find_theaters(&v)
            .into_iter()
            .find(|t| t.units.contains(&archer))
            .expect("the archer is in a theater");
        let arena = ViewArena::from_view(&v, &theater, 1);
        let arena_view = legatum_core::player_view(&arena.state, ME);
        let target = arena.to_arena(city).unwrap();
        // The blind spot: in the arena the Forest is Ocean, so the shot forecasts as clear.
        assert!(
            forecast_attack_mode_quiet(&arena_view, archer, target, AttackMode::Ranged).is_some()
        );
        let shot = Order::RangedAttack {
            unit: archer,
            target,
        };
        assert!(!arena.shot_ok(&v, &shot));
        // Over open ground the same shot stands.
        let mut open = v.clone();
        let i = open.index(forest).unwrap();
        open.tiles[i].terrain = Some(Terrain::Plains);
        open.tiles[i].owner = None;
        assert!(arena.shot_ok(&open, &shot));
        // A unit with no moves left cannot fire, though the arena gives it its moves back.
        open.units
            .iter_mut()
            .find(|u| u.id == archer)
            .unwrap()
            .moves_left = 0;
        assert!(!arena.shot_ok(&open, &shot));
    }

    #[test]
    fn returns_scripted_orders_unchanged_when_no_combat_theater_exists() {
        // Distant enemy well outside ENGAGE_DIST (3): no active combat theater.
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(3, 3), 3)
            .city(2, ENEMY, Hex::new(20, 12), 3)
            .unit(10, ME, UnitKind::Spearman, Hex::new(4, 3))
            .unit(11, ENEMY, UnitKind::Spearman, Hex::new(20, 12))
            .build();
        v.diplomacy.legacy = true;
        let brain =
            ScriptedBrain::with_difficulty(legatum_core::Faction::India, 7, ME, AiDifficulty::Hard);
        let cfg = SearchConfig::experimental_tactics();
        let scripted = vec![Order::SkipUnit { unit: UnitId(10) }];
        let (out, ev) = choose(&brain, &cfg, &v, scripted.clone());
        assert_eq!(out, scripted);
        assert!(ev.is_none());
    }

    #[test]
    fn returns_scripted_orders_unchanged_when_stage3_confirmation_rejects() {
        // Hard's orders already capture the 25-HP city and focus-fire the lone defender;
        // no alternative clears Stage 3 out-of-sample confirmation, so scripted orders stand.
        let city = Hex::new(10, 8);
        let foe_pos = Hex::new(11, 8);
        let mut v = ViewBuilder::new(24, 16)
            .city(9, ENEMY, city, 3)
            .unit(1, ME, UnitKind::Archer, Hex::new(8, 8))
            .unit(2, ME, UnitKind::Archer, Hex::new(9, 7))
            .unit(3, ME, UnitKind::Pikeman, Hex::new(9, 8))
            .unit(20, ENEMY, UnitKind::Archer, foe_pos)
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = 25;
        let brain = ScriptedBrain::with_difficulty(
            legatum_core::Faction::India,
            42,
            ME,
            AiDifficulty::Hard,
        );
        let cfg = SearchConfig::experimental_tactics();
        let already_strong = vec![
            Order::RangedAttack {
                unit: UnitId(1),
                target: city,
            },
            Order::MoveUnit {
                unit: UnitId(2),
                to: Hex::new(10, 7),
            },
            Order::MoveUnit {
                unit: UnitId(3),
                to: city,
            },
        ];
        let (out, ev) = choose(&brain, &cfg, &v, already_strong.clone());
        assert_eq!(
            out, already_strong,
            "expected scripted orders unchanged when Stage 3 does not adopt, event={ev:?}"
        );
        let ev = ev.expect("active theater should emit a SearchEvent");
        assert_eq!(ev.chosen, 0);
        assert!(
            ev.options
                .iter()
                .all(|o| o.posture.as_deref().unwrap_or("").ends_with("=hard")),
            "expected =hard tag on un-adopted theater, got {:?}",
            ev.options
        );
    }

    #[test]
    fn fog_of_war_hidden_enemy_unit_does_not_change_output() {
        use crate::Brain;
        use legatum_core::{Faction, GameSetup, view::player_view};
        use std::sync::Arc;

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let mut setup = GameSetup::all_ai(123);
        setup.width = 24;
        setup.height = 16;
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        setup.players[0].difficulty = AiDifficulty::Hard;
        setup.players[1].faction = Faction::Sparta;
        setup.players[1].difficulty = AiDifficulty::Hard;
        setup.legacy_all_war = true;
        setup.barbarians = false;
        let map = Map::new(24, 16, Terrain::Plains);
        let mut state_clean = blank_game(&setup, map);
        state_clean.turn = 20;

        // Visible active clash around (6, 6).
        let u1 = determinize::fresh_unit(
            &state_clean,
            UnitId(1),
            p0,
            UnitKind::Archer,
            Hex::new(5, 6),
        );
        let u2 = determinize::fresh_unit(
            &state_clean,
            UnitId(2),
            p0,
            UnitKind::Spearman,
            Hex::new(6, 6),
        );
        let e1 = determinize::fresh_unit(
            &state_clean,
            UnitId(10),
            p1,
            UnitKind::Spearman,
            Hex::new(7, 6),
        );
        state_clean.units.insert(u1.id, u1);
        state_clean.units.insert(u2.id, u2);
        state_clean.units.insert(e1.id, e1);
        state_clean.next_unit_id = 11;
        legatum_core::visibility::update_explored(&mut state_clean);

        // 1) Adding a hidden enemy Knight in deep fog changes public military score in PlayerView
        //    (legitimate public scoreboard info), but Layer 2 `joint_tactics::choose` must still
        //    produce identical orders and arena scores because the unit is outside PlayerView.
        let mut state_added = state_clean.clone();
        let hidden = determinize::fresh_unit(
            &state_added,
            UnitId(99),
            p1,
            UnitKind::Knight,
            Hex::new(20, 12),
        );
        state_added.units.insert(hidden.id, hidden);
        state_added.next_unit_id = 100;

        let view_clean = player_view(&state_clean, p0);
        let view_added = player_view(&state_added, p0);
        assert!(
            !view_added.units.iter().any(|u| u.id == UnitId(99)),
            "hidden unit must be outside PlayerView"
        );

        let hard_jt = ScriptedBrain::with_difficulty(Faction::India, 99, p0, AiDifficulty::Hard);
        let cfg_jt = SearchConfig::experimental_tactics();
        let scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let (jt_o1, jt_e1) = choose(&hard_jt, &cfg_jt, &view_clean, scripted.clone());
        let (jt_o2, jt_e2) = choose(&hard_jt, &cfg_jt, &view_added, scripted);
        assert_eq!(jt_o1, jt_o2, "hidden enemy unit must not alter jt orders");
        assert_eq!(
            jt_e1.as_ref().map(|e| &e.options),
            jt_e2.as_ref().map(|e| &e.options),
            "hidden enemy unit must not alter jt arena evaluation"
        );

        // 2) Repositioning a hidden enemy Knight in fog (from (20,12) to (11,6), just outside
        //    sight range) keeps public PlayerView identical while mutating the true GameState.
        //    Even when `observe_true_state` is supplied, the full 3-layer stack must ignore it.
        let mut state_moved = state_added.clone();
        state_moved.units.get_mut(&UnitId(99)).unwrap().pos = Hex::new(11, 6);
        let view_moved = player_view(&state_moved, p0);
        assert!(
            !view_moved.units.iter().any(|u| u.id == UnitId(99)),
            "repositioned hidden unit must still be outside PlayerView"
        );

        let mut brain_a = super::super::SearchBrain::new(
            ScriptedBrain::with_difficulty(Faction::India, 99, p0, AiDifficulty::Hard),
            SearchConfig::experimental_full(),
        );
        brain_a.observe_true_state(Arc::new(state_added));
        let orders_a = brain_a.plan(&view_added);

        let mut brain_b = super::super::SearchBrain::new(
            ScriptedBrain::with_difficulty(Faction::India, 99, p0, AiDifficulty::Hard),
            SearchConfig::experimental_full(),
        );
        brain_b.observe_true_state(Arc::new(state_moved));
        let orders_b = brain_b.plan(&view_moved);

        assert_eq!(
            orders_a, orders_b,
            "hidden true-state unit position must not alter orders"
        );
        assert_eq!(
            brain_a.log, brain_b.log,
            "hidden true-state unit position must not alter search log"
        );
    }

    #[test]
    fn preservation_weights_penalize_own_unit_and_veteran_losses_asymmetrically() {
        let d = crate::DecisionParams {
            unit_preservation: 135,
            veteran_value_percent: 35,
            ..crate::DecisionParams::default()
        };
        let w = PreservationWeights::from_decisions(&d);
        assert_eq!(w.effective_cost(100, 0), 100);
        assert_eq!(w.effective_cost(100, 1), 135);
        assert_eq!(w.effective_cost(100, 2), 170);

        let sym = PreservationWeights {
            own_loss_pct: 100,
            veteran_value_pct: 0,
            celt_sack_score: false,
        };
        assert_eq!(sym.effective_cost(100, 2), 100);
    }

    #[test]
    fn roman_fixed_upgrade_and_found_city_orders_survive_joint_tactics_in_combat_theater() {
        let mut v = crate::fixture::ViewBuilder::new(20, 14)
            .faction(legatum_core::Faction::Rome)
            .city(1, crate::fixture::ME, crate::fixture::off(4, 6), 4)
            .city(2, crate::fixture::ENEMY, crate::fixture::off(10, 6), 4)
            .unit(
                1,
                crate::fixture::ME,
                UnitKind::Archer,
                crate::fixture::off(6, 6),
            )
            .unit(
                2,
                crate::fixture::ME,
                UnitKind::Spearman,
                crate::fixture::off(7, 6),
            )
            .unit(
                3,
                crate::fixture::ME,
                UnitKind::Archer,
                crate::fixture::off(6, 7),
            )
            .unit(
                4,
                crate::fixture::ENEMY,
                UnitKind::Spearman,
                crate::fixture::off(8, 6),
            )
            .build();
        v.units[1].level = 1;
        v.units[3].hp = 35;

        let upgrade_order = Order::UpgradeUnit { unit: UnitId(1) };
        let found_order = Order::FoundCity { unit: UnitId(2) };
        let scripted = vec![
            upgrade_order.clone(),
            found_order.clone(),
            Order::SkipUnit { unit: UnitId(3) },
        ];
        let brain = ScriptedBrain::with_difficulty(
            legatum_core::Faction::Rome,
            7,
            crate::fixture::ME,
            AiDifficulty::Hard,
        );
        let cfg = SearchConfig::experimental_full();
        let (out, _ev) = choose(&brain, &cfg, &v, scripted);
        assert!(
            out.contains(&upgrade_order),
            "Roman ranged UpgradeUnit must survive joint_tactics even with a wounded target in range: {out:?}"
        );
        assert!(
            out.contains(&found_order),
            "Roman veteran FoundCity must survive joint_tactics in an active theater: {out:?}"
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::RangedAttack { unit, .. } if *unit == UnitId(1))),
            "fixed UpgradeUnit unit must not also receive a RangedAttack: {out:?}"
        );
    }

    #[test]
    fn roman_committed_founder_march_preserved_only_through_three_cities() {
        let mut v = crate::fixture::ViewBuilder::new(22, 14)
            .faction(legatum_core::Faction::Rome)
            .city(1, crate::fixture::ME, crate::fixture::off(3, 6), 3)
            .city(2, crate::fixture::ENEMY, crate::fixture::off(10, 6), 3)
            .unit(
                1,
                crate::fixture::ME,
                UnitKind::Spearman,
                crate::fixture::off(7, 6),
            )
            .unit(
                2,
                crate::fixture::ME,
                UnitKind::Archer,
                crate::fixture::off(6, 7),
            )
            .unit(
                3,
                crate::fixture::ENEMY,
                UnitKind::Spearman,
                crate::fixture::off(8, 6),
            )
            .build();
        v.units[0].level = 1;
        v.units[2].hp = 35;

        let site = crate::fixture::off(5, 6);
        let march_order = Order::MoveUnit {
            unit: UnitId(1),
            to: site,
        };
        let scripted = vec![march_order.clone(), Order::SkipUnit { unit: UnitId(2) }];
        let mut brain = ScriptedBrain::with_difficulty(
            legatum_core::Faction::Rome,
            7,
            crate::fixture::ME,
            AiDifficulty::Hard,
        );
        brain.campaigns.rome_found_sites.insert(UnitId(1), site);
        brain.rome_founders_now.insert(UnitId(1));
        let cfg = SearchConfig::experimental_full();

        // At <= 3 cities, the committed founder's MoveUnit march to its remembered site must
        // survive joint_tactics.
        let (out_early, _) = choose(&brain, &cfg, &v, scripted.clone());
        assert!(
            out_early.contains(&march_order),
            "Roman founder march at <= 3 cities must survive joint_tactics: {out_early:?}"
        );

        // At <= 3 cities, a MoveUnit to a *different* tile is NOT a founding march and remains
        // reassignable even when `rome_founders_now` is set.
        let other_move = Order::MoveUnit {
            unit: UnitId(1),
            to: crate::fixture::off(6, 6),
        };
        let scripted_other = vec![other_move.clone(), Order::SkipUnit { unit: UnitId(2) }];
        let (out_other, _) = choose(&brain, &cfg, &v, scripted_other);
        assert!(
            !out_other.contains(&other_move),
            "MoveUnit to a non-founding tile must remain reassignable even at <= 3 cities: {out_other:?}"
        );

        // At <= 3 cities, matching stale coordinates in `rome_found_sites` WITHOUT a current-turn
        // `rome_founders_now` assignment (e.g. a wounded veteran skipped by founding whose old
        // target hex is now an attack/move destination) must remain reassignable.
        brain.rome_founders_now.clear();
        let (out_stale, _) = choose(&brain, &cfg, &v, scripted.clone());
        assert!(
            !out_stale.contains(&march_order),
            "Matching stale coordinates without current-turn rome_founders_now must remain reassignable: {out_stale:?}"
        );
        brain.rome_founders_now.insert(UnitId(1));

        // At 4 cities, the founder is not fixed and joint_tactics may divert it into the kill.
        let mut v4 = crate::fixture::ViewBuilder::new(22, 14)
            .faction(legatum_core::Faction::Rome)
            .city(1, crate::fixture::ME, crate::fixture::off(2, 2), 3)
            .city(3, crate::fixture::ME, crate::fixture::off(2, 6), 3)
            .city(4, crate::fixture::ME, crate::fixture::off(2, 10), 3)
            .city(5, crate::fixture::ME, crate::fixture::off(16, 2), 3)
            .city(2, crate::fixture::ENEMY, crate::fixture::off(10, 6), 3)
            .unit(
                1,
                crate::fixture::ME,
                UnitKind::Spearman,
                crate::fixture::off(7, 6),
            )
            .unit(
                2,
                crate::fixture::ME,
                UnitKind::Archer,
                crate::fixture::off(6, 7),
            )
            .unit(
                3,
                crate::fixture::ENEMY,
                UnitKind::Spearman,
                crate::fixture::off(8, 6),
            )
            .build();
        v4.units[0].level = 1;
        v4.units[2].hp = 35;
        let (out_late, _) = choose(&brain, &cfg, &v4, scripted);
        assert!(
            !out_late.contains(&march_order),
            "At 4+ cities, joint_tactics should remain free to divert the veteran into a favorable kill: {out_late:?}"
        );
    }

    #[test]
    fn score_arena_rewards_celtic_non_capital_sack_above_chip_damage() {
        let setup = legatum_core::GameSetup::standard(
            1,
            [legatum_core::Faction::Celts, legatum_core::Faction::Athens],
        );
        let mut start = legatum_core::new_game(&setup);
        let me = PlayerId(0);
        let foe_city_id = start
            .cities
            .values()
            .find(|c| c.owner == PlayerId(1))
            .expect("enemy city")
            .id;
        // Make the synthetic target a non-capital city so Celts actually sacks (removes) it.
        start.cities.get_mut(&foe_city_id).unwrap().original_capital = false;
        assert!(!start.cities[&foe_city_id].original_capital);
        let center = start.cities[&foe_city_id].pos;
        let theater = Theater {
            kind: TheaterKind::Attack,
            center,
            city: Some(foe_city_id),
            enemy: PlayerId(1),
            units: Vec::new(),
        };
        let mut chipped = start.clone();
        chipped.cities.get_mut(&foe_city_id).unwrap().hp = 1;
        let mut sacked = start.clone();
        sacked.cities.remove(&foe_city_id);

        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
        // Compare with equal timing (decided_turn = None) so the delta comes purely from sack scoring.
        let chip_score = score_arena(&start, &chipped, me, &theater, center, None, None, pres);
        let sack_score = score_arena(&start, &sacked, me, &theater, center, None, None, pres);
        assert!(
            sack_score >= chip_score + 400,
            "Celtic non-capital sack ({sack_score}) must score far above chip damage ({chip_score})"
        );
        // Disabling `celt_sack_score` while keeping `celt_sack_target = 1` restores legacy chip scoring.
        let off_d = crate::DecisionParams {
            celt_sack_target: 1,
            celt_sack_score: 0,
            ..Default::default()
        };
        let pres_off = PreservationWeights::from_decisions(&off_d);
        let sack_off = score_arena(&start, &sacked, me, &theater, center, None, None, pres_off);
        assert!(
            sack_off <= chip_score + 1,
            "Disabling celt_sack_score ({sack_off}) with celt_sack_target=1 must restore legacy chip scoring ({chip_score})"
        );

        // Keeping a captured original capital must still score higher than sacking a non-capital.
        let mut cap_start = start.clone();
        cap_start
            .cities
            .get_mut(&foe_city_id)
            .unwrap()
            .original_capital = true;
        let mut cap_kept = cap_start.clone();
        cap_kept.cities.get_mut(&foe_city_id).unwrap().owner = me;
        let cap_score = score_arena(
            &cap_start, &cap_kept, me, &theater, center, None, None, pres,
        );
        assert!(
            cap_score > sack_score,
            "Keeping a captured original capital ({cap_score}) must score higher than sacking a non-capital ({sack_score})"
        );
    }
}
