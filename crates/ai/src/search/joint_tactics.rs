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
//!   improvements over a configurable lookahead (`jtd=0`: 2-turn / 2 foe policies, `jtd=1`:
//!   3-turn / 3 foe policies, `jtd=2`: 4-turn / 3 foe policies, `jtd=3`: LiveTactical v2 4-turn /
//!   4 adversarial foe policies + risk-aware minimax scoring + top-2 basin beam & pair-swap polish)
//!   with Common Random Numbers (CRN). Stage 3 preserves the default 12-sample paired gate at
//!   `jtd=0` for bit-identity, uses a deterministic multi-mode worst-case-bounded acceptance rule
//!   across 3 foe responses at `jtd=1|2`, and uses risk-aware catastrophe-guarded acceptance
//!   across 4 foe responses at `jtd=3`.
//! - **Strictly budgeted & WASM-fast:** Turn 2..H continuation orders operate directly on
//!   `&GameState` (zero `PlayerView` or economy-yield allocations per rollout step), keeping
//!   median turn latency well under WASM responsiveness limits.

pub mod objective;

use super::determinize;
use super::{PlanKind, SearchConfig, SearchEvent, SearchOption};
use crate::ScriptedBrain;
use crate::arena::{Arena, Window};
use legatum_core::data;
use legatum_core::flat_map::FlatMap;
use legatum_core::forecast::{
    AttackMode, PendingPromotion, forecast_attack_mode_quiet, project_promotions_on_view,
    ranged_shot_clear,
};
use legatum_core::game::blank_game;
use legatum_core::kind_set::KindSet;
use legatum_core::rng::Rng;
use legatum_core::rules::units::order_unit;
use legatum_core::rules::{is_military, play_tactical_turn};
use legatum_core::state::{AirRecon, Aircraft, Map};
use legatum_core::view::UnitView;
use legatum_core::{
    AiDifficulty, CityId, GameState, Hex, Order, PlayerId, PlayerView, TechId, Terrain, UnitId,
    UnitKind,
};
use std::borrow::Cow;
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
/// CRN samples for squad restarts and coordinate descent (1 Hard-foe + 1 Sortie-foe).
const SCREEN_SAMPLES: usize = 2;
/// Default 12-sample paired confirmation grid for `jtd=0` (6 Hard-foe + 6 Sortie-foe, preserved
/// unchanged for bit-identity; `jtd >= 1` evaluates only the 3 distinct foe modes once).
const CONFIRM_SAMPLES: usize = 12;
/// Rollout horizon in turns (Turn 1 candidate + Turn 2 strength-aware tactical continuation).
const HORIZON: u32 = 2;
/// Minimum Production-equivalent mean improvement over Hard in Stage 3 confirmation.
const MIN_GAIN: i64 = 20;
/// Maximum per-foe-mode regression allowed in deep (`jtd >= 1`) Stage 3 standard acceptance.
/// Strict minimax upgrades (`worst_best >= worst_hard + 100`, at most 1 regressing mode) may
/// trade a higher peak mode for a strictly higher worst-case floor (`confirm_adoption_v2`,
/// `confirm_adoption_deep_modes`).
const MAX_FOE_MODE_DROP: i64 = 60;
/// Maximum age (in turns) of remembered fog threats included in the arena.
const MAX_THREAT_AGE: u32 = 2;

/// Sentinel unit ID base encoding the bounded theater air-policy slot in `jta` candidates.
const AIR_POLICY_SENTINEL_BASE: u32 = u32::MAX - 16;

fn air_policy_slot(idx: usize) -> Order {
    Order::SkipUnit {
        unit: UnitId(AIR_POLICY_SENTINEL_BASE + idx as u32),
    }
}

fn decode_air_policy_slot(order: &Order) -> Option<usize> {
    match *order {
        Order::SkipUnit { unit }
            if unit.0 >= AIR_POLICY_SENTINEL_BASE && unit.0 < AIR_POLICY_SENTINEL_BASE + 8 =>
        {
            Some((unit.0 - AIR_POLICY_SENTINEL_BASE) as usize)
        }
        _ => None,
    }
}

/// Search depth & coverage profile derived from `SearchConfig::joint_tactics_depth`.
///
/// Depth `0` preserves the exact shipped Fast defaults (2-turn horizon, 2 theaters,
/// 7 units/theater, 140-sample budget, 2 foe policies) with zero overhead and
/// bit-identical outputs. Depths `1` and `2` are opt-in deeper tactical challengers
/// expanding horizon, theater/unit coverage, multi-unit siege & focus-fire restarts,
/// candidate move portfolios, and counter-focus opponent modeling under a fixed
/// evaluation-count budget (never wall-clock). Depth `3` (`LiveTactical v2`) adds a
/// 4th adversarial foe mode (`city_rush`/`anti_siege`), risk-aware minimax search
/// scoring, spillover v2 continuation, city-supporter & siege-killer/combined-siege
/// restarts, wider 14-unit theater coverage, top-2 basin beam descent, and bounded
/// pair-swap coordination polish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TacticsProfile {
    roster_only: bool,
    deep: bool,
    v2: bool,
    air: bool,
    horizon: u32,
    max_theaters: usize,
    max_theater_units: usize,
    arena_window: i32,
    default_budget: usize,
    min_theater_budget: usize,
    screen_samples: usize,
    descent_passes: usize,
    foe_modes: usize,
}

impl TacticsProfile {
    #[cfg(test)]
    fn from_depth(depth: u8) -> Self {
        Self::from_depth_and_air(depth, false)
    }

    fn from_config(config: &SearchConfig) -> Self {
        Self::from_depth_and_air(config.joint_tactics_depth, config.joint_tactics_air)
    }

    fn from_depth_and_air(depth: u8, joint_tactics_air: bool) -> Self {
        match depth {
            0 => Self {
                roster_only: false,
                deep: false,
                v2: false,
                air: false,
                horizon: HORIZON,
                max_theaters: MAX_THEATERS,
                max_theater_units: MAX_THEATER_UNITS,
                arena_window: ARENA_WINDOW,
                default_budget: DEFAULT_BUDGET,
                min_theater_budget: 24,
                screen_samples: SCREEN_SAMPLES,
                descent_passes: 2,
                foe_modes: 2,
            },
            1 => Self {
                roster_only: false,
                deep: true,
                v2: false,
                air: joint_tactics_air,
                horizon: 3,
                max_theaters: 3,
                max_theater_units: 10,
                arena_window: 6,
                default_budget: 320,
                min_theater_budget: 48,
                screen_samples: 3,
                descent_passes: 3,
                foe_modes: 3,
            },
            2 => Self {
                roster_only: false,
                deep: true,
                v2: false,
                air: joint_tactics_air,
                horizon: 4,
                max_theaters: 3,
                max_theater_units: 12,
                arena_window: 6,
                default_budget: 600,
                min_theater_budget: 60,
                screen_samples: 3,
                descent_passes: 3,
                foe_modes: 3,
            },
            _ => Self {
                roster_only: false,
                deep: true,
                v2: true,
                air: joint_tactics_air,
                horizon: 4,
                max_theaters: 3,
                max_theater_units: 14,
                arena_window: 6,
                default_budget: 960,
                min_theater_budget: 96,
                screen_samples: 4,
                descent_passes: 3,
                foe_modes: 4,
            },
        }
    }
}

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
///
/// Enemy cities belonging to a team in `peace_teams` are excluded from `Attack` theater creation
/// *before* Field-clash deduplication, `max_theaters` capping, and unit assignment so skipping a
/// Peace-turn siege never suppresses nearby Field clashes or starves theaters against other rivals.
fn find_theaters(
    view: &PlayerView,
    profile: TacticsProfile,
    peace_teams: &BTreeSet<legatum_core::TeamId>,
) -> Vec<Theater> {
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

    // 2. Attack: visible enemy cities (at war, non-barbarian, not making peace this turn) with a
    // real attacking force (>=2 combat units within ENGAGE_DIST, or >=1 if already low-HP).
    let peace_city_hexes: BTreeSet<Hex> = if peace_teams.is_empty() {
        BTreeSet::new()
    } else {
        view.cities
            .iter()
            .filter(|c| {
                c.visible
                    && !c.owner.is_barbarian()
                    && c.owner != me
                    && peace_teams.contains(&view.team_of(c.owner))
            })
            .map(|c| c.pos)
            .collect()
    };
    for c in view.cities.iter().filter(|c| {
        c.visible
            && !c.owner.is_barbarian()
            && c.owner != me
            && view.at_war(me, c.owner)
            && !peace_teams.contains(&view.team_of(c.owner))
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
    // Never spawn a Field theater centered on a garrison standing inside a Peace-team city.
    for e in &enemies {
        if peace_city_hexes.contains(&e.pos) {
            continue;
        }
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
            .filter(|o| o.pos.distance(e.pos) <= 2 && !peace_city_hexes.contains(&o.pos))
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
        if theaters.len() >= profile.max_theaters {
            break;
        }
        if theaters.iter().any(|k| k.center.distance(t.center) <= 4) {
            continue;
        }
        theaters.push(t);
    }

    // Assign each friendly combat unit within engagement range to its closest theater.
    // In deep mode, fast units (moves >= 2, including +1 move promotions) at distance 4 join
    // active theaters so cavalry/siege/vanguard reinforcements participate in coordinated
    // multi-turn assaults without triggering idle theaters.
    for u in &mine {
        let max_d = if profile.deep && u.max_moves >= 2 {
            ENGAGE_DIST + 1
        } else {
            ENGAGE_DIST
        };
        if let Some(t) = theaters
            .iter_mut()
            .filter(|t| t.center.distance(u.pos) <= max_d)
            .min_by_key(|t| (t.center.distance(u.pos), t.center))
        {
            t.units.push(u.id);
        }
    }

    // Sort units inside each theater: ranged/Siege first (ranged resolves before movement!),
    // then closest to center, then highest strength, then UnitId, and cap to max_theater_units.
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
        t.units.truncate(profile.max_theater_units);
    }
    theaters.retain(|t| match t.kind {
        TheaterKind::Field => t.units.len() >= 2,
        TheaterKind::Attack | TheaterKind::Defend => !t.units.is_empty(),
    });
    theaters
}

/// Whether `owner` can enter land tile `pos` inside the tactical arena.
///
/// Delegates passability to `GameState::tile_move_cost_for` so Switzerland's Alpine Passes
/// (`can_cross_mountains`, respecting `FactionRule::SwissAlpinePasses`) match `crates/core`,
/// while keeping `Terrain::Coast` excluded so arena movement and fog memory remain land-only
/// (zero non-Swiss drift pre- or post-`Currency`).
#[inline]
fn arena_land_passable(state: &GameState, owner: PlayerId, pos: Hex) -> bool {
    state.map.get(pos).is_some_and(|t| t.terrain.is_land())
        && state.tile_move_cost_for(owner, pos).is_some()
}

/// Record a visible combatant unit or own aircraft's strategic-supply and/or Steel shortage from
/// `PlayerView` into arena `SupplyRecord` / `steel_idle` buffers so `crates/core` combat
/// resolution applies the exact `-25%` unsupplied penalty inside tactical rollouts.
///
/// Called for visible combatant land units (`me` and at-war rivals, whose `UnitView.unsupplied`
/// and `UnitView.unsupplied_steel` are public) and strictly own aircraft (rival aircraft
/// shortages are private in `PlayerView`).
#[allow(clippy::too_many_arguments)]
fn record_unit_shortage(
    rules: legatum_core::experiments::RuleExperiments,
    supply: &mut Vec<legatum_core::resources::SupplyRecord>,
    ind_supply: &mut Vec<legatum_core::industry::IndustrySupplyRecord>,
    id: UnitId,
    kind: UnitKind,
    siege: bool,
    unsupplied: Option<legatum_core::resources::Resource>,
    unsupplied_mfg: [Option<legatum_core::industry::ManufacturedGood>; 2],
    unsupplied_siege_steel: bool,
    unsupplied_steel: bool,
) {
    use legatum_core::resources::{SupplyRecord, SupplyUser, siege_need_in, unit_need_in};
    if let Some(res) = unsupplied {
        let user = if unit_need_in(rules, kind) == Some(res) {
            Some(SupplyUser::Unit { unit: id })
        } else if siege && siege_need_in(rules) == Some(res) {
            Some(SupplyUser::Siege { unit: id })
        } else {
            None
        };
        if let Some(user) = user {
            supply.push(SupplyRecord {
                user,
                resource: res,
                since: 0,
                idle: true,
            });
        }
    }
    for material in unsupplied_mfg.into_iter().flatten() {
        ind_supply.push(legatum_core::industry::IndustrySupplyRecord {
            user: SupplyUser::Unit { unit: id },
            material,
            since: 0,
            idle: true,
            bottleneck: None,
        });
    }
    if unsupplied_mfg[0].is_none() && unsupplied_steel && !unsupplied_siege_steel {
        let material = legatum_core::industry::unit_manufactured_need(kind)
            .unwrap_or(legatum_core::industry::ManufacturedGood::Steel);
        ind_supply.push(legatum_core::industry::IndustrySupplyRecord {
            user: SupplyUser::Unit { unit: id },
            material,
            since: 0,
            idle: true,
            bottleneck: None,
        });
    }
    if unsupplied_siege_steel && siege {
        ind_supply.push(legatum_core::industry::IndustrySupplyRecord {
            user: SupplyUser::Siege { unit: id },
            material: legatum_core::industry::ManufacturedGood::Steel,
            since: 0,
            idle: true,
            bottleneck: None,
        });
    }
}

/// Merge newly recorded supply shortages into `player`, keeping `supply` and `industry_supply`
/// deterministically sorted and deduplicated (required for `binary_search` in `crates/core`).
fn merge_shortages(
    player: &mut legatum_core::state::Player,
    records: Vec<legatum_core::resources::SupplyRecord>,
    ind_records: Vec<legatum_core::industry::IndustrySupplyRecord>,
) {
    if !records.is_empty() {
        player.supply.extend(records);
        player.supply.sort_by_key(|a| a.user);
        player.supply.dedup_by(|a, b| a.user == b.user);
    }
    if !ind_records.is_empty() {
        player.industry_supply.extend(ind_records);
        player.industry_supply.sort_by_key(|a| (a.user, a.material));
        player
            .industry_supply
            .dedup_by(|a, b| a.user == b.user && a.material == b.material);
    }
}

/// The treaties between teams, without their wars' costs or open offers.
pub(crate) fn relations_only(
    state: &GameState,
    relations: &[legatum_core::diplomacy::Relation],
) -> legatum_core::diplomacy::DiplomacyState {
    let teams = state.players.iter().map(|p| p.team);
    let mut d = legatum_core::diplomacy::DiplomacyState::new(teams);
    d.relations = relations.to_vec();
    d
}

impl Arena {
    /// Local tactical arena built strictly from `PlayerView`.
    fn from_view(view: &PlayerView, theater: &Theater, seed: u64, arena_window: i32) -> Self {
        let window = Window::around(theater.center, arena_window, view.width, view.height);
        let Window { c0, r0, w, h } = window;
        let me = view.me;
        let enemy_team = view.team_of(theater.enemy);
        let is_hostile = |owner: PlayerId| {
            owner != me
                && !owner.is_barbarian()
                && view.team_of(owner) == enemy_team
                && view.at_war(me, owner)
        };
        let is_combatant = |owner: PlayerId| owner == me || is_hostile(owner);
        // Another empire's soldier in a combatant's city. It comes into the arena with its treaties,
        // so it fights beside the city or steps aside for an empire at Peace with it, as in the game.
        let guards: BTreeSet<UnitId> = view
            .units
            .iter()
            .filter(|u| {
                u.military
                    && !u.owner.is_barbarian()
                    && !is_combatant(u.owner)
                    && window.holds(u.pos)
                    && (view.cities.iter()).any(|c| c.pos == u.pos && is_combatant(c.owner))
            })
            .map(|u| u.id)
            .collect();

        // Cities inside the window belonging to me or at-war enemies.
        let mut cities = FlatMap::new();
        for c in &view.cities {
            if is_combatant(c.owner) && window.holds(c.pos) {
                let mut city = determinize::city_from_view(c, view.turn, me);
                window.shift_city(&mut city);
                cities.insert(city.id, city);
            }
        }

        // Neutral/allied cities inside the window are treated as impassable so we never step in.
        let blocked_cities: BTreeSet<Hex> = view
            .cities
            .iter()
            .filter(|c| !is_combatant(c.owner) && window.holds(c.pos))
            .map(|c| c.pos)
            .collect();

        // Visible non-aircraft units belonging to non-combatants inside the window.
        // Checked strictly on opened non-combatant tiles so combatant/unowned tiles (including
        // tiles holding Barbarians) stay unchanged.
        let blocked_non_combatant_units: BTreeSet<Hex> = view
            .units
            .iter()
            .filter(|u| !is_combatant(u.owner) && !data::is_aircraft(u.kind) && window.holds(u.pos))
            .map(|u| u.pos)
            .collect();

        // A non-combatant's land is opened in the arena only when BOTH combatants may legally
        // enter it (Alliance, Open Borders, Yam Relay Station / CourierHall, or co-belligerent war
        // passage). Opened tiles have `tile.owner = None` (unpillageable per
        // `pillage_blocker`, exact `HEAL_FIELD` parity per `resting_heal`).
        let mutually_passable = |o: PlayerId| {
            !o.is_barbarian()
                && view.passage_allowed(me, UnitKind::Spearman, Some(o))
                && view.passage_allowed(theater.enemy, UnitKind::Spearman, Some(o))
        };

        // Tiles: strictly from view.tiles. Unexplored tiles or closed neutral land -> Ocean.
        debug_assert_eq!(
            r0 & 1,
            0,
            "Window::around must produce an even row offset to preserve odd-r river directions"
        );
        // Ocean marks walls in this local map. Represent known, navigable deep
        // water as Coast, which has the same movement and combat rules.
        let ocean_open = view.can_cross_ocean(me);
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
                    let closed_neutral = blocked_cities.contains(&real_hex)
                        || tv.owner.is_some_and(|o| {
                            !is_combatant(o)
                                && !(mutually_passable(o)
                                    && !blocked_non_combatant_units.contains(&real_hex))
                        });
                    if closed_neutral {
                        tile.terrain = Terrain::Ocean;
                    } else {
                        tile.terrain = if ocean_open && terrain == Terrain::Ocean {
                            Terrain::Coast
                        } else {
                            terrain
                        };
                        if terrain.is_land() {
                            tile.river = tv.river & 0x3f;
                        }
                        tile.owner = tv.owner.filter(|o| is_combatant(*o));
                        tile.road = tv.road;
                        tile.improved = tv.improvement.is_some();
                        tile.pillaged = tv.improvement.is_some_and(|imp| imp.pillaged);
                    }
                }
            }
        }
        // Clear river edge bits pointing outside the arena window or into non-land tiles
        // (unexplored / closed-neutral Ocean or water) so arena river edges remain bounded
        // strictly to playable land pairs inside the cutout.
        for i in 0..map.len() {
            let mask = map.tiles[i].river;
            if mask == 0 {
                continue;
            }
            let a = map.hex_at(i);
            let mut kept = 0u8;
            for dir in 0..6 {
                let bit = 1u8 << dir;
                if (mask & bit) != 0
                    && map
                        .get(a.neighbor(dir))
                        .is_some_and(|nb| nb.terrain.is_land())
                {
                    kept |= bit;
                }
            }
            map.tiles[i].river = kept;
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
        let all_war = std::mem::replace(&mut setup.legacy_all_war, true);
        setup.barbarians = false;
        // Local coordinates have no continental boundary.
        setup.rule_experiments.colonies = false;
        setup.width = w;
        setup.height = h;

        // The arena drops the treaties, not the game's rule that a captured city is occupied.
        let mut s = blank_game(&setup, map);
        s.setup.legacy_all_war = all_war;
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
        let rules = s.setup.rule_experiments;
        let mut shortages_by_owner: BTreeMap<
            PlayerId,
            (
                Vec<legatum_core::resources::SupplyRecord>,
                Vec<legatum_core::industry::IndustrySupplyRecord>,
            ),
        > = BTreeMap::new();
        for u in &view.units {
            next_unit = next_unit.max(u.id.0 + 1);
            if !(is_combatant(u.owner) || guards.contains(&u.id))
                || !window.holds(u.pos)
                || data::is_aircraft(u.kind)
            {
                continue;
            }
            let mut unit = determinize::unit_from_view(u, view);
            window.shift_unit(&mut unit);
            let unit_pos = unit.pos;
            occupied.insert(unit_pos);
            s.units.insert(unit.id, unit);
            // Import public supply/manufactured shortages for both `me` and visible combatant rivals.
            if u.unsupplied.is_some()
                || u.unsupplied_manufactured.is_some()
                || u.unsupplied_siege_steel
                || u.unsupplied_steel
            {
                let (records, ind_supply) = shortages_by_owner.entry(u.owner).or_default();
                record_unit_shortage(
                    rules,
                    records,
                    ind_supply,
                    u.id,
                    u.kind,
                    u.siege,
                    u.unsupplied,
                    [u.unsupplied_manufactured, u.also_unsupplied],
                    u.unsupplied_siege_steel,
                    u.unsupplied_steel,
                );
            }
            // Import visible enemy garrison occupation lock when the occupying war is between
            // active arena combatants (`from` alive in arena, different team from `u.owner`).
            // A third empire's lock comes with its city's public `occupied_from`, below.
            if is_hostile(u.owner)
                && let Some(from) = u.occupation_lock
                && is_combatant(from)
                && view.team_of(from) != view.team_of(u.owner)
                && s.player(from).alive
                && let Some(cid) = s.map.get(unit_pos).and_then(|t| t.city)
                && let Some(city) = s.cities.get_mut(&cid)
                && city.owner == u.owner
                && city.occupied_from.is_none()
            {
                city.occupied_from = Some(from);
            }
        }
        for (owner, (records, ind_supply)) in shortages_by_owner {
            merge_shortages(s.player_mut(owner), records, ind_supply);
        }
        // A city held from an empire outside the arena, a teammate or a third one: its garrison is
        // locked while the two are at War, and the city goes home when that garrison falls or a
        // friend of its owner takes it. That needs the empire alive and the real treaties, as a
        // guard does; the rest of its army stays out of the arena.
        let absent: BTreeSet<PlayerId> = s
            .cities
            .values()
            .filter_map(|c| c.occupied_from)
            .chain(guards.iter().map(|id| s.units[id].owner))
            .filter(|p| !s.player(*p).alive && view.players.iter().any(|v| v.id == *p && v.alive))
            .collect();
        for p in &absent {
            s.player_mut(*p).alive = true;
            s.player_mut(*p).explored = legatum_core::bitset::BitSet::new(tiles_len);
        }
        if !absent.is_empty() && !view.diplomacy.legacy {
            s.diplomacy = Some(relations_only(&s, &view.diplomacy.relations));
        }

        // Recent remembered fog threats inside the window (on non-visible tiles).
        for o in &view.observed_threats {
            next_unit = next_unit.max(o.unit.0 + 1);
            if !is_hostile(o.owner)
                || !window.holds(o.pos)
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
            let pos = window.shift(o.pos);
            if occupied.contains(&pos) || !arena_land_passable(&s, o.owner, pos) {
                continue;
            }
            let unit = determinize::fresh_unit(&s, o.unit, o.owner, o.kind, pos);
            occupied.insert(pos);
            s.units.insert(o.unit, unit);
        }
        s.next_unit_id = next_unit;
        determinize::grant_known_sight(&mut s, view);

        Self { state: s, window }
    }

    /// `order_in` without upgrades, which this search doesn't play: the unit holds instead.
    fn fight_order_in(&self, o: &Order) -> Option<Order> {
        if matches!(o, Order::UpgradeUnit { .. }) {
            return None;
        }
        if let Order::AirStrike { plane, target } = *o {
            return self
                .state
                .aircraft
                .iter()
                .any(|a| a.id == plane)
                .then(|| self.to_arena(target))
                .flatten()
                .map(|at| Order::AirStrike { plane, target: at });
        }
        self.order_in(o)
    }

    /// Enrich an already-built `Arena` with `PlayerView`-only aircraft in strike/guard range of
    /// `theater` (own `view.aircraft` + visible enemy `view.air_sightings`, plus off-window base
    /// cities for exact strike/guard range math and `AirRecon` entries matching `view` sight).
    /// Excludes planes whose `scripted_air` strikes outside `self.window` before inserting into
    /// `self.state.aircraft` so they never act as phantom idle Fighter guards here, inserts
    /// already-committed `jta` strikers from earlier theaters whose targets fall inside
    /// `self.window` (not returned in `own_planes`) so `base_other` replays their damage, and
    /// inserts Fighters held by earlier theaters (`held_planes`, not already committed to an air
    /// order) as fixed passive CAP defenders (not returned in `own_planes`, so this theater cannot
    /// issue new orders for them).
    ///
    /// Explicit per-theater approximation: if separate theater arenas have competing enemy strikes
    /// inside a held Fighter's guard radius, each arena independently sees that held Fighter
    /// available, whereas core resolves at most 1 interception per Fighter per turn in ascending
    /// striker aircraft-ID order (`crates/core/src/rules/air.rs`).
    ///
    /// Returns the sorted list of own non-protected, controllable aircraft IDs in range.
    fn enrich_for_air(
        &mut self,
        view: &PlayerView,
        theater: &Theater,
        scripted_air: &[Order],
        committed_orders: &[Order],
        protected_units: &BTreeSet<UnitId>,
        used_and_held: (&BTreeSet<UnitId>, &BTreeSet<UnitId>),
    ) -> Vec<UnitId> {
        let (used_planes, held_planes) = used_and_held;
        let me = view.me;
        let enemy_team = view.team_of(theater.enemy);
        let is_hostile = |owner: PlayerId| {
            owner != me
                && !owner.is_barbarian()
                && view.team_of(owner) == enemy_team
                && view.at_war(me, owner)
        };

        // Never hijack aircraft that scripted `air.rs` assigned to rebase, heal, scout or upgrade,
        // nor planes assigned to strike a target OUTSIDE this arena window (excluding them before
        // inserting into `self.state.aircraft` ensures a Fighter striking elsewhere never acts as
        // a phantom idle CAP guard inside this theater).
        let non_theater_planes: BTreeSet<UnitId> = scripted_air
            .iter()
            .filter_map(|o| match *o {
                Order::Rebase { plane, .. }
                | Order::AirHeal { plane }
                | Order::AirRecon { plane, .. }
                | Order::UpgradeAircraft { plane, .. } => Some(plane),
                Order::AirStrike { plane, target } if !self.window.holds(target) => Some(plane),
                _ => None,
            })
            .collect();

        // Any own aircraft already committed to an air order in `committed_orders`.
        let committed_air_planes: BTreeSet<UnitId> = committed_orders
            .iter()
            .filter_map(|o| match *o {
                Order::AirStrike { plane, .. }
                | Order::Rebase { plane, .. }
                | Order::AirHeal { plane }
                | Order::AirRecon { plane, .. }
                | Order::UpgradeAircraft { plane, .. } => Some(plane),
                _ => None,
            })
            .collect();

        // Already-committed `jta` strikes from earlier theaters whose targets fall inside this
        // theater's window: copy those planes into `self.state.aircraft` as fixed external actors
        // so `base_other` replays their exact damage in this theater's rollouts.
        let external_in_window_strikers: BTreeSet<UnitId> = committed_orders
            .iter()
            .filter_map(|o| match *o {
                Order::AirStrike { plane, target }
                    if used_planes.contains(&plane) && self.window.holds(target) =>
                {
                    Some(plane)
                }
                _ => None,
            })
            .collect();

        let ensure_base_city = |state: &mut GameState, window: Window, cid: CityId| -> bool {
            if state.cities.contains_key(&cid) {
                return true;
            }
            let Some(cv) = view.cities.iter().find(|c| c.id == cid) else {
                return false;
            };
            let mut city = determinize::city_from_view(cv, view.turn, me);
            window.shift_city(&mut city);
            city.hp = data::CITY_HP;
            state.cities.insert(city.id, city);
            state.next_city_id = state.next_city_id.max(cid.0 + 1);
            true
        };

        let window_radius = self.window.w.max(self.window.h) / 2;
        let mut own_planes = Vec::new();
        let rules = self.state.setup.rule_experiments;
        let mut own_air_supply_records = Vec::new();
        let mut own_air_ind_supply = Vec::new();
        for a in view.aircraft.iter().filter(|a| a.owner == me) {
            let is_external_striker = external_in_window_strikers.contains(&a.id);
            let is_passive_held_guard = !is_external_striker
                && held_planes.contains(&a.id)
                && data::is_fighter(a.kind)
                && !committed_air_planes.contains(&a.id)
                && view
                    .cities
                    .iter()
                    .find(|c| c.id == a.city)
                    .is_some_and(|base| {
                        let guard_rad = data::fighter_guard_radius(a.kind);
                        let reach = data::unit_stats(a.kind).range.max(guard_rad);
                        data::has_unlimited_air_range(a.kind)
                            || base.pos.distance(theater.center)
                                <= (reach + 3).max(guard_rad + window_radius)
                    });
            if !is_external_striker && !is_passive_held_guard {
                if protected_units.contains(&a.id)
                    || used_planes.contains(&a.id)
                    || non_theater_planes.contains(&a.id)
                {
                    continue;
                }
                let Some(base) = view.cities.iter().find(|c| c.id == a.city) else {
                    continue;
                };
                let reach = data::unit_stats(a.kind)
                    .range
                    .max(data::fighter_guard_radius(a.kind));
                if !data::has_unlimited_air_range(a.kind)
                    && base.pos.distance(theater.center) > reach + 3
                {
                    continue;
                }
            }
            if !ensure_base_city(&mut self.state, self.window, a.city) {
                continue;
            }
            self.state.aircraft.push(Aircraft {
                id: a.id,
                kind: a.kind,
                city: a.city,
                hp: a.hp,
                xp: a.xp,
                promotions: a.promotions.clone(),
                name: None,
                record: Default::default(),
            });
            record_unit_shortage(
                rules,
                &mut own_air_supply_records,
                &mut own_air_ind_supply,
                a.id,
                a.kind,
                false,
                a.unsupplied,
                [a.unsupplied_manufactured, a.also_unsupplied],
                false,
                a.unsupplied_steel,
            );
            self.state.next_unit_id = self.state.next_unit_id.max(a.id.0 + 1);
            if !is_external_striker && !is_passive_held_guard {
                own_planes.push(a.id);
            }
        }
        own_planes.sort_unstable();
        merge_shortages(
            self.state.player_mut(me),
            own_air_supply_records,
            own_air_ind_supply,
        );

        // Strictly PlayerView-only visible enemy aircraft (`view.air_sightings`).
        let mut hostile_air_owners: BTreeSet<PlayerId> = BTreeSet::new();
        for s in view.air_sightings.iter().filter(|a| is_hostile(a.owner)) {
            let Some(base) = view.cities.iter().find(|c| c.id == s.city) else {
                continue;
            };
            let reach = data::unit_stats(s.kind)
                .range
                .max(data::fighter_guard_radius(s.kind));
            if !data::has_unlimited_air_range(s.kind)
                && base.pos.distance(theater.center) > reach + 3
            {
                continue;
            }
            if !ensure_base_city(&mut self.state, self.window, s.city) {
                continue;
            }
            let id = self.state.alloc_unit_id();
            self.state.aircraft.push(Aircraft {
                id,
                kind: s.kind,
                city: s.city,
                hp: data::UNIT_HP,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            hostile_air_owners.insert(s.owner);
        }

        // Sync arena sight for Turn-1 air strike validation (`battle::check_visible`) strictly
        // to tiles already visible in `real_view` (or our units/cities for visible hostile air).
        if !self.state.aircraft.is_empty() {
            let recon_turn = self.state.turn.saturating_sub(1);
            if !own_planes.is_empty() || !external_in_window_strikers.is_empty() {
                let mut seen_targets: BTreeSet<Hex> = BTreeSet::new();
                for u in view.units.iter().filter(|u| {
                    is_hostile(u.owner)
                        && self.window.holds(u.pos)
                        && view.tile(u.pos).is_some_and(|t| t.visible)
                }) {
                    if let Some(at) = self.to_arena(u.pos) {
                        seen_targets.insert(at);
                    }
                }
                for c in view.cities.iter().filter(|c| {
                    is_hostile(c.owner)
                        && c.visible
                        && self.window.holds(c.pos)
                        && view.tile(c.pos).is_some_and(|t| t.visible)
                }) {
                    if let Some(at) = self.to_arena(c.pos) {
                        seen_targets.insert(at);
                    }
                }
                for target in seen_targets {
                    self.state.air_recons.push(AirRecon {
                        owner: me,
                        target,
                        turn: recon_turn,
                    });
                }
            }
            for owner in hostile_air_owners {
                if let Some(center) = self.to_arena(theater.center) {
                    self.state.air_recons.push(AirRecon {
                        owner,
                        target: center,
                        turn: recon_turn,
                    });
                }
            }
        }

        own_planes
    }

    /// Whether an arena order can stand in the real game. The arena turns closed neutral land
    /// into Ocean and gives every unit its moves back, so a shot can look clear there that the
    /// core refuses: fired from closed foreign land, across a neutral Forest or Mountains, or by
    /// a unit with no moves left this turn. Shots are checked on the real view.
    #[cfg(test)]
    fn shot_ok(&self, view: &PlayerView, o: &Order) -> bool {
        self.shot_ok_for(view, o, false)
    }

    /// `shot_ok` with optional `require_visible`: under `profile.air`, `enrich_for_air` adds
    /// radius-2 `AirRecon` entries around visible enemies, which can reveal adjacent
    /// `observed_threats` inside the arena; requiring `view.tile(real_target).visible` prevents
    /// emitting illegal ranged shots into real-game fog.
    fn shot_ok_for(&self, view: &PlayerView, o: &Order, require_visible: bool) -> bool {
        let Order::RangedAttack { unit, target } = *o else {
            return true;
        };
        let real_target = self.to_real(target);
        if require_visible && !view.tile(real_target).is_some_and(|t| t.visible) {
            return false;
        }
        view.units
            .iter()
            .find(|u| u.id == unit)
            .is_none_or(|u| u.moves_left > 0 && ranged_shot_clear(view, u, real_target))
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
            state.at_war(cowner, u.owner)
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

/// Core-math melee trade against an enemy city (shared by deep & v2 continuations).
/// Uses core `battle::siege_cover`, `combat::wall_damage_percent` (50% without siege,
/// 75% partial siege, 100% full/built-in siege), and the `-20%` river-crossing melee
/// penalty when `u.pos` is adjacent to `city_pos` across a river edge.
#[allow(clippy::too_many_arguments)]
fn melee_city_trade(
    state: &GameState,
    u: &legatum_core::state::Unit,
    u_str: i32,
    city_pos: Hex,
    city_def: i32,
    wall_tier: u8,
    walls_hp: i32,
) -> (i32, i32) {
    let river_penalty = if state.map.has_river_between(u.pos, city_pos) {
        u_str * legatum_core::combat::RIVER_CROSSING_PENALTY_PERCENT / 100
    } else {
        0
    };
    let atk_str = u_str - (data::UNIT_HP - u.hp).max(0) / 10 - river_penalty;
    let raw_hit = legatum_core::combat::damage(atk_str, city_def, 100);
    let wall_pct = if walls_hp > 0 {
        let covered = legatum_core::rules::battle::siege_cover(state, u);
        legatum_core::combat::wall_damage_percent(wall_tier, covered, false)
    } else {
        100
    };
    let hit = raw_hit * wall_pct / 100;
    let retal = legatum_core::combat::damage(city_def, atk_str, 100);
    (hit, retal)
}

/// Core-aligned melee-vs-city trade used strictly by Tactical v2 continuations (`jtd=3`).
/// Leaves `melee_city_trade` untouched so `jtd=0|1|2` stays bit-exact.
/// Models attacker-specific `siege_cover` city defense (`city_defs[covered > 0]`), single-OR
/// raw/Steel supply shortage (`resources::unit_is_unsupplied`), `-33%` mounted-vs-city penalty,
/// `-20%` river-crossing penalty, and exact `combat::city_hit` Walls-bar spillover.
#[allow(clippy::too_many_arguments)]
fn melee_city_trade_v2(
    state: &GameState,
    u: &legatum_core::state::Unit,
    u_str: i32,
    city_pos: Hex,
    city_defs: [i32; 2],
    wall_tier: u8,
    city_hp: i32,
    walls_hp: i32,
) -> (i32, i32) {
    let covered = legatum_core::rules::battle::siege_cover(state, u);
    let city_def = city_defs[usize::from(covered > 0)];
    let unsup_penalty = if legatum_core::resources::unit_is_unsupplied(state, u) {
        legatum_core::resources::unsupplied_penalty(u_str)
    } else {
        0
    };
    let mounted_penalty = legatum_core::combat::mounted_city_penalty_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.made_by(u),
        u.kind,
        false,
    );
    let river_penalty = if state.map.has_river_between(u.pos, city_pos) {
        u_str * legatum_core::combat::RIVER_CROSSING_PENALTY_PERCENT / 100
    } else {
        0
    };
    let atk_str = (u_str
        - (data::UNIT_HP - u.hp).max(0) / 10
        - unsup_penalty
        - mounted_penalty
        - river_penalty)
        .max(1);
    let raw_hit = legatum_core::combat::damage(atk_str, city_def, 100);
    let wall_pct = if walls_hp > 0 {
        legatum_core::combat::wall_damage_percent(wall_tier, covered, false)
    } else {
        100
    };
    let res = legatum_core::combat::city_hit(walls_hp, city_hp, raw_hit, wall_pct);
    let retal = legatum_core::combat::damage(city_def, atk_str, 100);
    (res.walls + res.hp, retal)
}

/// Core-LOS check from `&GameState` (shared by base, deep, and v2 continuations).
fn can_fire_from_state(
    state: &GameState,
    u: &legatum_core::state::Unit,
    range: i32,
    knows_steel: bool,
    walled_garrison: bool,
    target: Hex,
) -> bool {
    u.pos.distance(target) <= range
        && legatum_core::los::ranged_clear_with_tech(
            u.kind,
            knows_steel,
            walled_garrison,
            u.pos,
            target,
            |h| state.map.get(h).map(|t| t.terrain),
        )
}

/// Whether `u` can step into an already-garrisoned own city as a city-defense supporter.
/// Matches `crates/core/src/rules/movement.rs::reserves`, which requires `attacks_in_melee`.
fn can_step_into_city_supporter(
    arena: &Arena,
    u: &UnitView,
    moves: i32,
    dist_cost: &BTreeMap<Hex, i32>,
    city_pos: Hex,
) -> bool {
    if !data::attacks_in_melee(u.kind) || u.pos == city_pos || u.pos.distance(city_pos) > moves {
        return false;
    }
    let arena_u = &arena.state.units[&u.id];
    city_pos.neighbors().into_iter().any(|nbr| {
        dist_cost.get(&nbr).is_some_and(|&spent| {
            arena
                .state
                .unit_step_cost_from(arena_u, nbr, city_pos)
                .is_some_and(|s| legatum_core::rules::movement::can_step(moves - spent, moves, s))
        })
    })
}

/// Ultra-fast continuation policy directly on `&GameState` (zero `PlayerView` allocation!).
/// Focus-fires low-HP enemies, breaches/storms target cities, holds threatened garrisons, and
/// advances melee units toward the objective so multi-turn sieges play out realistically.
fn fast_tactical_orders_state(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
) -> Vec<Order> {
    fast_tactical_orders_inner(state, me, target_city, false, false)
}

/// Deep-mode Turn 2..H continuation (and counter-focus foe response) directly on `&GameState`.
///
/// Tracks effective city HP (`hp + walls_hp`), core city defense strength, and combined squad
/// assault mass so multi-turn walled-city storms follow through across Turns 2..H without
/// suiciding into high-defense cities. When `focus_threats` is true (opponent counter-focus
/// mode), prioritizes killing the most wounded/dangerous attacker rather than chipping a city.
fn fast_tactical_orders_state_deep(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
    focus_threats: bool,
) -> Vec<Order> {
    fast_tactical_orders_inner(state, me, target_city, true, focus_threats)
}

fn fast_tactical_orders_inner(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
    deep: bool,
    focus_threats: bool,
) -> Vec<Order> {
    tactical_orders_for_roster(state, me, target_city, deep, focus_threats, None)
}

fn tactical_orders_for_roster(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
    deep: bool,
    focus_threats: bool,
    roster: Option<&[UnitId]>,
) -> Vec<Order> {
    let assigned = |id| roster.is_none_or(|ids| ids.contains(&id));
    let faction = state.player(me).faction;
    let foes: Vec<(UnitId, Hex, i32, i32, i32)> = state
        .units
        .values()
        .filter(|u| {
            let hostile = if deep {
                state.at_war(me, u.owner)
            } else {
                u.owner != me
            };
            hostile && is_combat_unit(u.kind)
        })
        .map(|u| {
            let f = state.player(u.owner).faction;
            let st = data::unit_stats_for(f, u.kind);
            let prio = if focus_threats {
                st.strength.max(st.ranged) * 3
                    + if st.ranged > 0 { 40 } else { 0 }
                    + if data::siege_city_bonus(u.kind) > 0 {
                        60
                    } else {
                        0
                    }
                    + (100 - u.hp)
            } else {
                0
            };
            (u.id, u.pos, u.hp, st.strength.max(1), prio)
        })
        .collect();
    let enemy_city = target_city
        .and_then(|id| state.cities.get(&id))
        .filter(|c| {
            if deep {
                state.at_war(me, c.owner)
            } else {
                c.owner != me
            }
        })
        .map(|c| {
            let (walls_hp, city_def, wall_tier) = if deep {
                (
                    c.walls_hp(),
                    legatum_core::combat::city_defense_vs_total(
                        state.setup.rule_experiments,
                        state.player(c.owner).faction,
                        c.population,
                        c.wall_tier(),
                        0,
                        c.hp,
                        legatum_core::eras::era_of(state, c.owner),
                    ),
                    c.wall_tier(),
                )
            } else {
                (0, 0, 0)
            };
            (c.pos, c.hp, walls_hp, city_def, wall_tier)
        });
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
    let mut claimed: Vec<Hex> = Vec::new();

    // Pass 1: Ranged units (in deep mode, also step out-of-range healthy shooters closer).
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && assigned(u.id) && is_combat_unit(u.kind))
    {
        let stats = data::unit_stats_for(faction, u.kind);
        if stats.ranged <= 0
            || state
                .map
                .get(u.pos)
                .is_some_and(|t| state.setup.rule_experiments.embarked_on(t.terrain))
        {
            continue;
        }
        let walled_garrison = own_cities.contains(&u.pos)
            && state
                .cities
                .values()
                .any(|c| c.owner == me && c.pos == u.pos && c.wall_tier() > 0);
        let can_fire = |target| {
            can_fire_from_state(state, u, stats.range, knows_steel, walled_garrison, target)
        };
        let best_foe = if focus_threats {
            foes.iter()
                .filter(|&&(_, pos, _, _, _)| can_fire(pos))
                .max_by_key(|&&(id, _, hp, _, prio)| (hp <= 45, prio, std::cmp::Reverse(id)))
        } else {
            foes.iter()
                .filter(|&&(_, pos, _, _, _)| can_fire(pos))
                .min_by_key(|&&(id, _, hp, _, _)| (hp, id))
        };
        if let Some(&(_, fpos, fhp, _, _)) = best_foe
            && (focus_threats || fhp <= 40)
        {
            out.push(Order::RangedAttack {
                unit: u.id,
                target: fpos,
            });
            continue;
        }
        if let Some((cpos, _, walls_hp, city_def, _)) = enemy_city
            && can_fire(cpos)
        {
            est_city_dmg += if deep {
                let siege_bonus = if data::siege_city_bonus(u.kind) > 0 {
                    stats.ranged / 2
                } else {
                    0
                };
                let raw = legatum_core::combat::damage(stats.ranged + siege_bonus, city_def, 100);
                if walls_hp > 0 && data::siege_city_bonus(u.kind) == 0 {
                    raw * legatum_core::combat::WALLS_DAMAGE_PERCENT / 100
                } else {
                    raw
                }
            } else {
                (stats.ranged * 2 / 3).max(15)
            };
            out.push(Order::RangedAttack {
                unit: u.id,
                target: cpos,
            });
            continue;
        }
        if let Some(&(_, fpos, _, _, _)) = best_foe {
            out.push(Order::RangedAttack {
                unit: u.id,
                target: fpos,
            });
            continue;
        }
        if deep
            && !own_cities.contains(&u.pos)
            && u.hp >= 55
            && let Some((cpos, _, _, _, _)) = enemy_city
            && u.pos.distance(cpos) > stats.range
        {
            let cur_d = u.pos.distance(cpos);
            if let Some(step) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    arena_land_passable(state, me, *n)
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && n.distance(cpos) < cur_d
                })
                .min_by_key(|n| (n.distance(cpos), *n))
            {
                claimed.push(step);
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: step,
                });
            }
        }
    }

    // Deep mode: estimate surviving melee assault mass in reach of the enemy city so Turn 2..H
    // storms press crackable walled cities without counting suicidal units.
    let (melee_in_reach, est_total_city_dmg) = if deep
        && !focus_threats
        && let Some((cpos, chp, walls_hp, city_def, wall_tier)) = enemy_city
    {
        let eff_hp = chp + walls_hp;
        let mut count = 0usize;
        let mut melee_dmg = 0i32;
        for u in state
            .units
            .values()
            .filter(|u| u.owner == me && assigned(u.id) && is_combat_unit(u.kind) && u.hp >= 40)
        {
            let stats = data::unit_stats_for(faction, u.kind);
            if stats.ranged > 0 && !crate::composition::charges(u.kind) {
                continue;
            }
            if stats.ranged > 0 && out.iter().any(|o| order_unit(o) == Some(u.id)) {
                continue;
            }
            if own_cities.contains(&u.pos) {
                continue;
            }
            let moves = state.unit_moves_of(u).max(1);
            if u.pos.distance(cpos) <= moves {
                let (hit, retal) = melee_city_trade(
                    state,
                    u,
                    stats.strength,
                    cpos,
                    city_def,
                    wall_tier,
                    walls_hp,
                );
                if u.hp > retal + 10 || chp == 0 || eff_hp <= est_city_dmg {
                    count += 1;
                    melee_dmg += hit;
                }
            }
        }
        (count, est_city_dmg + melee_dmg)
    } else {
        (0, est_city_dmg)
    };

    // Deep mode: melee attacks onto a hostile city tile fight city defense (not just the
    // garrison), so they must go through the city-assault `storm` path, never `target_foe`.
    let is_enemy_city_tile = |pos: Hex| {
        deep && state
            .cities
            .values()
            .any(|c| c.pos == pos && state.at_war(me, c.owner))
    };
    let target_walls_damaged = target_city
        .and_then(|id| state.cities.get(&id))
        .is_some_and(|c| c.walls_damage > 0);
    let city_assaultable = !deep
        || enemy_city.is_some_and(|(cpos, chp, walls_hp, _, _)| {
            walls_hp == 0
                || chp < data::CITY_HP
                || target_walls_damaged
                || est_city_dmg > 0
                || (est_total_city_dmg > 0 && chp + walls_hp <= est_total_city_dmg * 3)
                || state.units.values().any(|u| {
                    if u.owner != me || !assigned(u.id) || !is_combat_unit(u.kind) {
                        return false;
                    }
                    let st = data::unit_stats_for(faction, u.kind);
                    (st.ranged > 0 && u.pos.distance(cpos) <= st.range + 2)
                        || (data::has_siege(u.kind, u.siege)
                            && u.pos.distance(cpos) <= st.range.max(1) + 2)
                })
        });

    // Pass 2: Melee units (strength-aware attacks, breach/storm, hold garrison, or advance).
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && assigned(u.id) && is_combat_unit(u.kind))
    {
        let stats = data::unit_stats_for(faction, u.kind);
        if stats.ranged > 0 && !crate::composition::charges(u.kind) {
            continue;
        }
        if stats.ranged > 0 && out.iter().any(|o| order_unit(o) == Some(u.id)) {
            continue;
        }
        let moves = state.unit_moves_of(u).max(1);
        let my_str = stats.strength.max(1);

        // Garrison in own threatened city holds the city.
        if own_cities.contains(&u.pos)
            && foes
                .iter()
                .any(|&(_, fpos, _, _, _)| fpos.distance(u.pos) <= 3)
        {
            out.push(Order::SkipUnit { unit: u.id });
            continue;
        }

        // Storm enemy city.
        if let Some((cpos, chp, walls_hp, city_def, wall_tier)) = enemy_city
            && u.pos.distance(cpos) <= moves
        {
            let storm = if !deep {
                chp <= est_city_dmg || (u.hp >= 65 && chp <= 45)
            } else if focus_threats {
                false
            } else {
                let eff_hp = chp + walls_hp;
                let (unit_hit, retal) = melee_city_trade(
                    state,
                    u,
                    stats.strength,
                    cpos,
                    city_def,
                    wall_tier,
                    walls_hp,
                );
                let survives = u.hp > retal + 10;
                let breach_now = eff_hp <= est_total_city_dmg
                    && (chp == 0 || eff_hp <= est_city_dmg || (u.hp >= 30 && u.hp > retal));
                let crackable = est_total_city_dmg > 0 && eff_hp <= est_total_city_dmg * 3;
                let coordinated_press = survives
                    && crackable
                    && unit_hit >= 10
                    && u.hp >= 50
                    && (eff_hp <= est_total_city_dmg * 2 || (melee_in_reach >= 2 && u.hp >= 60));
                breach_now || coordinated_press
            };
            if storm {
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: cpos,
                });
                continue;
            }
        }

        // Attack reachable enemy at reasonable strength-adjusted odds.
        let target_foe = if focus_threats {
            foes.iter()
                .filter(|&&(_, fpos, fhp, fstr, _)| {
                    !is_enemy_city_tile(fpos)
                        && fpos.distance(u.pos) <= moves
                        && (fhp <= 40 || my_str * u.hp * 100 >= fstr * fhp * 65)
                })
                .max_by_key(|&&(id, _, fhp, _, prio)| (fhp <= 40, prio, std::cmp::Reverse(id)))
        } else {
            foes.iter()
                .filter(|&&(_, fpos, fhp, fstr, _)| {
                    !is_enemy_city_tile(fpos)
                        && fpos.distance(u.pos) <= moves
                        && (fhp <= 30 || my_str * u.hp * 100 >= fstr * fhp * 70)
                })
                .min_by_key(|&&(id, _, hp, _, _)| (hp, id))
        };
        if let Some(&(_, fpos, _, _, _)) = target_foe {
            out.push(Order::MoveUnit {
                unit: u.id,
                to: fpos,
            });
            continue;
        }

        // Otherwise advance 1 step toward objective (assaultable enemy city or nearest exposed foe).
        // In deep mode, do not march melee units blindly into bombardment range of an undamaged,
        // uncrackable walled fortress with no ranged/siege support.
        let goal = enemy_city
            .filter(|_| city_assaultable)
            .map(|(p, _, _, _, _)| p)
            .or_else(|| {
                foes.iter()
                    .filter(|&&(_, p, _, _, _)| !is_enemy_city_tile(p))
                    .min_by_key(|&&(id, p, _, _, _)| (p.distance(u.pos), id))
                    .map(|&(_, p, _, _, _)| p)
            });
        if let Some(goal) = goal
            && u.hp >= 45
            && (!deep || u.pos.distance(goal) > 1)
        {
            let cur_d = u.pos.distance(goal);
            if let Some(step) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    arena_land_passable(state, me, *n)
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && !is_enemy_city_tile(*n)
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

/// Continuation / foe-response mode for `jtd >= 3` (`LiveTactical v2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContinuationMode {
    /// Balanced v2 continuation with spillover HP tracking, emergency city garrisoning,
    /// siege-aware storms, and wounded retreat.
    Standard,
    /// Counter-focus / anti-siege mode: prioritizes killing enemy siege, ranged, and wounded
    /// attackers while garrisoning empty threatened own cities.
    AntiSiege,
    /// Aggressive city-rush mode (used by attacker in Defend theaters): concentrates ranged
    /// bombardment and melee storms onto the threatened target city.
    CityRush,
    /// Defensive hold mode (used by defender in Attack/Field theaters): fortifies/reinforces
    /// threatened cities, retreats wounded units, shoots closest stormers, and only takes
    /// clearly favorable melee trades.
    DefensiveHold,
}

/// `LiveTactical v2` (`jtd >= 3`) continuation & adversarial foe policy directly on `&GameState`.
///
/// Strictly separated from `fast_tactical_orders_inner` so `jtd=0|1|2` remain 100% bit-identical.
/// Adds spillover HP accounting across friendly attackers (preventing overkill), emergency city
/// garrisoning/support (`attacks_in_melee` for supporters), wounded-unit retreat, built-in +
/// bought siege detection (`data::has_siege`) with core `siege_cover`/`wall_damage_percent`,
/// hostile-city ranged absorption guard (`hp > 0`), and distinct `CityRush`/`DefensiveHold` modes.
fn fast_tactical_orders_state_v2(
    state: &GameState,
    me: PlayerId,
    target_city: Option<CityId>,
    mode: ContinuationMode,
) -> Vec<Order> {
    let faction = state.player(me).faction;
    let own_cities: Vec<(Hex, i32)> = state
        .cities
        .values()
        .filter(|c| c.owner == me)
        .map(|c| (c.pos, c.hp))
        .collect();
    let is_own_city = |pos: Hex| own_cities.iter().any(|&(p, _)| p == pos);

    // (id, pos, hp, strength, is_siege, is_ranged, prio)
    let foes: Vec<(UnitId, Hex, i32, i32, bool, bool, i32)> = state
        .units
        .values()
        .filter(|u| state.at_war(me, u.owner) && is_combat_unit(u.kind))
        .map(|u| {
            let st = state.unit_stats_of(u);
            let unsup = if legatum_core::resources::unit_is_unsupplied(state, u) {
                legatum_core::resources::unsupplied_penalty(st.strength)
            } else {
                0
            };
            let foe_str = (st.strength - unsup).max(1);
            let is_siege = data::has_siege(u.kind, u.siege);
            let is_ranged = st.ranged > 0;
            let near_own_city = own_cities.iter().any(|&(cp, _)| u.pos.distance(cp) <= 2);
            let prio = foe_str.max(st.ranged) * 3
                + if is_ranged { 55 } else { 0 }
                + if is_siege { 100 } else { 0 }
                + if near_own_city { 70 } else { 0 }
                + (100 - u.hp);
            (u.id, u.pos, u.hp, foe_str, is_siege, is_ranged, prio)
        })
        .collect();
    let mut rem_hp: Vec<i32> = foes.iter().map(|f| f.2).collect();

    let enemy_city = target_city
        .and_then(|id| state.cities.get(&id))
        .filter(|c| state.at_war(me, c.owner))
        .map(|c| {
            let walls_hp = c.walls_hp();
            let c_faction = state.player(c.owner).faction;
            let c_era = legatum_core::eras::era_of(state, c.owner);
            let wall_tier = c.wall_tier();
            let city_def_uncovered = legatum_core::combat::city_defense_vs_total(
                state.setup.rule_experiments,
                c_faction,
                c.population,
                wall_tier,
                0,
                c.hp,
                c_era,
            );
            let city_def_covered = if wall_tier >= 1 {
                legatum_core::combat::city_defense_vs_total(
                    state.setup.rule_experiments,
                    c_faction,
                    c.population,
                    wall_tier,
                    1,
                    c.hp,
                    c_era,
                )
            } else {
                city_def_uncovered
            };
            (
                c.pos,
                c.hp,
                walls_hp,
                [city_def_uncovered, city_def_covered],
                wall_tier,
            )
        });

    let is_enemy_city_tile = |pos: Hex| {
        state
            .cities
            .values()
            .any(|c| c.pos == pos && state.at_war(me, c.owner))
    };
    // Core routes ranged attacks on a hostile city tile to the city while city `hp > 0`
    // (`rules::battle::target_at`), so never book a shot on that tile as a unit kill.
    let is_enemy_city_absorbing_shot = |pos: Hex| {
        state
            .cities
            .values()
            .any(|c| c.pos == pos && state.at_war(me, c.owner) && c.hp > 0)
    };

    let occupied: Vec<Hex> = state.units.values().map(|u| u.pos).collect();
    let knows_steel = state.player(me).techs.contains(&TechId::Steel);

    let mut out = Vec::new();
    let mut est_city_dmg = 0i32;
    let mut claimed: Vec<Hex> = Vec::new();

    // Pass 1: Ranged units with spillover HP tracking.
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && is_combat_unit(u.kind))
    {
        let stats = state.unit_stats_of(u);
        if stats.ranged <= 0
            || state
                .map
                .get(u.pos)
                .is_some_and(|t| state.setup.rule_experiments.embarked_on(t.terrain))
        {
            continue;
        }
        let walled_garrison = is_own_city(u.pos)
            && state
                .cities
                .values()
                .any(|c| c.owner == me && c.pos == u.pos && c.wall_tier() > 0);
        let can_fire = |target| {
            can_fire_from_state(state, u, stats.range, knows_steel, walled_garrison, target)
        };
        let is_unit_siege = data::has_siege(u.kind, u.siege);
        let ranged_unsup = if legatum_core::resources::unit_is_unsupplied(state, u) {
            legatum_core::resources::unsupplied_penalty(stats.ranged)
        } else {
            0
        };

        // Estimate ranged damage against foe at index `idx`.
        let est_ranged_dmg = |idx: usize| -> i32 {
            let fstr = foes[idx].3;
            let atk = stats.ranged - (data::UNIT_HP - u.hp).max(0) / 10 - ranged_unsup;
            legatum_core::combat::damage(atk.max(1), fstr, 100)
        };

        let pick_foe = |kill_only_hp: Option<i32>| -> Option<usize> {
            foes.iter()
                .enumerate()
                .filter(|&(idx, &(_, pos, _, _, _, _, _))| {
                    rem_hp[idx] > 0 && !is_enemy_city_absorbing_shot(pos) && can_fire(pos)
                })
                .filter(|&(idx, _)| {
                    kill_only_hp
                        .is_none_or(|cap| rem_hp[idx] <= cap || rem_hp[idx] <= est_ranged_dmg(idx))
                })
                .max_by_key(|&(idx, &(id, pos, _, _, is_siege, is_ranged, prio))| {
                    let kills = rem_hp[idx] <= est_ranged_dmg(idx);
                    match mode {
                        ContinuationMode::AntiSiege => {
                            (kills, is_siege, is_ranged, prio, std::cmp::Reverse(id))
                        }
                        ContinuationMode::DefensiveHold => {
                            let near_city = own_cities
                                .iter()
                                .map(|&(cp, _)| pos.distance(cp))
                                .min()
                                .unwrap_or(99);
                            (
                                kills,
                                near_city <= 1,
                                is_siege,
                                -near_city * 40 + prio,
                                std::cmp::Reverse(id),
                            )
                        }
                        ContinuationMode::Standard | ContinuationMode::CityRush => (
                            kills,
                            false,
                            is_siege,
                            prio - rem_hp[idx] / 2,
                            std::cmp::Reverse(id),
                        ),
                    }
                })
                .map(|(idx, _)| idx)
        };

        let city_in_range = enemy_city.filter(|&(cpos, _, _, _, _)| can_fire(cpos));
        let fire_city = |est: &mut i32,
                         out: &mut Vec<Order>,
                         cpos: Hex,
                         chp: i32,
                         walls_hp: i32,
                         city_defs: [i32; 2],
                         wall_tier: u8| {
            let covered = legatum_core::rules::battle::siege_cover(state, u);
            let city_def = city_defs[usize::from(covered > 0)];
            let atk = (stats.ranged + data::siege_city_bonus(u.kind)
                - (data::UNIT_HP - u.hp).max(0) / 10
                - ranged_unsup)
                .max(1);
            let raw = legatum_core::combat::damage(atk, city_def, 100);
            let wall_pct = if walls_hp > 0 {
                legatum_core::combat::wall_damage_percent(wall_tier, covered, false)
            } else {
                100
            };
            let res = legatum_core::combat::city_hit(walls_hp, chp, raw, wall_pct);
            *est += res.walls + res.hp;
            out.push(Order::RangedAttack {
                unit: u.id,
                target: cpos,
            });
        };

        match mode {
            ContinuationMode::CityRush => {
                // Only divert from city bombardment for an instant <=25 HP kill.
                if let Some(idx) = pick_foe(Some(25)) {
                    rem_hp[idx] -= est_ranged_dmg(idx);
                    out.push(Order::RangedAttack {
                        unit: u.id,
                        target: foes[idx].1,
                    });
                    continue;
                }
                if let Some((cpos, chp, walls_hp, city_defs, wall_tier)) = city_in_range {
                    fire_city(
                        &mut est_city_dmg,
                        &mut out,
                        cpos,
                        chp,
                        walls_hp,
                        city_defs,
                        wall_tier,
                    );
                    continue;
                }
                if let Some(idx) = pick_foe(None) {
                    rem_hp[idx] -= est_ranged_dmg(idx);
                    out.push(Order::RangedAttack {
                        unit: u.id,
                        target: foes[idx].1,
                    });
                    continue;
                }
            }
            ContinuationMode::AntiSiege | ContinuationMode::DefensiveHold => {
                if let Some(idx) = pick_foe(None) {
                    rem_hp[idx] -= est_ranged_dmg(idx);
                    out.push(Order::RangedAttack {
                        unit: u.id,
                        target: foes[idx].1,
                    });
                    continue;
                }
                if mode == ContinuationMode::AntiSiege
                    && let Some((cpos, chp, walls_hp, city_defs, wall_tier)) = city_in_range
                {
                    fire_city(
                        &mut est_city_dmg,
                        &mut out,
                        cpos,
                        chp,
                        walls_hp,
                        city_defs,
                        wall_tier,
                    );
                    continue;
                }
            }
            ContinuationMode::Standard => {
                // Siege units bombard the target city unless a <=25 HP kill is free;
                // ordinary ranged finishes killable foes first, else bombards city, else shoots threat.
                let kill_cap = if is_unit_siege && city_in_range.is_some() {
                    25
                } else {
                    40
                };
                if let Some(idx) = pick_foe(Some(kill_cap)) {
                    rem_hp[idx] -= est_ranged_dmg(idx);
                    out.push(Order::RangedAttack {
                        unit: u.id,
                        target: foes[idx].1,
                    });
                    continue;
                }
                if let Some((cpos, chp, walls_hp, city_defs, wall_tier)) = city_in_range {
                    fire_city(
                        &mut est_city_dmg,
                        &mut out,
                        cpos,
                        chp,
                        walls_hp,
                        city_defs,
                        wall_tier,
                    );
                    continue;
                }
                if let Some(idx) = pick_foe(None) {
                    rem_hp[idx] -= est_ranged_dmg(idx);
                    out.push(Order::RangedAttack {
                        unit: u.id,
                        target: foes[idx].1,
                    });
                    continue;
                }
            }
        }

        // Healthy out-of-range shooters step closer to enemy city (not in DefensiveHold).
        if mode != ContinuationMode::DefensiveHold
            && !is_own_city(u.pos)
            && u.hp >= 55
            && let Some((cpos, _, _, _, _)) = enemy_city
            && u.pos.distance(cpos) > stats.range
        {
            let cur_d = u.pos.distance(cpos);
            if let Some(step) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    arena_land_passable(state, me, *n)
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && n.distance(cpos) < cur_d
                })
                .min_by_key(|n| (n.distance(cpos), *n))
            {
                claimed.push(step);
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: step,
                });
            }
        }
    }

    let (melee_in_reach, est_total_city_dmg) =
        if !matches!(
            mode,
            ContinuationMode::AntiSiege | ContinuationMode::DefensiveHold
        ) && let Some((cpos, chp, walls_hp, city_defs, wall_tier)) = enemy_city
        {
            let eff_hp = chp + walls_hp;
            let retal_margin = if mode == ContinuationMode::CityRush {
                5
            } else {
                10
            };
            let mut count = 0usize;
            let mut melee_dmg = 0i32;
            for u in state
                .units
                .values()
                .filter(|u| u.owner == me && is_combat_unit(u.kind) && u.hp >= 35)
            {
                let stats = state.unit_stats_of(u);
                if stats.ranged > 0 && !crate::composition::charges(u.kind) {
                    continue;
                }
                if stats.ranged > 0 && out.iter().any(|o| order_unit(o) == Some(u.id)) {
                    continue;
                }
                if is_own_city(u.pos) {
                    continue;
                }
                let moves = state.unit_moves_of(u).max(1);
                if u.pos.distance(cpos) <= moves {
                    let (hit, retal) = melee_city_trade_v2(
                        state,
                        u,
                        stats.strength,
                        cpos,
                        city_defs,
                        wall_tier,
                        chp,
                        walls_hp,
                    );
                    if u.hp > retal + retal_margin || chp == 0 || eff_hp <= est_city_dmg {
                        count += 1;
                        melee_dmg += hit;
                    }
                }
            }
            (count, est_city_dmg + melee_dmg)
        } else {
            (0, est_city_dmg)
        };

    let target_walls_damaged = target_city
        .and_then(|id| state.cities.get(&id))
        .is_some_and(|c| c.walls_damage > 0);
    let city_assaultable = mode == ContinuationMode::CityRush
        || enemy_city.is_some_and(|(cpos, chp, walls_hp, _, _)| {
            walls_hp == 0
                || chp < data::CITY_HP
                || target_walls_damaged
                || est_city_dmg > 0
                || (est_total_city_dmg > 0 && chp + walls_hp <= est_total_city_dmg * 3)
                || state.units.values().any(|u| {
                    if u.owner != me || !is_combat_unit(u.kind) {
                        return false;
                    }
                    let st = data::unit_stats_for(faction, u.kind);
                    (st.ranged > 0 && u.pos.distance(cpos) <= st.range + 2)
                        || (data::has_siege(u.kind, u.siege)
                            && u.pos.distance(cpos) <= st.range.max(1) + 2)
                })
        });

    // Identify an own threatened city that urgently needs a garrison or supporter: (pos, occupied).
    let mut urgent_own_city: Option<(Hex, bool)> = own_cities
        .iter()
        .filter(|&&(cpos, _)| foes.iter().any(|f| f.1.distance(cpos) <= 3))
        .find_map(|&(cpos, chp)| {
            let gar = state
                .units
                .values()
                .find(|u| u.owner == me && u.pos == cpos && is_combat_unit(u.kind));
            if gar.is_none() {
                Some((cpos, false))
            } else if (chp <= 80 || mode == ContinuationMode::DefensiveHold)
                && gar.is_some_and(|g| g.hp < 45)
            {
                Some((cpos, true))
            } else {
                None
            }
        });

    // Pass 2: Melee units.
    for u in state
        .units
        .values()
        .filter(|u| u.owner == me && is_combat_unit(u.kind))
    {
        let stats = state.unit_stats_of(u);
        if stats.ranged > 0 && !crate::composition::charges(u.kind) {
            continue;
        }
        if stats.ranged > 0 && out.iter().any(|o| order_unit(o) == Some(u.id)) {
            continue;
        }
        let moves = state.unit_moves_of(u).max(1);
        let melee_unsup = if legatum_core::resources::unit_is_unsupplied(state, u) {
            legatum_core::resources::unsupplied_penalty(stats.strength)
        } else {
            0
        };
        let my_str = (stats.strength - melee_unsup).max(1);

        // Garrison in own threatened city holds the city.
        if is_own_city(u.pos) && foes.iter().any(|f| f.1.distance(u.pos) <= 3) {
            out.push(Order::SkipUnit { unit: u.id });
            continue;
        }

        // Emergency garrisoning / city support (supporters into an occupied city must be
        // `attacks_in_melee` per `rules::movement::reserves`).
        if let Some((cpos, city_occupied)) = urgent_own_city
            && u.hp >= 40
            && u.pos.distance(cpos) <= moves
            && (!city_occupied || data::attacks_in_melee(u.kind))
        {
            urgent_own_city = None;
            out.push(Order::MoveUnit {
                unit: u.id,
                to: cpos,
            });
            continue;
        }

        // Storm enemy city.
        if let Some((cpos, chp, walls_hp, city_defs, wall_tier)) = enemy_city
            && u.pos.distance(cpos) <= moves
            && !matches!(
                mode,
                ContinuationMode::AntiSiege | ContinuationMode::DefensiveHold
            )
        {
            let eff_hp = chp + walls_hp;
            let (unit_hit, retal) = melee_city_trade_v2(
                state,
                u,
                stats.strength,
                cpos,
                city_defs,
                wall_tier,
                chp,
                walls_hp,
            );
            let storm = if mode == ContinuationMode::CityRush {
                let survives = u.hp > retal + 5;
                let finish = chp == 0
                    || eff_hp <= est_city_dmg
                    || (eff_hp <= est_total_city_dmg && u.hp >= 25 && u.hp > retal);
                let press = survives && unit_hit >= 8 && u.hp >= 40;
                finish || press
            } else {
                let survives = u.hp > retal + 10;
                let breach_now = eff_hp <= est_total_city_dmg
                    && (chp == 0 || eff_hp <= est_city_dmg || (u.hp >= 30 && u.hp > retal));
                let crackable = est_total_city_dmg > 0 && eff_hp <= est_total_city_dmg * 3;
                let coordinated_press = survives
                    && crackable
                    && unit_hit >= 10
                    && u.hp >= 50
                    && (eff_hp <= est_total_city_dmg * 2 || (melee_in_reach >= 2 && u.hp >= 60));
                breach_now || coordinated_press
            };
            if storm {
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: cpos,
                });
                continue;
            }
        }

        // Attack reachable enemy with spillover HP tracking.
        let atk_str = (my_str - (data::UNIT_HP - u.hp).max(0) / 10).max(1);
        let best_foe_idx = foes
            .iter()
            .enumerate()
            .filter(|&(idx, &(_, fpos, fhp, fstr, _, _, _))| {
                rem_hp[idx] > 0
                    && !is_enemy_city_tile(fpos)
                    && fpos.distance(u.pos) <= moves
                    && match mode {
                        ContinuationMode::AntiSiege => {
                            fhp <= 40 || my_str * u.hp * 100 >= fstr * fhp * 65
                        }
                        ContinuationMode::DefensiveHold => {
                            fhp <= 25 || (u.hp >= 55 && my_str * u.hp * 100 >= fstr * fhp * 115)
                        }
                        ContinuationMode::Standard | ContinuationMode::CityRush => {
                            fhp <= 30 || my_str * u.hp * 100 >= fstr * fhp * 70
                        }
                    }
            })
            .max_by_key(|&(idx, &(id, _, _, fstr, is_siege, is_ranged, prio))| {
                let dmg = legatum_core::combat::damage(atk_str, fstr, 100);
                let kills = rem_hp[idx] <= dmg;
                match mode {
                    ContinuationMode::AntiSiege => {
                        (kills, is_siege, is_ranged, prio, std::cmp::Reverse(id))
                    }
                    ContinuationMode::Standard
                    | ContinuationMode::CityRush
                    | ContinuationMode::DefensiveHold => (
                        kills,
                        is_siege,
                        false,
                        prio - rem_hp[idx],
                        std::cmp::Reverse(id),
                    ),
                }
            })
            .map(|(idx, _)| idx);

        if let Some(idx) = best_foe_idx {
            let fstr = foes[idx].3;
            rem_hp[idx] -= legatum_core::combat::damage(atk_str, fstr, 100);
            out.push(Order::MoveUnit {
                unit: u.id,
                to: foes[idx].1,
            });
            continue;
        }

        // Wounded non-garrison unit steps back to safety rather than dying in place.
        let retreat_hp = if mode == ContinuationMode::DefensiveHold {
            50
        } else {
            35
        };
        if u.hp < retreat_hp && foes.iter().any(|f| f.1.distance(u.pos) <= 1) {
            let safety = |h: Hex| foes.iter().map(|f| f.1.distance(h)).min().unwrap_or(99);
            let cur_s = safety(u.pos);
            if let Some(ret) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    arena_land_passable(state, me, *n)
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && !is_enemy_city_tile(*n)
                        && safety(*n) > cur_s
                })
                .max_by_key(|n| (safety(*n), std::cmp::Reverse(*n)))
            {
                claimed.push(ret);
                out.push(Order::MoveUnit {
                    unit: u.id,
                    to: ret,
                });
                continue;
            }
        }

        if mode == ContinuationMode::DefensiveHold {
            out.push(Order::SkipUnit { unit: u.id });
            continue;
        }

        // Advance 1 step toward objective (assaultable enemy city, or nearest exposed foe).
        // Do not march melee units blindly into bombardment range of an undamaged, uncrackable
        // walled fortress with no ranged/siege support.
        let goal = enemy_city
            .filter(|_| city_assaultable)
            .map(|(p, _, _, _, _)| p)
            .or_else(|| {
                foes.iter()
                    .filter(|&&(_, p, _, _, _, _, _)| !is_enemy_city_tile(p))
                    .min_by_key(|&&(id, p, _, _, is_siege, _, _)| {
                        (p.distance(u.pos), !is_siege, id)
                    })
                    .map(|&(_, p, _, _, _, _, _)| p)
            });
        if let Some(goal) = goal
            && u.hp >= 45
            && u.pos.distance(goal) > 1
        {
            let cur_d = u.pos.distance(goal);
            if let Some(step) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|n| {
                    arena_land_passable(state, me, *n)
                        && !occupied.contains(n)
                        && !claimed.contains(n)
                        && !is_enemy_city_tile(*n)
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
}

impl PreservationWeights {
    fn from_decisions(d: &crate::DecisionParams) -> Self {
        Self {
            own_loss_pct: i64::from(d.unit_preservation.max(100)),
            veteran_value_pct: i64::from(d.veteran_value_percent.max(0)),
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
    profile: TacticsProfile,
    peace_teams: &BTreeSet<legatum_core::TeamId>,
) -> i64 {
    let counted = |id| !profile.roster_only || theater.units.contains(&id);
    let mut total = 0i64;
    let early_turns = i64::from(
        profile.horizon + 1
            - decided_turn
                .unwrap_or(profile.horizon + 1)
                .min(profile.horizon + 1),
    );

    let mut d_own_cities = 0i32;
    let mut d_own_pop = 0i32;
    let mut d_enemy_cities = 0i32;
    let mut d_capitals_pts = 0i32;
    let mut d_own_army = 0i32;
    let mut d_enemy_army = 0i32;

    // 1. City ownership changes (captures and losses).
    // In deep mode, only award positional siege-ring / advance bonuses on Attack when the target
    // city is actually vulnerable or taking damage (never reward parking melee units next to an
    // undamaged walled fortress that took zero damage across the rollout). Keep jtd == 0 identical.
    let mut attack_siege_live = !profile.deep;
    let my_faction = start.player(me).faction;
    for c in start.cities.values() {
        let was_mine = c.owner == me;
        if profile.deep && !was_mine && peace_teams.contains(&start.player(c.owner).team) {
            continue;
        }
        let now_city = end.cities.get(&c.id);
        let now_owner = now_city.map(|e| e.owner);
        // Freed for a friend, it goes back to them: as good as taken.
        let returned = !was_mine
            && c.occupied_from
                .is_some_and(|p| Some(p) == now_owner && !start.at_war(me, p));
        let now_mine = now_owner == Some(me) || returned;
        let is_target = Some(c.id) == theater.city;
        let mongol_unwalled = my_faction == legatum_core::Faction::Mongols
            && !legatum_core::data::has_building(&c.buildings, legatum_core::BuildingKind::Walls);
        if !was_mine && now_mine {
            if is_target {
                attack_siege_live = true;
            }
            let base = if is_target { 600 } else { 520 } + 80 * i64::from(c.population);
            total += base + early_turns * 60;
            d_own_cities += 1;
            d_own_pop += c.population;
            d_enemy_cities -= 1;
            if c.original_capital {
                d_capitals_pts += 250;
            }
        } else if !was_mine && now_owner.is_none() && my_faction == legatum_core::Faction::Celts {
            if is_target {
                attack_siege_live = true;
            }
            // Celts sack non-capitals on capture; reward the city kill.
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
            // In deep mode, measure net wall HP removed (`c.walls_hp() - e.walls_hp()`) because
            // `battle::destroy_walls` resets `walls_damage` to 0 on breach; using `walls_damage`
            // delta would invert sign when pre-damaged walls breach. Keep `jtd == 0` bit-identical.
            let walls_delta = if profile.deep {
                now_city.map_or(0, |e| i64::from(c.walls_hp() - e.walls_hp()))
            } else {
                now_city.map_or(0, |e| i64::from(e.walls_damage - c.walls_damage))
            };
            let walls_breached =
                profile.deep && c.wall_tier() > 0 && now_city.is_some_and(|e| e.wall_tier() == 0);
            match theater.kind {
                TheaterKind::Attack => {
                    if profile.deep {
                        // Value sustained walls/HP progress at 1.5 pts/HP + 80-pt walls-breach
                        // milestone + adjacent siege-ring control, capped strictly below the
                        // city's capture milestone score so capturing always outscores leaving a
                        // walled city uncaptured (even with `vf` off or high-HP walls).
                        let siege_live = walls_breached
                            || walls_delta >= 25
                            || hp_delta >= 20
                            || c.hp < data::CITY_HP
                            || c.walls_hp() == 0
                            || c.walls_damage > 0;
                        attack_siege_live = siege_live;
                        let capture_base =
                            if my_faction == legatum_core::Faction::Celts && !c.original_capital {
                                520 + 70 * i64::from(c.population)
                            } else {
                                600 + 80 * i64::from(c.population)
                            };
                        let siege_ring = if siege_live {
                            end.units
                                .values()
                                .filter(|u| {
                                    u.owner == me
                                        && counted(u.id)
                                        && is_combat_unit(u.kind)
                                        && u.hp >= 40
                                        && u.pos.distance(c.pos) == 1
                                })
                                .count()
                                .min(3) as i64
                        } else {
                            0
                        };
                        let progress = hp_delta * 3 / 2
                            + walls_delta * 3 / 2
                            + if walls_breached { 80 } else { 0 }
                            + siege_ring * 15;
                        total += progress.min(capture_base - 120);
                    } else {
                        total += hp_delta / 2 + walls_delta;
                    }
                }
                TheaterKind::Defend => {
                    let (hp_mult, min_hp, gar_bonus) = if mongol_unwalled {
                        (3, 25, 120)
                    } else {
                        (2, 40, 40)
                    };
                    total -= hp_delta * hp_mult + walls_delta;
                    if walls_breached {
                        total -= 80;
                    }
                    if end
                        .units
                        .values()
                        .any(|u| u.owner == me && counted(u.id) && u.pos == c.pos && u.hp >= min_hp)
                    {
                        total += gar_bonus;
                    }
                }
                TheaterKind::Field => {}
            }
        }
    }

    // 2. Unit kills & HP deltas (veteran-adjusted Production cost + asymmetric own-loss preservation).
    for u in start
        .units
        .values()
        .filter(|u| is_combat_unit(u.kind))
        .filter(|u| (u.owner == me && counted(u.id)) || start.at_war(me, u.owner))
    {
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
                    if theater.kind == TheaterKind::Attack && attack_siege_live {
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

    // 3. Aircraft losses & interception damage (`jta` only).
    if profile.air && !start.aircraft.is_empty() {
        for sa in &start.aircraft {
            let Some(owner) = start.cities.get(&sa.city).map(|c| c.owner) else {
                continue;
            };
            let a_faction = start.player(owner).faction;
            let stats = data::unit_stats_for(a_faction, sa.kind);
            let a_level = legatum_core::rules::promotion::level_for_rules(
                start.setup.rule_experiments.faction_rules_off,
                a_faction,
                sa.xp,
            );
            let cost = preservation.effective_cost(stats.cost, a_level);
            let end_a = end.aircraft.iter().find(|a| a.id == sa.id);
            if owner == me {
                match end_a {
                    None => total -= (cost + 25) * preservation.own_loss_pct / 100,
                    Some(ea) => {
                        let hp_lost = i64::from((sa.hp - ea.hp).max(0));
                        total -= (cost * hp_lost * 75 / (i64::from(data::UNIT_HP) * 100))
                            * preservation.own_loss_pct
                            / 100;
                    }
                }
            } else {
                match end_a {
                    None => total += cost + 25,
                    Some(ea) => {
                        let hp_lost = i64::from((sa.hp - ea.hp).max(0));
                        total += cost * hp_lost * 75 / (i64::from(data::UNIT_HP) * 100);
                    }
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

/// Fast deterministic air-strike / fighter-guard policy directly on `&GameState` (zero
/// `PlayerView` allocation) for `jta` opponent modeling and Turn 2..H continuations.
///
/// - Fighters hold on guard whenever a hostile bomber is in range of an own city/unit in the arena.
/// - Bombers never waste strikes on an empty 0-HP city; they focus `target_city` while `hp > 0`
///   (or garrisoned) when `!focus_threats`, otherwise strike highest-threat / killable units.
fn fast_air_orders_state(
    state: &GameState,
    owner: PlayerId,
    target_city: Option<CityId>,
    focus_threats: bool,
) -> Vec<Order> {
    if state.aircraft.is_empty() {
        return Vec::new();
    }
    let my_planes: Vec<&Aircraft> = state
        .aircraft
        .iter()
        .filter(|a| state.cities.get(&a.city).is_some_and(|c| c.owner == owner))
        .collect();
    if my_planes.is_empty() {
        return Vec::new();
    }

    // Check if hostile bombers can strike our arena cities/units (if so, our fighters guard).
    let enemy_bomber_threat = state.aircraft.iter().any(|a| {
        data::is_bomber(a.kind)
            && state.cities.get(&a.city).is_some_and(|base| {
                state.at_war(owner, base.owner) && {
                    let r = data::unit_stats(a.kind).range;
                    data::has_unlimited_air_range(a.kind)
                        || state.cities.values().any(|c| {
                            c.owner == owner
                                && state.map.contains(c.pos)
                                && base.pos.distance(c.pos) <= r
                        })
                        || state.units.values().any(|u| {
                            u.owner == owner
                                && is_combat_unit(u.kind)
                                && base.pos.distance(u.pos) <= r
                        })
                }
            })
    });

    // Enemy guarding fighters & AirDefence cities (avoid feeding non-stealth bombers blindly).
    let enemy_fighters: Vec<(Hex, i32, bool)> = state
        .aircraft
        .iter()
        .filter(|a| data::is_fighter(a.kind))
        .filter_map(|a| {
            let base = state.cities.get(&a.city)?;
            state.at_war(owner, base.owner).then_some((
                base.pos,
                data::fighter_guard_radius(a.kind),
                a.kind == UnitKind::StealthFighter,
            ))
        })
        .collect();

    let foes: Vec<(UnitId, Hex, i32, i32)> = state
        .units
        .values()
        .filter(|u| {
            state.at_war(owner, u.owner) && is_combat_unit(u.kind) && state.map.contains(u.pos)
        })
        .map(|u| {
            let f = state.player(u.owner).faction;
            let st = data::unit_stats_for(f, u.kind);
            let prio = st.strength.max(st.ranged) * 3
                + if st.ranged > 0 { 40 } else { 0 }
                + if data::has_siege(u.kind, u.siege) {
                    60
                } else {
                    0
                }
                + (100 - u.hp);
            (u.id, u.pos, u.hp, prio)
        })
        .collect();

    let enemy_city = target_city
        .and_then(|cid| state.cities.get(&cid))
        .filter(|c| state.at_war(owner, c.owner) && state.map.contains(c.pos))
        .map(|c| {
            let guarded = state
                .units
                .values()
                .any(|u| u.pos == c.pos && state.at_war(owner, u.owner) && is_combat_unit(u.kind));
            (c.pos, c.hp, guarded)
        });

    let mut out = Vec::new();
    for a in my_planes {
        if data::is_fighter(a.kind) && a.hp <= crate::air::REST_BELOW_HP {
            out.push(Order::AirHeal { plane: a.id });
            continue;
        }
        if a.hp < 35 {
            continue;
        }
        let Some(base) = state.cities.get(&a.city) else {
            continue;
        };
        if data::is_fighter(a.kind) && enemy_bomber_threat {
            continue;
        }
        let range = data::unit_stats(a.kind).range;
        let unlimited = data::has_unlimited_air_range(a.kind);
        let in_range = |h: Hex| {
            let d = base.pos.distance(h);
            d >= 1 && (unlimited || d <= range)
        };
        let intercepted = |h: Hex| {
            let stealth = a.kind == UnitKind::StealthBomber;
            let ad = !stealth
                && state.cities.values().any(|c| {
                    c.pos == h
                        && state.at_war(owner, c.owner)
                        && data::has_building(&c.buildings, legatum_core::BuildingKind::AirDefence)
                });
            let fg = enemy_fighters
                .iter()
                .any(|&(fpos, rad, is_sf)| (!stealth || is_sf) && fpos.distance(h) <= rad);
            ad || fg
        };

        // Focus target city when `!focus_threats`, city has HP > 0 (or live garrison), and safe.
        if !focus_threats
            && let Some((cpos, chp, guarded)) = enemy_city
            && (chp > 0 || guarded)
            && in_range(cpos)
            && (!intercepted(cpos) || a.hp >= 75)
        {
            out.push(Order::AirStrike {
                plane: a.id,
                target: cpos,
            });
            continue;
        }

        // Otherwise strike best live enemy unit in range (preferring unintercepted targets).
        if let Some(&(_, pos, _, _)) = foes
            .iter()
            .filter(|&&(_, pos, _, _)| in_range(pos))
            .max_by_key(|&&(id, pos, hp, prio)| {
                (!intercepted(pos), hp <= 45, prio, std::cmp::Reverse(id))
            })
            && (!intercepted(pos) || a.hp >= 75)
        {
            out.push(Order::AirStrike {
                plane: a.id,
                target: pos,
            });
            continue;
        }

        // Last resort: strike target city if hp > 0 or guarded.
        if let Some((cpos, chp, guarded)) = enemy_city
            && (chp > 0 || guarded)
            && in_range(cpos)
            && (!intercepted(cpos) || a.hp >= 75)
        {
            out.push(Order::AirStrike {
                plane: a.id,
                target: cpos,
            });
        }
    }
    out
}

/// Turn 2..H continuation mode for a `jtd >= 3` (`profile.v2`) foe mode index.
fn v2_foe_cont_mode(theater_kind: TheaterKind, foe_mode: u8) -> ContinuationMode {
    match foe_mode {
        2 => ContinuationMode::AntiSiege,
        3 if theater_kind == TheaterKind::Defend => ContinuationMode::CityRush,
        3 => ContinuationMode::DefensiveHold,
        _ => ContinuationMode::Standard,
    }
}

/// Precomputed Turn-1 opponent responses (simultaneous-turn: independent of our Turn-1 orders).
struct PrecomputedFoes {
    hard: BTreeMap<PlayerId, Vec<Order>>,
    sortie: BTreeMap<PlayerId, Vec<Order>>,
    counter_focus: BTreeMap<PlayerId, Vec<Order>>,
    siege_rush: BTreeMap<PlayerId, Vec<Order>>,
}

impl PrecomputedFoes {
    fn orders_for(&self, foe_mode: u8) -> &BTreeMap<PlayerId, Vec<Order>> {
        match foe_mode {
            1 => &self.sortie,
            2 => &self.counter_focus,
            3 => &self.siege_rush,
            _ => &self.hard,
        }
    }
}

/// Deduplicate `jtd >= 3` foe modes that share both identical Turn-1 foe orders and identical
/// Turn 2..H continuation policies so no single opponent response is double-counted in `mean` or
/// `regressing <= 1` during Stage 1/2/3.
fn distinct_v2_foe_modes(foes: &PrecomputedFoes, theater_kind: TheaterKind) -> Vec<u8> {
    let mut active = Vec::with_capacity(4);
    for mode in 0..4u8 {
        let ord = foes.orders_for(mode);
        let cont = v2_foe_cont_mode(theater_kind, mode);
        let dup = active.iter().any(|&prev| {
            foes.orders_for(prev) == ord && v2_foe_cont_mode(theater_kind, prev) == cont
        });
        if !dup {
            active.push(mode);
        }
    }
    active
}

fn precompute_foes(
    arena: &GameState,
    public: &legatum_core::PublicView,
    me: PlayerId,
    theater: &Theater,
    seed: u64,
    profile: TacticsProfile,
) -> PrecomputedFoes {
    let mut hard = BTreeMap::new();
    let mut sortie = BTreeMap::new();
    let mut counter_focus = BTreeMap::new();
    let mut siege_rush = BTreeMap::new();
    let foe_target = match theater.kind {
        TheaterKind::Defend => theater.city,
        _ => None,
    };
    let v2_mode3 = v2_foe_cont_mode(theater.kind, 3);
    for p in arena.players.iter().filter(|p| p.alive && p.id != me) {
        let view = legatum_core::tactical_view(arena, p.id, public);
        let b = ScriptedBrain::with_difficulty(
            p.faction,
            Rng::derive(seed, &[JOINT_STREAM, 1, p.id.0 as u64]).next_u64(),
            p.id,
            AiDifficulty::Hard,
        );
        let mut hard_orders = b.tactical_orders(&view, foe_target);
        let mut sortie_orders = if profile.v2 {
            fast_tactical_orders_state_v2(arena, p.id, foe_target, ContinuationMode::Standard)
        } else {
            fast_tactical_orders_state(arena, p.id, foe_target)
        };
        if profile.air && !arena.aircraft.is_empty() {
            let foe_air_std = fast_air_orders_state(arena, p.id, foe_target, false);
            hard_orders.extend(foe_air_std.iter().cloned());
            sortie_orders.extend(foe_air_std);
        }
        hard.insert(p.id, hard_orders);
        sortie.insert(p.id, sortie_orders);
        if profile.deep {
            let mut cf = fast_tactical_orders_state_deep(arena, p.id, foe_target, true);
            if profile.air && !arena.aircraft.is_empty() {
                cf.extend(fast_air_orders_state(arena, p.id, foe_target, true));
            }
            counter_focus.insert(p.id, cf);
        }
        if profile.v2 {
            let mut sr = fast_tactical_orders_state_v2(arena, p.id, foe_target, v2_mode3);
            if profile.air && !arena.aircraft.is_empty() {
                sr.extend(fast_air_orders_state(
                    arena,
                    p.id,
                    foe_target,
                    theater.kind != TheaterKind::Defend,
                ));
            }
            siege_rush.insert(p.id, sr);
        }
    }
    PrecomputedFoes {
        hard,
        sortie,
        counter_focus,
        siege_rush,
    }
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
        mission_edition: _,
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
        world_age,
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
    dst.world_age = *world_age;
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
            ruins_explored,
            settlers_trained,
            military_purchases,
            science_history,
            power_history,
            decadence_percent,
            provinces,
            missions,
            great_work_completed,
            great_work_holder,
            faction_goal_done,
            hall_city,
            diwan_city,
            colonia_city,
            tomb_work,
            tomb_turns,
            tomb_city,
            free_techs_pending,
            free_techs_from,
            free_techs_captured,
            free_techs_pool,
            veterans_retired,
            supply,
            industry_supply,
            cities_bought,
            campaigns: _,
            wild_called_turn,
            mission_cities,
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
        dp.provinces.clone_from(provinces);
        dp.great_work_completed = *great_work_completed;
        dp.great_work_holder = *great_work_holder;
        dp.faction_goal_done = *faction_goal_done;
        dp.hall_city = *hall_city;
        dp.diwan_city = *diwan_city;
        dp.colonia_city = *colonia_city;
        dp.tomb_work = *tomb_work;
        dp.tomb_turns = *tomb_turns;
        dp.tomb_city = *tomb_city;
        dp.free_techs_pending = *free_techs_pending;
        dp.free_techs_from = *free_techs_from;
        dp.free_techs_captured = *free_techs_captured;
        dp.free_techs_pool = free_techs_pool.clone();
        dp.veterans_retired = *veterans_retired;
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
        if !dp.science_history.is_empty() || !science_history.is_empty() {
            dp.science_history.clone_from(science_history);
        }
        if !dp.power_history.is_empty() || !power_history.is_empty() {
            dp.power_history.clone_from(power_history);
        }
        dp.missions.clone_from(missions);
        if dp.mission_cities != *mission_cities {
            dp.mission_cities.clone_from(mission_cities);
        }
        if !dp.supply.is_empty() || !supply.is_empty() {
            dp.supply.clone_from(supply);
        }
        if !dp.industry_supply.is_empty() || !industry_supply.is_empty() {
            dp.industry_supply.clone_from(industry_supply);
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
    /// Distinct foe mode indices evaluated for `profile.v2` (deduplicated subset of `0..4`).
    active_modes: Vec<u8>,
    value_ctx: Option<&'a super::value_fn::PositionFeatures>,
    preservation: PreservationWeights,
    profile: TacticsProfile,
    peace_teams: &'a BTreeSet<legatum_core::TeamId>,
    /// Concrete arena `Order::AirStrike` lists indexed by `decode_air_policy_slot` (`jta` only).
    air_policies: &'a [Vec<Order>],
    /// Per candidate (`unit_orders`), its scores so far.
    known: Vec<(Vec<Order>, Vec<KnownScore>)>,
    /// Continuation transposition table keyed by exact post-turn arena state, turn index, and
    /// continuation policy (`foe_cont`). Skips redundant `t+1..=horizon` suffixes when distinct
    /// Turn-1 candidates or foe modes converge to the same post-turn arena state.
    cont_tt: ContTable,
}

const CONT_TT_BUCKETS: usize = 64;
const CONT_TT_WAYS: usize = 4;

struct ContEntry {
    fp: u64,
    after_turn: u32,
    cont_policy: u8,
    /// `None` if the suffix drew no dice (valid for all seeds); `Some(seed)` otherwise.
    seed: Option<u64>,
    score: i64,
    /// Exact post-turn `GameState` with `dice_seed` cleared to `None`.
    state: GameState,
}

struct ContTable {
    buckets: Vec<Vec<ContEntry>>,
    next_way: Vec<u8>,
}

impl ContTable {
    fn new(enabled: bool) -> Self {
        if enabled {
            Self {
                buckets: (0..CONT_TT_BUCKETS).map(|_| Vec::new()).collect(),
                next_way: vec![0; CONT_TT_BUCKETS],
            }
        } else {
            Self {
                buckets: Vec::new(),
                next_way: Vec::new(),
            }
        }
    }

    #[inline]
    fn enabled(&self) -> bool {
        !self.buckets.is_empty()
    }

    #[inline]
    fn bucket(fp: u64) -> usize {
        let mut z = fp.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) as usize) & (CONT_TT_BUCKETS - 1)
    }

    fn lookup(
        &self,
        fp: u64,
        after_turn: u32,
        cont_policy: u8,
        dice_seed: u64,
        state: &mut GameState,
    ) -> Option<(i64, bool)> {
        let b = Self::bucket(fp);
        let bucket = &self.buckets[b];
        if bucket.is_empty() {
            return None;
        }
        let saved_seed = state.dice_seed.take();
        let found = bucket.iter().find_map(|e| {
            if e.fp == fp
                && e.after_turn == after_turn
                && e.cont_policy == cont_policy
                && e.seed.is_none_or(|sd| sd == dice_seed)
                && e.state == *state
            {
                Some((e.score, e.seed.is_some()))
            } else {
                None
            }
        });
        state.dice_seed = saved_seed;
        found
    }

    fn insert(&mut self, entry: ContEntry) {
        let b = Self::bucket(entry.fp);
        let bucket = &mut self.buckets[b];
        if bucket.len() < CONT_TT_WAYS {
            bucket.push(entry);
        } else {
            let way = self.next_way[b] as usize;
            self.next_way[b] = ((way + 1) % CONT_TT_WAYS) as u8;
            bucket[way] = entry;
        }
    }
}

fn cont_fingerprint(state: &GameState, after_turn: u32, cont_policy: u8) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, v: u64| {
        *h = (*h ^ v).wrapping_mul(0x0100_0000_01b3);
    };
    mix(&mut h, u64::from(after_turn));
    mix(&mut h, u64::from(cont_policy));
    mix(&mut h, u64::from(state.turn));
    mix(&mut h, state.units.len() as u64);
    for u in state.units.values() {
        mix(&mut h, u64::from(u.id.0));
        mix(
            &mut h,
            ((u.pos.q as u32 as u64) << 32) | (u.pos.r as u32 as u64),
        );
        mix(
            &mut h,
            ((u.hp as u32 as u64) << 32) | (u.moves_left as u32 as u64),
        );
        mix(&mut h, u64::from(u.owner.0) | ((u.kind as u64) << 16));
    }
    mix(&mut h, state.cities.len() as u64);
    for c in state.cities.values() {
        mix(&mut h, u64::from(c.id.0));
        mix(&mut h, u64::from(c.owner.0) | ((c.hp as u32 as u64) << 16));
        mix(&mut h, c.walls_hp() as u64);
    }
    mix(&mut h, state.aircraft.len() as u64);
    h
}

struct KnownScore {
    /// Which Turn-1 foe response it met (0 = Hard, 1 = Sortie, 2 = Counter-Focus,
    /// 3 = CityRush on Defend / DefensiveHold on Attack & Field).
    foe_mode: u8,
    /// The dice seed it holds for; `None` when the rollout drew no lots, so it holds for all.
    seed: Option<u64>,
    score: i64,
}

impl Rollouts<'_> {
    /// Play `unit_orders` (combined with `base_other`) out against one foe response and score.
    /// Returns `(score, suffix_used_dice)` where `suffix_used_dice` propagates whether a cached
    /// continuation suffix drew dice so `score()` never misclassifies seed-dependent results.
    fn play(&mut self, unit_orders: &[Order], foe_mode: u8, dice_seed: u64) -> (i64, bool) {
        self.play_inner(unit_orders, foe_mode, dice_seed, None)
    }

    fn play_inner(
        &mut self,
        unit_orders: &[Order],
        foe_mode: u8,
        dice_seed: u64,
        mut objective: Option<&mut Option<u32>>,
    ) -> (i64, bool) {
        let (me, theater) = (self.me, self.theater);
        let foe_t1 = match foe_mode {
            1 => &self.foes.sortie,
            2 if self.profile.deep => &self.foes.counter_focus,
            3 if self.profile.v2 => &self.foes.siege_rush,
            _ => &self.foes.hard,
        };
        let cont_policy: u8 = if self.profile.v2 {
            v2_foe_cont_mode(theater.kind, foe_mode) as u8
        } else if self.profile.deep {
            u8::from(foe_mode == 2)
        } else {
            0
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
        for o in unit_orders {
            if let Some(p_idx) = decode_air_policy_slot(o) {
                if let Some(air_os) = self.air_policies.get(p_idx) {
                    self.my_orders.extend_from_slice(air_os);
                }
            } else {
                self.my_orders.push(o.clone());
            }
        }
        let my_target = match theater.kind {
            TheaterKind::Attack => theater.city,
            _ => None,
        };
        let foe_target = match theater.kind {
            TheaterKind::Defend => theater.city,
            _ => None,
        };
        let mut decided = None;
        let mut pending: Vec<(u64, u32, GameState, u64)> = Vec::new();
        let mut debug_hit: Option<(i64, bool)> = None;
        for t in 1..=self.profile.horizon {
            let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
            if t == 1 {
                orders.insert(me, self.my_orders.clone());
                for (pid, fo) in foe_t1 {
                    orders.insert(*pid, fo.clone());
                }
            } else if self.profile.v2 {
                let mut my_cont =
                    fast_tactical_orders_state_v2(s, me, my_target, ContinuationMode::Standard);
                if self.profile.air && !s.aircraft.is_empty() {
                    my_cont.extend(fast_air_orders_state(s, me, my_target, false));
                }
                orders.insert(me, my_cont);
                let foe_cont = v2_foe_cont_mode(theater.kind, foe_mode);
                for p in s.players.iter().filter(|p| p.alive && p.id != me) {
                    let mut fc = fast_tactical_orders_state_v2(s, p.id, foe_target, foe_cont);
                    if self.profile.air && !s.aircraft.is_empty() {
                        fc.extend(fast_air_orders_state(
                            s,
                            p.id,
                            foe_target,
                            foe_cont == ContinuationMode::AntiSiege,
                        ));
                    }
                    orders.insert(p.id, fc);
                }
            } else if self.profile.deep {
                let mut my_cont = tactical_orders_for_roster(
                    s,
                    me,
                    my_target,
                    true,
                    false,
                    self.profile.roster_only.then_some(theater.units.as_slice()),
                );
                if self.profile.air && !s.aircraft.is_empty() {
                    my_cont.extend(fast_air_orders_state(s, me, my_target, false));
                }
                orders.insert(me, my_cont);
                let foe_focus = foe_mode == 2;
                for p in s.players.iter().filter(|p| p.alive && p.id != me) {
                    let mut fc = fast_tactical_orders_state_deep(s, p.id, foe_target, foe_focus);
                    if self.profile.air && !s.aircraft.is_empty() {
                        fc.extend(fast_air_orders_state(s, p.id, foe_target, foe_focus));
                    }
                    orders.insert(p.id, fc);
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
                let liberated = (self.arena.cities.get(&cid))
                    .and_then(|c| c.occupied_from)
                    .is_some_and(|p| {
                        (owner == Some(p) || owner == Some(me)) && !self.arena.at_war(me, p)
                    });
                let done = match theater.kind {
                    TheaterKind::Attack => owner == Some(me) || owner.is_none() || liberated,
                    TheaterKind::Defend => owner != Some(me),
                    TheaterKind::Field => false,
                };
                if done {
                    decided = Some(t);
                    // A capture that immediately loses the occupier is not secure.
                    if self.profile.roster_only
                        && theater.kind == TheaterKind::Attack
                        && !liberated
                        && owner == Some(me)
                    {
                        let mut reply: BTreeMap<_, _> = s
                            .players
                            .iter()
                            .filter(|p| p.alive && p.id != me && s.at_war(me, p.id))
                            .map(|p| {
                                (
                                    p.id,
                                    fast_tactical_orders_state_deep(s, p.id, Some(cid), false),
                                )
                            })
                            .collect();
                        let support = tactical_orders_for_roster(
                            s,
                            me,
                            None,
                            true,
                            false,
                            Some(&theater.units),
                        );
                        reply.insert(me, support);
                        play_tactical_turn(s, &reply);
                    }
                    break;
                }
            }
            if self.cont_tt.enabled() && t < self.profile.horizon && t <= 2 && debug_hit.is_none() {
                let fp = cont_fingerprint(s, t, cont_policy);
                if let Some((cached_score, cached_used_dice)) =
                    self.cont_tt.lookup(fp, t, cont_policy, dice_seed, s)
                {
                    if cfg!(debug_assertions) {
                        debug_hit = Some((cached_score, cached_used_dice));
                    } else {
                        let end_reads = legatum_core::dice_reads();
                        for (pfp, pt, pstate, preads) in pending {
                            let used = (end_reads != preads) || cached_used_dice;
                            self.cont_tt.insert(ContEntry {
                                fp: pfp,
                                after_turn: pt,
                                cont_policy,
                                seed: used.then_some(dice_seed),
                                score: cached_score,
                                state: pstate,
                            });
                        }
                        return (cached_score, cached_used_dice);
                    }
                } else {
                    let mut snap = s.clone();
                    snap.dice_seed = None;
                    pending.push((fp, t, snap, legatum_core::dice_reads()));
                }
            }
        }
        if let Some(turn) = objective.as_mut() {
            **turn = decided;
        }
        let score = score_arena(
            self.arena,
            s,
            me,
            theater,
            self.center_arena,
            decided,
            self.value_ctx,
            self.preservation,
            self.profile,
            self.peace_teams,
        );
        if let Some((cached_score, _)) = debug_hit {
            debug_assert_eq!(cached_score, score, "reused continuation suffix score");
        }
        let end_reads = legatum_core::dice_reads();
        for (pfp, pt, pstate, preads) in pending {
            let used = end_reads != preads;
            self.cont_tt.insert(ContEntry {
                fp: pfp,
                after_turn: pt,
                cont_policy,
                seed: used.then_some(dice_seed),
                score,
                state: pstate,
            });
        }
        (score, debug_hit.is_some_and(|(_, used)| used))
    }

    /// The score of one candidate on sample `i` (cycles over configured foe modes). Combat has
    /// no dice, so most rollouts never read the seed and one answers for every seed; the search
    /// also asks for the same candidate again and again.
    fn score(&mut self, unit_orders: &[Order], i: usize, dice_seed: u64) -> i64 {
        let foe_mode = if self.profile.v2 {
            self.active_modes[i % self.active_modes.len()]
        } else {
            (i % self.profile.foe_modes) as u8
        };
        let at = self
            .known
            .iter()
            .position(|(orders, _)| orders == unit_orders);
        let found = at.and_then(|at| {
            self.known[at]
                .1
                .iter()
                .find(|k| k.foe_mode == foe_mode && k.seed.is_none_or(|s| s == dice_seed))
                .map(|k| k.score)
        });
        if let Some(score) = found
            && !cfg!(debug_assertions)
        {
            return score;
        }
        let reads = legatum_core::dice_reads();
        let (score, suffix_used_dice) = self.play(unit_orders, foe_mode, dice_seed);
        let seed = (legatum_core::dice_reads() != reads || suffix_used_dice).then_some(dice_seed);
        if let Some(found) = found {
            debug_assert_eq!(found, score, "reused rollout score");
            return found;
        }
        let entry = KnownScore {
            foe_mode,
            seed,
            score,
        };
        match at {
            Some(at) => self.known[at].1.push(entry),
            None => self.known.push((unit_orders.to_vec(), vec![entry])),
        }
        score
    }

    /// Evaluate `unit_orders` on the first `n_samples` CRN seeds, returning `(agg_score, count)`
    /// and writing each mode's score into `modes_out[..count]` (for `n_samples <= 4`). A known
    /// score still spends budget, so the budget counts samples, not playouts.
    /// For `jtd=0|1|2`, returns the exact mean; for `jtd >= 3` (`profile.v2`), returns the
    /// risk-aware minimax score `(3 * mean + worst) / 4` so search steers away from lines that
    /// collapse against any adversarial opponent mode (such as `CityRush`).
    fn eval_modes(
        &mut self,
        unit_orders: &[Order],
        seeds: &[u64],
        n_samples: usize,
        budget_left: &mut usize,
        modes_out: &mut [i64; 4],
    ) -> (i64, usize) {
        let count = n_samples.min(seeds.len()).min(*budget_left);
        if count == 0 {
            return (i64::MIN, 0);
        }
        *budget_left -= count;
        let mut sum = 0i64;
        let mut worst = i64::MAX;
        for (i, &seed) in seeds.iter().take(count).enumerate() {
            let sc = self.score(unit_orders, i, seed);
            if i < 4 {
                modes_out[i] = sc;
            }
            sum += sc;
            worst = worst.min(sc);
        }
        let mean = sum / count as i64;
        let agg = if self.profile.v2 {
            (mean * 3 + worst) / 4
        } else {
            mean
        };
        (agg, count)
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

/// Reachable empty passable tiles within 1 turn's moves (respecting unit step costs & neutral cities).
fn reachable_empty_hexes(
    arena: &Arena,
    arena_view: &PlayerView,
    real_view: &PlayerView,
    u: &UnitView,
    moves: i32,
) -> BTreeMap<Hex, i32> {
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
            if !arena_land_passable(&arena.state, u.owner, n)
                || occupied.contains(&n)
                || enemy_cities.contains(&n)
                || real_view.cities.iter().any(|c| {
                    c.pos == arena.to_real(n)
                        && c.owner != u.owner
                        && !real_view.at_war(u.owner, c.owner)
                })
            {
                continue;
            }
            let Some(step) = arena
                .state
                .unit_step_cost_from(&arena.state.units[&u.id], at, n)
                .filter(|&s| legatum_core::rules::movement::can_step(moves - spent, moves, s))
            else {
                continue;
            };
            let next = (spent + step).min(moves);
            if dist_cost.get(&n).is_none_or(|c| next < *c) {
                dist_cost.insert(n, next);
                frontier.push(n);
            }
        }
    }
    dist_cost
}

/// Best reachable non-Coast hex with clear LOS to fire at `target` (deep mode helper).
#[allow(clippy::too_many_arguments)]
fn best_ranged_fire_hex(
    arena: &Arena,
    u: &UnitView,
    dist_cost: &BTreeMap<Hex, i32>,
    target: Hex,
    knows_steel: bool,
    claimed: Option<&BTreeSet<Hex>>,
    safety: Option<&dyn Fn(Hex) -> i32>,
    terrain_def: &dyn Fn(Hex) -> i32,
) -> Option<Hex> {
    dist_cost
        .keys()
        .copied()
        .filter(|h| {
            *h != u.pos
                && claimed.is_none_or(|c| !c.contains(h))
                && h.distance(target) <= u.range
                && arena.state.map.get(*h).is_some_and(|t| t.terrain.is_land())
                && legatum_core::los::ranged_clear_with_tech(
                    u.kind,
                    knows_steel,
                    false,
                    *h,
                    target,
                    |x| arena.state.map.get(x).map(|t| t.terrain),
                )
        })
        .max_by_key(|&h| {
            (
                safety.map_or(0, |s| s(h)),
                terrain_def(h),
                std::cmp::Reverse(h),
            )
        })
}

fn order_targets_hex(o: &Order, hexes: &BTreeSet<Hex>) -> bool {
    if hexes.is_empty() {
        return false;
    }
    match o {
        Order::MoveUnit { to, .. }
        | Order::MoveUnitPath { to, .. }
        | Order::RangedAttack { target: to, .. } => hexes.contains(to),
        _ => false,
    }
}

/// Focused legal tactical portfolio for one theater unit (in arena coordinates).
#[allow(clippy::too_many_arguments)]
fn unit_portfolio(
    arena: &Arena,
    arena_view: &PlayerView,
    real_view: &PlayerView,
    unit: UnitId,
    theater: &Theater,
    hard_order: &Order,
    pinned: bool,
    preservation: PreservationWeights,
    profile: TacticsProfile,
    peace_city_hexes: &BTreeSet<Hex>,
) -> Vec<Order> {
    let Some(u) = arena_view.units.iter().find(|u| u.id == unit) else {
        return vec![hard_order.clone()];
    };
    let mut out: Vec<Order> = Vec::with_capacity(8);
    fn push_unique(out: &mut Vec<Order>, o: Order) {
        if !out.contains(&o) {
            out.push(o);
        }
    }

    push_unique(&mut out, hard_order.clone());

    let foes: Vec<&UnitView> = arena_view
        .units
        .iter()
        .filter(|e| {
            e.owner != u.owner
                && arena_view.at_war(u.owner, e.owner)
                && !peace_city_hexes.contains(&e.pos)
        })
        .collect();
    let enemy_city = theater
        .city
        .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
        .filter(|c| arena_view.at_war(u.owner, c.owner) && !peace_city_hexes.contains(&c.pos));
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
            push_unique(
                &mut out,
                Order::RangedAttack {
                    unit,
                    target: c.pos,
                },
            );
        }
        if let Some(low) = foes
            .iter()
            .filter(|e| e.pos.distance(u.pos) <= u.range)
            .filter(|e| {
                forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged).is_some()
            })
            .min_by_key(|e| (e.hp, e.id))
        {
            push_unique(
                &mut out,
                Order::RangedAttack {
                    unit,
                    target: low.pos,
                },
            );
        }
        if let Some(hi) = foes
            .iter()
            .filter(|e| e.pos.distance(u.pos) <= u.range)
            .filter(|e| {
                forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged).is_some()
            })
            .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
        {
            push_unique(
                &mut out,
                Order::RangedAttack {
                    unit,
                    target: hi.pos,
                },
            );
        }
        if profile.deep {
            // Second-best ranged target (closest to theater center, not already in portfolio)
            // so coordinate descent can split fire without overkilling a lone weak foe.
            let center_arena = arena.to_arena(theater.center).unwrap_or(u.pos);
            if let Some(alt) = foes
                .iter()
                .filter(|e| e.pos.distance(u.pos) <= u.range)
                .filter(|e| {
                    !out.contains(&Order::RangedAttack {
                        unit,
                        target: e.pos,
                    }) && forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged)
                        .is_some()
                })
                .min_by_key(|e| (e.pos.distance(center_arena), e.hp, e.id))
            {
                push_unique(
                    &mut out,
                    Order::RangedAttack {
                        unit,
                        target: alt.pos,
                    },
                );
            }
        }
        if profile.v2 {
            // Siege-killer ranged option: explicitly include any enemy siege unit in range
            // (built-in Siege like Artillery/Howitzers OR bought Siege via `data::has_siege`).
            if let Some(siege_foe) = foes
                .iter()
                .filter(|e| {
                    data::has_siege(e.kind, e.siege)
                        && e.pos.distance(u.pos) <= u.range
                        && !out.contains(&Order::RangedAttack {
                            unit,
                            target: e.pos,
                        })
                        && forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Ranged)
                            .is_some()
                })
                .min_by_key(|e| (e.hp, e.id))
            {
                push_unique(
                    &mut out,
                    Order::RangedAttack {
                        unit,
                        target: siege_foe.pos,
                    },
                );
            }
        }
    }

    // 2. Melee attacks & movement (only if not occupation-locked or garrison-pinned).
    if !pinned {
        let moves = u.max_moves.max(1);
        let charges = u.ranged == 0 || crate::composition::charges(u.kind);
        if charges {
            if let Some(c) = enemy_city
                && c.pos.distance(u.pos) <= moves
                && forecast_attack_mode_quiet(arena_view, unit, c.pos, AttackMode::Melee).is_some()
            {
                push_unique(&mut out, Order::MoveUnit { unit, to: c.pos });
            }
            if let Some(low) = foes
                .iter()
                .filter(|e| e.pos.distance(u.pos) <= moves)
                .filter(|e| {
                    forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Melee)
                        .is_some_and(|f| {
                            f.win_chance >= 15
                                || f.expected_damage_to_defender >= 25
                                || (e.hp <= 45 && f.win_chance >= 10)
                        })
                })
                .min_by_key(|e| (e.hp, e.id))
            {
                push_unique(&mut out, Order::MoveUnit { unit, to: low.pos });
            }
            if let Some(hi) = foes
                .iter()
                .filter(|e| e.pos.distance(u.pos) <= moves)
                .filter(|e| {
                    forecast_attack_mode_quiet(arena_view, unit, e.pos, AttackMode::Melee)
                        .is_some_and(|f| f.win_chance >= 20 || f.expected_damage_to_defender >= 25)
                })
                .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
            {
                push_unique(&mut out, Order::MoveUnit { unit, to: hi.pos });
            }
            if profile.deep {
                let center_arena = arena.to_arena(theater.center).unwrap_or(u.pos);
                if let Some(alt) = foes
                    .iter()
                    .filter(|e| e.pos.distance(u.pos) <= moves)
                    .filter(|e| {
                        !out.contains(&Order::MoveUnit { unit, to: e.pos })
                            && forecast_attack_mode_quiet(
                                arena_view,
                                unit,
                                e.pos,
                                AttackMode::Melee,
                            )
                            .is_some_and(|f| {
                                f.win_chance >= 15 || f.expected_damage_to_defender >= 25
                            })
                    })
                    .min_by_key(|e| (e.pos.distance(center_arena), e.hp, e.id))
                {
                    push_unique(&mut out, Order::MoveUnit { unit, to: alt.pos });
                }
            }
        }

        // Reachable empty passable tiles within 1 turn's moves.
        let dist_cost = reachable_empty_hexes(arena, arena_view, real_view, u, moves);

        let center_arena = arena.to_arena(theater.center).unwrap_or(u.pos);
        let my_faction = arena.state.players[u.owner.0 as usize].faction;
        let off = arena.state.setup.rule_experiments.faction_rules_off;
        let terrain_def = |h: Hex| -> i32 {
            arena.state.map.get(h).map_or(0, |t| {
                data::terrain_defense_rules(off, my_faction, t.terrain)
            })
        };

        // Garrison swap / city-defense supporter: unwalled Mongol cities need even wounded units (hp >= 25).
        let mongol_open =
            my_faction == legatum_core::Faction::Mongols && own_city.is_some_and(|oc| !oc.walls);
        let garrison_min_hp = if mongol_open { 25 } else { 50 };
        if let Some(oc) = own_city
            && u.pos != oc.pos
            && u.hp >= garrison_min_hp
            && (dist_cost.contains_key(&oc.pos)
                || (profile.v2
                    && can_step_into_city_supporter(arena, u, moves, &dist_cost, oc.pos)))
        {
            push_unique(&mut out, Order::MoveUnit { unit, to: oc.pos });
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
            push_unique(&mut out, Order::MoveUnit { unit, to: adv });
        }

        if profile.deep
            && let Some(c) = enemy_city
        {
            // Flanking/siege-ring tile adjacent to the target city (stops city heal & enables
            // multi-unit Turn 2 storm), preferring high defense terrain not already in portfolio.
            if charges
                && let Some(&ring) = dist_cost
                    .keys()
                    .filter(|h| {
                        **h != u.pos
                            && h.distance(c.pos) == 1
                            && !out.contains(&Order::MoveUnit { unit, to: **h })
                    })
                    .max_by_key(|h| (terrain_def(**h), std::cmp::Reverse(**h)))
            {
                push_unique(&mut out, Order::MoveUnit { unit, to: ring });
            }
            // Ranged reposition into firing range of the target city with clear LOS.
            if u.ranged > 0
                && forecast_attack_mode_quiet(arena_view, unit, c.pos, AttackMode::Ranged).is_none()
            {
                let knows_steel = arena.state.player(u.owner).techs.contains(&TechId::Steel);
                let safety = |h: Hex| foes.iter().map(|e| e.pos.distance(h)).min().unwrap_or(99);
                if let Some(fire_pos) = best_ranged_fire_hex(
                    arena,
                    u,
                    &dist_cost,
                    c.pos,
                    knows_steel,
                    None,
                    Some(&safety),
                    &terrain_def,
                ) {
                    push_unique(&mut out, Order::MoveUnit { unit, to: fire_pos });
                }
            }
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
                push_unique(&mut out, Order::MoveUnit { unit, to: ret });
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
        push_unique(&mut out, Order::SkipUnit { unit });
        if u.hp < heal_hp {
            push_unique(
                &mut out,
                Order::SleepUnit {
                    unit,
                    until_healed: true,
                },
            );
        }
    }

    if !peace_city_hexes.is_empty() {
        let mut first = true;
        out.retain(|o| std::mem::take(&mut first) || !order_targets_hex(o, peace_city_hexes));
    }

    out
}

/// Build squad-level coherent restarts for `theater.units` (in arena coordinates).
/// Index 0 is always `hard_unit_orders`.
#[allow(clippy::too_many_arguments)]
fn squad_restarts(
    arena: &Arena,
    arena_view: &PlayerView,
    real_view: &PlayerView,
    theater: &Theater,
    hard_unit_orders: &[Order],
    pinned_units: &BTreeSet<UnitId>,
    fixed_units: &BTreeSet<UnitId>,
    profile: TacticsProfile,
    peace_city_hexes: &BTreeSet<Hex>,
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
        .filter(|e| {
            e.owner != me && arena_view.at_war(me, e.owner) && !peace_city_hexes.contains(&e.pos)
        })
        .collect();
    let enemy_city = theater
        .city
        .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
        .filter(|c| arena_view.at_war(me, c.owner) && !peace_city_hexes.contains(&c.pos));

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

    let unit_moves = |u: &UnitView| u.max_moves.max(1);
    let can_charge = |u: &UnitView| {
        !pinned_units.contains(&u.id) && (u.ranged == 0 || crate::composition::charges(u.kind))
    };
    let shot = |u: &UnitView, pos: Hex| {
        (u.ranged > 0 && pos.distance(u.pos) <= u.range)
            .then(|| forecast_attack_mode_quiet(arena_view, u.id, pos, AttackMode::Ranged))
            .flatten()
    };
    let melee = |u: &UnitView, pos: Hex| {
        (can_charge(u) && pos.distance(u.pos) <= unit_moves(u))
            .then(|| forecast_attack_mode_quiet(arena_view, u.id, pos, AttackMode::Melee))
            .flatten()
    };
    let mut push_restart = |name, mut cand: Vec<Order>| {
        if !peace_city_hexes.is_empty() {
            for (o, hard_o) in cand.iter_mut().zip(hard_unit_orders) {
                if order_targets_hex(o, peace_city_hexes) {
                    *o = hard_o.clone();
                }
            }
        }
        if !restarts.iter().any(|(_, r)| *r == cand) {
            restarts.push((name, cand));
        }
    };

    // 1. Breach / Storm (Attack only).
    if theater.kind == TheaterKind::Attack
        && let Some(c) = enemy_city
    {
        let expected_dmg: i32 = theater
            .units
            .iter()
            .filter_map(|id| by_id.get(id).copied())
            .filter_map(|u| {
                shot(u, c.pos)
                    .or_else(|| melee(u, c.pos).filter(|f| f.loss_chance == 0))
                    .map(|f| f.expected_damage_to_defender)
            })
            .sum();
        let breachable = expected_dmg >= c.hp;
        push_restart(
            "storm",
            build(&|u, hard_o| {
                if shot(u, c.pos).is_some() {
                    Order::RangedAttack {
                        unit: u.id,
                        target: c.pos,
                    }
                } else if melee(u, c.pos).is_some_and(|f| {
                    breachable
                        || f.win_chance >= 35
                        || (f.loss_chance == 0
                            && f.expected_damage_to_defender >= f.expected_damage_to_attacker)
                }) {
                    Order::MoveUnit {
                        unit: u.id,
                        to: c.pos,
                    }
                } else {
                    hard_o.clone()
                }
            }),
        );

        // 2. Siege: ranged hits city, melee holds/protects unless city is at 0 HP.
        push_restart(
            "siege",
            build(&|u, hard_o| {
                if shot(u, c.pos).is_some() {
                    Order::RangedAttack {
                        unit: u.id,
                        target: c.pos,
                    }
                } else if c.hp == 0 && melee(u, c.pos).is_some() {
                    Order::MoveUnit {
                        unit: u.id,
                        to: c.pos,
                    }
                } else {
                    hard_o.clone()
                }
            }),
        );
    }

    // 3. FocusKill: focus-fire lowest-HP enemy unit in range/reach.
    if !foes.is_empty() {
        push_restart(
            "focus_kill",
            build(&|u, hard_o| {
                if let Some(t) = foes
                    .iter()
                    .filter(|e| shot(u, e.pos).is_some())
                    .min_by_key(|e| (e.hp, e.id))
                {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: t.pos,
                    };
                }
                if let Some(t) = foes
                    .iter()
                    .filter(|e| {
                        melee(u, e.pos).is_some_and(|f| {
                            f.win_chance >= 25
                                || (f.loss_chance == 0 && f.expected_damage_to_defender >= 25)
                        })
                    })
                    .min_by_key(|e| (e.hp, e.id))
                {
                    return Order::MoveUnit {
                        unit: u.id,
                        to: t.pos,
                    };
                }
                hard_o.clone()
            }),
        );

        // 4. FocusThreat: focus-fire highest-threat enemy unit (Siege/ranged/city-attacker).
        push_restart(
            "focus_threat",
            build(&|u, hard_o| {
                if let Some(t) = foes
                    .iter()
                    .filter(|e| shot(u, e.pos).is_some())
                    .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
                {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: t.pos,
                    };
                }
                if let Some(t) = foes
                    .iter()
                    .filter(|e| {
                        melee(u, e.pos).is_some_and(|f| {
                            f.win_chance >= 30
                                || (f.loss_chance == 0
                                    && f.expected_damage_to_defender * 100
                                        >= f.expected_damage_to_attacker * 75)
                        })
                    })
                    .max_by_key(|e| (threat_score(e, theater), std::cmp::Reverse(e.id)))
                {
                    return Order::MoveUnit {
                        unit: u.id,
                        to: t.pos,
                    };
                }
                hard_o.clone()
            }),
        );
    }

    if profile.deep {
        let off = arena.state.setup.rule_experiments.faction_rules_off;
        let terrain_def = |h: Hex| -> i32 {
            arena
                .state
                .map
                .get(h)
                .map_or(0, |t| data::terrain_defense_rules(off, faction, t.terrain))
        };
        let build_mut = |f: &mut dyn FnMut(&UnitView, &Order) -> Order| -> Vec<Order> {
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
        let step_closer_unclaimed = |claimed: &mut BTreeSet<Hex>, u: &UnitView, goal: Hex| {
            let dist_cost = reachable_empty_hexes(arena, arena_view, real_view, u, unit_moves(u));
            let cur_d = u.pos.distance(goal);
            let step = dist_cost
                .keys()
                .copied()
                .filter(|h| *h != u.pos && !claimed.contains(h) && h.distance(goal) < cur_d)
                .min_by_key(|&h| (h.distance(goal), std::cmp::Reverse(terrain_def(h)), h))?;
            claimed.insert(step);
            Some(Order::MoveUnit {
                unit: u.id,
                to: step,
            })
        };

        // 5. AllInStorm & SurroundBreach (Attack only): breaks the 1-unit coordinate-descent
        // local optimum against walled/200-HP cities where no single melee unit can breach alone,
        // but 3-5 units storming simultaneously crack the walls and capture within 2-3 turns.
        if theater.kind == TheaterKind::Attack
            && let Some(c) = enemy_city
        {
            let city_eff_hp = c.hp + c.walls_hp;
            let total_storm_dmg: i32 = theater
                .units
                .iter()
                .filter(|id| !fixed_units.contains(id))
                .filter_map(|id| by_id.get(id).copied())
                .filter_map(|u| {
                    shot(u, c.pos)
                        .or_else(|| melee(u, c.pos).filter(|f| u.hp >= 40 && f.loss_chance < 85))
                        .map(|f| f.expected_damage_to_defender)
                })
                .sum();
            let can_one_turn_capture = total_storm_dmg >= city_eff_hp;

            // 5a. All-in simultaneous city storm: ranged fires at city, every healthy/sustainable
            // melee in reach storms the city together (preserving the `loss_chance < 85` guard even
            // on one-turn captures), and outer melee units claim distinct siege-ring tiles.
            let mut claimed = BTreeSet::new();
            let all_in = build_mut(&mut |u, hard_o| {
                if shot(u, c.pos).is_some() {
                    Order::RangedAttack {
                        unit: u.id,
                        target: c.pos,
                    }
                } else if melee(u, c.pos).is_some_and(|f| {
                    u.hp >= 40 && f.loss_chance < 85 && (f.loss_chance < 80 || can_one_turn_capture)
                }) {
                    Order::MoveUnit {
                        unit: u.id,
                        to: c.pos,
                    }
                } else if can_charge(u)
                    && u.hp >= 45
                    && u.pos.distance(c.pos) > 1
                    && let Some(step_o) = step_closer_unclaimed(&mut claimed, u, c.pos)
                {
                    step_o
                } else {
                    hard_o.clone()
                }
            });
            push_restart("all_in_storm", all_in);

            // 5b. Surround & breach: ranged bombards city (or steps into firing range),
            // sustainable melee (hp >= 55, loss_chance == 0) hits city, and outer healthy melee
            // closes onto distinct adjacent siege-ring tiles.
            let mut claimed_s = BTreeSet::new();
            let knows_steel = arena.state.player(me).techs.contains(&TechId::Steel);
            let surround = build_mut(&mut |u, hard_o| {
                if shot(u, c.pos).is_some() {
                    Order::RangedAttack {
                        unit: u.id,
                        target: c.pos,
                    }
                } else if u.ranged > 0 && !pinned_units.contains(&u.id) && u.hp >= 50 {
                    let dist_cost =
                        reachable_empty_hexes(arena, arena_view, real_view, u, unit_moves(u));
                    if let Some(fire_pos) = best_ranged_fire_hex(
                        arena,
                        u,
                        &dist_cost,
                        c.pos,
                        knows_steel,
                        Some(&claimed_s),
                        None,
                        &terrain_def,
                    ) {
                        claimed_s.insert(fire_pos);
                        Order::MoveUnit {
                            unit: u.id,
                            to: fire_pos,
                        }
                    } else {
                        hard_o.clone()
                    }
                } else if melee(u, c.pos).is_some_and(|f| u.hp >= 55 && f.loss_chance == 0) {
                    Order::MoveUnit {
                        unit: u.id,
                        to: c.pos,
                    }
                } else if can_charge(u)
                    && u.hp >= 50
                    && u.pos.distance(c.pos) > 1
                    && let Some(step_o) = step_closer_unclaimed(&mut claimed_s, u, c.pos)
                {
                    step_o
                } else {
                    hard_o.clone()
                }
            });
            push_restart("surround_breach", surround);
        }

        // 6. FocusSpillover & 7. PreserveCounter: greedy kill-accounting across enemies so fire
        // does not waste overkill on a 15-HP target.
        if !foes.is_empty() {
            let pick_ranged = |rem_hp: &mut BTreeMap<UnitId, i32>, u: &UnitView, by_rem: bool| {
                if u.ranged == 0 {
                    return None;
                }
                let (e, dmg) = foes
                    .iter()
                    .filter(|e| rem_hp.get(&e.id).copied().unwrap_or(0) > 0)
                    .filter_map(|e| shot(u, e.pos).map(|f| (e, f.expected_damage_to_defender)))
                    .max_by_key(|(e, dmg)| {
                        let rem = rem_hp[&e.id];
                        (
                            *dmg >= rem,
                            threat_score(e, theater),
                            if by_rem { -rem } else { 0 },
                            std::cmp::Reverse(e.id),
                        )
                    })?;
                *rem_hp.get_mut(&e.id).unwrap() -= dmg;
                Some(Order::RangedAttack {
                    unit: u.id,
                    target: e.pos,
                })
            };
            let pick_melee = |rem_hp: &mut BTreeMap<UnitId, i32>,
                              u: &UnitView,
                              by_rem: bool,
                              safe_only: bool| {
                let (e, dmg) = foes
                    .iter()
                    .filter(|e| rem_hp.get(&e.id).copied().unwrap_or(0) > 0)
                    .filter_map(|e| {
                        melee(u, e.pos)
                            .filter(|f| {
                                if safe_only {
                                    f.loss_chance == 0
                                        && (f.win_chance >= 30
                                            || f.expected_damage_to_defender
                                                >= f.expected_damage_to_attacker)
                                } else {
                                    f.win_chance >= 25
                                        || (f.loss_chance == 0
                                            && f.expected_damage_to_defender >= 25)
                                }
                            })
                            .map(|f| (e, f.expected_damage_to_defender))
                    })
                    .max_by_key(|(e, dmg)| {
                        let rem = rem_hp[&e.id];
                        (
                            *dmg >= rem,
                            threat_score(e, theater),
                            if by_rem { -rem } else { 0 },
                            std::cmp::Reverse(e.id),
                        )
                    })?;
                *rem_hp.get_mut(&e.id).unwrap() -= dmg;
                Some(Order::MoveUnit {
                    unit: u.id,
                    to: e.pos,
                })
            };

            let mut rem_hp: BTreeMap<UnitId, i32> = foes.iter().map(|e| (e.id, e.hp)).collect();
            let spillover = build_mut(&mut |u, hard_o| {
                if let Some(o) = pick_ranged(&mut rem_hp, u, true) {
                    return o;
                }
                if u.ranged > 0
                    && let Some(c) = enemy_city
                    && shot(u, c.pos).is_some()
                {
                    return Order::RangedAttack {
                        unit: u.id,
                        target: c.pos,
                    };
                }
                if let Some(o) = pick_melee(&mut rem_hp, u, true, false) {
                    return o;
                }
                if let Some(c) = enemy_city
                    && melee(u, c.pos).is_some_and(|f| u.hp >= 50 && f.loss_chance == 0)
                {
                    return Order::MoveUnit {
                        unit: u.id,
                        to: c.pos,
                    };
                }
                hard_o.clone()
            });
            push_restart("focus_spillover", spillover);

            // 7. PreserveCounter (Defend / Field): pull back wounded (<45 HP) non-pinned units
            // while healthy units focus-fire threats without throwing away veterans.
            if theater.kind != TheaterKind::Attack {
                let mut claimed_r = BTreeSet::new();
                let mut rem_hp_p: BTreeMap<UnitId, i32> =
                    foes.iter().map(|e| (e.id, e.hp)).collect();
                let safety = |h: Hex| foes.iter().map(|e| e.pos.distance(h)).min().unwrap_or(99);
                let preserve = build_mut(&mut |u, hard_o| {
                    if u.hp < 45 && !pinned_units.contains(&u.id) {
                        let dist_cost =
                            reachable_empty_hexes(arena, arena_view, real_view, u, unit_moves(u));
                        if let Some(&ret) = dist_cost
                            .keys()
                            .filter(|h| {
                                **h != u.pos
                                    && !claimed_r.contains(*h)
                                    && safety(**h) > safety(u.pos)
                            })
                            .max_by_key(|h| (safety(**h), terrain_def(**h), std::cmp::Reverse(**h)))
                        {
                            claimed_r.insert(ret);
                            return Order::MoveUnit {
                                unit: u.id,
                                to: ret,
                            };
                        }
                        return Order::SleepUnit {
                            unit: u.id,
                            until_healed: true,
                        };
                    }
                    if let Some(o) = pick_ranged(&mut rem_hp_p, u, false) {
                        return o;
                    }
                    if let Some(o) = pick_melee(&mut rem_hp_p, u, false, true) {
                        return o;
                    }
                    hard_o.clone()
                });
                push_restart("preserve_counter", preserve);
            }
        }

        if profile.v2 {
            // Core routes ranged attacks on a hostile city tile to the city while city `hp > 0`
            // (`rules::battle::target_at`), so skip debiting garrison HP for ranged shots there.
            let is_enemy_city_absorbing_shot = |pos: Hex| {
                arena_view
                    .cities
                    .iter()
                    .any(|c| c.pos == pos && arena_view.at_war(me, c.owner) && c.hp > 0)
            };

            // 8. CombinedSiege (Attack): siege ranged bombards target city, ordinary ranged clears
            // killable enemy defenders first (else bombards city), melee storms if capturable/safe
            // or clears blockers and claims siege-ring hexes.
            if theater.kind == TheaterKind::Attack
                && let Some(c) = enemy_city
            {
                let city_eff_hp = c.hp + c.walls_hp;
                let total_storm_dmg: i32 = theater
                    .units
                    .iter()
                    .filter(|id| !fixed_units.contains(id))
                    .filter_map(|id| by_id.get(id).copied())
                    .filter_map(|u| {
                        shot(u, c.pos)
                            .or_else(|| {
                                melee(u, c.pos).filter(|f| u.hp >= 40 && f.loss_chance < 80)
                            })
                            .map(|f| f.expected_damage_to_defender)
                    })
                    .sum();
                let can_cap = total_storm_dmg >= city_eff_hp;
                let mut rem_hp_cs: BTreeMap<UnitId, i32> =
                    foes.iter().map(|e| (e.id, e.hp)).collect();
                let mut claimed_cs = BTreeSet::new();
                let combined = build_mut(&mut |u, hard_o| {
                    let is_siege_u = data::has_siege(u.kind, u.siege);
                    if u.ranged > 0 {
                        if is_siege_u && shot(u, c.pos).is_some() {
                            return Order::RangedAttack {
                                unit: u.id,
                                target: c.pos,
                            };
                        }
                        // Non-siege ranged: finish a killable exposed defender first.
                        if let Some((e, dmg)) = foes
                            .iter()
                            .filter(|e| {
                                rem_hp_cs.get(&e.id).copied().unwrap_or(0) > 0
                                    && !is_enemy_city_absorbing_shot(e.pos)
                            })
                            .filter_map(|e| {
                                shot(u, e.pos).map(|f| (e, f.expected_damage_to_defender))
                            })
                            .filter(|(e, dmg)| *dmg >= rem_hp_cs[&e.id])
                            .max_by_key(|(e, _)| {
                                (threat_score(e, theater), std::cmp::Reverse(e.id))
                            })
                        {
                            *rem_hp_cs.get_mut(&e.id).unwrap() -= dmg;
                            return Order::RangedAttack {
                                unit: u.id,
                                target: e.pos,
                            };
                        }
                        if shot(u, c.pos).is_some() {
                            return Order::RangedAttack {
                                unit: u.id,
                                target: c.pos,
                            };
                        }
                        if let Some((e, dmg)) = foes
                            .iter()
                            .filter(|e| {
                                rem_hp_cs.get(&e.id).copied().unwrap_or(0) > 0
                                    && !is_enemy_city_absorbing_shot(e.pos)
                            })
                            .filter_map(|e| {
                                shot(u, e.pos).map(|f| (e, f.expected_damage_to_defender))
                            })
                            .max_by_key(|(e, _)| {
                                (threat_score(e, theater), std::cmp::Reverse(e.id))
                            })
                        {
                            *rem_hp_cs.get_mut(&e.id).unwrap() -= dmg;
                            return Order::RangedAttack {
                                unit: u.id,
                                target: e.pos,
                            };
                        }
                        return hard_o.clone();
                    }
                    if melee(u, c.pos).is_some_and(|f| {
                        c.hp == 0
                            || (can_cap && u.hp >= 40 && f.loss_chance < 80)
                            || (u.hp >= 55 && f.loss_chance == 0)
                    }) {
                        return Order::MoveUnit {
                            unit: u.id,
                            to: c.pos,
                        };
                    }
                    if let Some((e, dmg)) = foes
                        .iter()
                        .filter(|e| rem_hp_cs.get(&e.id).copied().unwrap_or(0) > 0)
                        .filter_map(|e| {
                            melee(u, e.pos)
                                .filter(|f| {
                                    f.loss_chance == 0
                                        && (f.expected_damage_to_defender >= rem_hp_cs[&e.id]
                                            || f.win_chance >= 40)
                                })
                                .map(|f| (e, f.expected_damage_to_defender))
                        })
                        .max_by_key(|(e, dmg)| {
                            (
                                *dmg >= rem_hp_cs[&e.id],
                                threat_score(e, theater),
                                std::cmp::Reverse(e.id),
                            )
                        })
                    {
                        *rem_hp_cs.get_mut(&e.id).unwrap() -= dmg;
                        return Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        };
                    }
                    if can_charge(u)
                        && u.hp >= 50
                        && u.pos.distance(c.pos) > 1
                        && let Some(step_o) = step_closer_unclaimed(&mut claimed_cs, u, c.pos)
                    {
                        return step_o;
                    }
                    hard_o.clone()
                });
                push_restart("combined_siege", combined);
            }

            // 9. SiegeKiller & CityShield (Defend): reinforce an empty or badly hurt own city
            // (using Legatum's garrison/supporter rules) while remaining units focus-fire enemy
            // siege, city-bombarding ranged, and adjacent city-attackers with spillover tracking.
            if theater.kind == TheaterKind::Defend
                && !foes.is_empty()
                && let Some(oc) = theater
                    .city
                    .and_then(|id| arena_view.cities.iter().find(|c| c.id == id))
                    .filter(|c| c.owner == me)
            {
                let cur_garrison = arena_view
                    .units
                    .iter()
                    .find(|u| u.owner == me && u.pos == oc.pos && is_combat_unit(u.kind));
                let needs_reinforce =
                    cur_garrison.is_none() || cur_garrison.is_some_and(|g| g.hp < 50);
                let reinforce_unit: Option<UnitId> = if needs_reinforce {
                    theater
                        .units
                        .iter()
                        .filter(|id| !fixed_units.contains(id) && !pinned_units.contains(id))
                        .filter_map(|id| by_id.get(id).copied())
                        .filter(|u| {
                            u.pos != oc.pos && u.hp >= 45 && u.pos.distance(oc.pos) <= unit_moves(u)
                        })
                        .filter(|u| {
                            let moves = unit_moves(u);
                            let dist_cost =
                                reachable_empty_hexes(arena, arena_view, real_view, u, moves);
                            dist_cost.contains_key(&oc.pos)
                                || can_step_into_city_supporter(arena, u, moves, &dist_cost, oc.pos)
                        })
                        .max_by_key(|u| (u.ranged == 0, u.strength, u.hp, std::cmp::Reverse(u.id)))
                        .map(|u| u.id)
                } else {
                    None
                };

                let siege_prio = |e: &UnitView| -> (bool, bool, bool, i32) {
                    let is_siege = data::has_siege(e.kind, e.siege);
                    let threatens_city_ranged = e.ranged > 0 && e.pos.distance(oc.pos) <= e.range;
                    let adj_city = e.pos.distance(oc.pos) == 1;
                    (
                        is_siege,
                        threatens_city_ranged,
                        adj_city,
                        threat_score(e, theater),
                    )
                };
                let mut rem_hp_sk: BTreeMap<UnitId, i32> =
                    foes.iter().map(|e| (e.id, e.hp)).collect();
                let siege_killer = build_mut(&mut |u, hard_o| {
                    if reinforce_unit == Some(u.id) {
                        return Order::MoveUnit {
                            unit: u.id,
                            to: oc.pos,
                        };
                    }
                    if u.ranged > 0
                        && let Some((e, dmg)) = foes
                            .iter()
                            .filter(|e| {
                                rem_hp_sk.get(&e.id).copied().unwrap_or(0) > 0
                                    && !is_enemy_city_absorbing_shot(e.pos)
                            })
                            .filter_map(|e| {
                                shot(u, e.pos).map(|f| (e, f.expected_damage_to_defender))
                            })
                            .max_by_key(|(e, dmg)| {
                                (
                                    *dmg >= rem_hp_sk[&e.id],
                                    siege_prio(e),
                                    std::cmp::Reverse(e.id),
                                )
                            })
                    {
                        *rem_hp_sk.get_mut(&e.id).unwrap() -= dmg;
                        return Order::RangedAttack {
                            unit: u.id,
                            target: e.pos,
                        };
                    }
                    if let Some((e, dmg)) = foes
                        .iter()
                        .filter(|e| rem_hp_sk.get(&e.id).copied().unwrap_or(0) > 0)
                        .filter_map(|e| {
                            melee(u, e.pos)
                                .filter(|f| {
                                    f.win_chance >= 25
                                        || (f.loss_chance == 0
                                            && f.expected_damage_to_defender >= 25)
                                })
                                .map(|f| (e, f.expected_damage_to_defender))
                        })
                        .max_by_key(|(e, dmg)| {
                            (
                                *dmg >= rem_hp_sk[&e.id],
                                siege_prio(e),
                                std::cmp::Reverse(e.id),
                            )
                        })
                    {
                        *rem_hp_sk.get_mut(&e.id).unwrap() -= dmg;
                        return Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        };
                    }
                    hard_o.clone()
                });
                push_restart("siege_killer", siege_killer);
            }
        }
    }

    restarts
}

/// `LiveTactical v2` (`jtd >= 3`) Stage 3 adoption rule across all 4 distinct foe modes
/// (`hard`, `sortie`, `counter_focus`, `siege_rush`).
///
/// Requires `mean_d >= MIN_GAIN` and strict improvement in risk-adjusted score
/// `(3 * mean + worst) / 4`. Adopts via one of three paths:
/// - Standard multi-mode bound: at most 1 foe mode regresses and none drops below
///   `-mean_d.min(MAX_FOE_MODE_DROP)`,
/// - Strict minimax upgrade: at most 1 foe mode regresses and the new worst-case floor lifts by
///   at least `+100` (`worst_best >= worst_hard + 100`), intentionally permitting a higher peak
///   mode to drop by more than `MAX_FOE_MODE_DROP` in exchange for a strictly safer floor, OR
/// - Catastrophe-save bound: worst-case outcome improves by `>= 250` (e.g. saving a city from
///   `CityRush`) while every individual foe mode's regression stays within `-35`.
fn confirm_adoption_v2(hard_modes: &[i64], best_modes: &[i64]) -> (bool, i64) {
    let m = hard_modes.len();
    if m == 0 || m != best_modes.len() {
        return (false, 0);
    }
    let mut sum_hard = 0i64;
    let mut sum_best = 0i64;
    let mut worst_hard = i64::MAX;
    let mut worst_best = i64::MAX;
    let mut min_diff = i64::MAX;
    let mut regressing = 0usize;
    for (&h, &b) in hard_modes.iter().zip(best_modes) {
        sum_hard += h;
        sum_best += b;
        worst_hard = worst_hard.min(h);
        worst_best = worst_best.min(b);
        let d = b - h;
        min_diff = min_diff.min(d);
        if d < 0 {
            regressing += 1;
        }
    }
    let m_i64 = m as i64;
    let mean_hard = sum_hard / m_i64;
    let mean_best = sum_best / m_i64;
    let mean_d = (sum_best - sum_hard) / m_i64;
    if mean_d < MIN_GAIN {
        return (false, mean_d);
    }
    let risk_hard = (mean_hard * 3 + worst_hard) / 4;
    let risk_best = (mean_best * 3 + worst_best) / 4;
    if risk_best <= risk_hard {
        return (false, mean_d);
    }
    let max_drop = mean_d.min(MAX_FOE_MODE_DROP);
    let max_regressing = usize::from(m >= 3);
    let standard_ok = regressing <= max_regressing && min_diff >= -max_drop;
    let minimax_upgrade = regressing <= max_regressing && worst_best >= worst_hard + 100;
    let catastrophe_save = (worst_best - worst_hard) >= 250 && min_diff >= -35;
    (standard_ok || minimax_upgrade || catastrophe_save, mean_d)
}

/// Deep-mode (`jtd == 1 | 2`) Stage 3 adoption rule with minimax worst-case check:
/// accepts any candidate accepted by [`confirm_adoption_deep`] OR a strict minimax upgrade
/// (`mean_d >= MIN_GAIN`, at most 1 regressing mode, and every mode of `best` beats `hard`'s
/// worst case by at least `+100`).
fn confirm_adoption_deep_modes(hard_modes: &[i64], best_modes: &[i64]) -> (bool, i64) {
    let m = hard_modes.len();
    if m == 0 || m != best_modes.len() {
        return (false, 0);
    }
    let mut diffs = [0i64; 4];
    let mut worst_hard = i64::MAX;
    let mut worst_best = i64::MAX;
    let mut regressing = 0usize;
    for (i, (&h, &b)) in hard_modes.iter().zip(best_modes).enumerate() {
        worst_hard = worst_hard.min(h);
        worst_best = worst_best.min(b);
        let d = b - h;
        diffs[i] = d;
        if d < 0 {
            regressing += 1;
        }
    }
    let (ok, mean_d) = confirm_adoption_deep(&diffs[..m]);
    if ok {
        return (true, mean_d);
    }
    let minimax_upgrade = mean_d >= MIN_GAIN && regressing <= 1 && worst_best >= worst_hard + 100;
    (minimax_upgrade, mean_d)
}

/// Deep-mode (`jtd == 1 | 2`) Stage 3 adoption rule: deterministic multi-mode worst-case-bounded
/// acceptance across the `M = profile.foe_modes` (3) distinct Turn-1 opponent responses
/// (`hard`, `sortie`, `counter_focus`).
///
/// Rules 103+ combat is deterministic (seed-independent rollout cache hits replay identical
/// outcomes across seeds), so deep mode evaluates each distinct opponent response once rather
/// than inflating 3 deterministic modes into 12 pseudo-independent samples. A candidate is
/// adopted iff:
/// 1. Mean gain across the `M` distinct opponent responses `>= MIN_GAIN`,
/// 2. Worst single opponent response `>= -mean_d.min(MAX_FOE_MODE_DROP)` (no collapse), and
/// 3. At most 1 opponent response regresses (`< 0`), rejecting single-mode spikes that lose
///    against the majority of opponent responses while accepting weakly dominant gains.
fn confirm_adoption_deep(mode_diffs: &[i64]) -> (bool, i64) {
    if mode_diffs.is_empty() {
        return (false, 0);
    }
    let m = mode_diffs.len() as i64;
    let sum_d: i64 = mode_diffs.iter().sum();
    let mean_d = sum_d / m;
    if mean_d < MIN_GAIN {
        return (false, mean_d);
    }
    let max_drop = mean_d.min(MAX_FOE_MODE_DROP);
    let regressing = mode_diffs.iter().filter(|&&d| d < 0).count();
    if regressing > 1 || mode_diffs.iter().any(|&d| d < -max_drop) {
        return (false, mean_d);
    }
    (true, mean_d)
}

/// Default (`jtd == 0`) Stage 3 adoption gate preserved unchanged for bit-identity:
/// requires `mean_d >= MIN_GAIN` and `t >= sqrt(2)` across `CONFIRM_SAMPLES`.
fn confirm_adoption_base(diffs: &[i64; CONFIRM_SAMPLES]) -> (bool, i64) {
    let n = CONFIRM_SAMPLES as i64;
    let sum_d: i64 = diffs.iter().sum();
    let mean_d = sum_d / n;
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
    if mean_d < MIN_GAIN || lhs < 2 * ss {
        return (false, mean_d);
    }
    (true, mean_d)
}

/// Tracks the highest-scoring Stage-3-confirmable candidate visited during deep/v2 search so
/// Stage 2/2b wandering onto a higher-raw-score but Stage-3-rejected line falls back to the best
/// confirmed improvement instead of discarding all search gains back to `hard`.
struct SafeCandidateTracker {
    profile: TacticsProfile,
    hard_score: i64,
    hard_modes: [i64; 4],
    hard_m: usize,
    best: Option<(i64, Vec<Order>, &'static str)>,
}

impl SafeCandidateTracker {
    fn new(profile: TacticsProfile, hard_score: i64, hard_modes: [i64; 4], hard_m: usize) -> Self {
        Self {
            profile,
            hard_score,
            hard_modes,
            hard_m,
            best: None,
        }
    }

    fn record(&mut self, sc: i64, modes: &[i64], orders: &[Order], name: &'static str) {
        if !self.profile.deep || modes.len() != self.hard_m || sc <= self.hard_score {
            return;
        }
        let (ok, _) = if self.profile.v2 {
            confirm_adoption_v2(&self.hard_modes[..self.hard_m], modes)
        } else {
            confirm_adoption_deep_modes(&self.hard_modes[..self.hard_m], modes)
        };
        if ok && self.best.as_ref().is_none_or(|(bs, _, _)| sc > *bs) {
            self.best = Some((sc, orders.to_vec(), name));
        }
    }

    /// Resolve Stage 3 adoption: confirm `best_orders` first, and if rejected on deep/v2, fall
    /// back to confirming `self.best`. Returns `(adopted, final_gain, final_score, final_orders, final_name)`.
    fn resolve<F>(
        self,
        hard_orders: &[Order],
        mut best_score: i64,
        mut best_orders: Vec<Order>,
        mut best_name: &'static str,
        mut confirm: F,
    ) -> (bool, i64, i64, Vec<Order>, &'static str)
    where
        F: FnMut(&[Order]) -> (bool, i64),
    {
        let mut final_gain = 0i64;
        let mut adopted = if best_score > self.hard_score && best_orders != hard_orders {
            let (ok, mean_d) = confirm(&best_orders);
            final_gain = mean_d;
            ok
        } else {
            false
        };
        if !adopted
            && self.profile.deep
            && let Some((safe_sc, safe_orders, safe_name)) = self.best
            && safe_orders != best_orders
            && safe_orders != hard_orders
        {
            let (ok, mean_d) = confirm(&safe_orders);
            if ok {
                best_score = safe_sc;
                best_orders = safe_orders;
                best_name = safe_name;
                final_gain = mean_d;
                adopted = true;
            }
        }
        (adopted, final_gain, best_score, best_orders, best_name)
    }
}

/// Teams we are proposing or accepting Peace with this turn, with city terms or without (empty when `!deep`).
fn peace_teams_for_turn(
    view: &PlayerView,
    scripted: &[Order],
    profile: TacticsProfile,
) -> BTreeSet<legatum_core::TeamId> {
    if !profile.deep {
        return BTreeSet::new();
    }
    scripted
        .iter()
        .filter_map(|o| match o {
            Order::ProposeTreaty {
                to,
                kind: legatum_core::diplomacy::TreatyKind::Peace,
                ..
            }
            | Order::ProposeSettlement { to, .. } => Some(*to),
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal && p.kind == legatum_core::diplomacy::TreatyKind::Peace)
                .map(|p| p.from),
            _ => None,
        })
        .collect()
}

/// Build up to 5 deduplicated arena `AirStrike` policies for `own_planes` in `theater`:
/// - Index 0 (`"air_scripted"`): exact `scripted_air` baseline for `own_planes`.
/// - `"air_bombers"`: Bombers/non-guard aircraft strike (city on Attack while `hp > 0` or
///   garrisoned, else spillover-aware highest threat) while all Fighters remain on CAP guard.
/// - `"air_city"`: all eligible planes focus enemy target city while `hp > 0` or garrisoned
///   (never empty 0-HP city), falling back to highest threat.
/// - `"air_threat"`: all eligible planes focus highest-threat / killable live enemy units
///   (spillover-aware, no 0-HP overkill).
/// - `"air_guard"`: hold all `own_planes` (Fighters stay on guard to intercept visible enemy
///   bombers; Bombers hold rather than flying into AirDefence/Fighter traps or empty 0-HP overkill).
///
/// Trade-offs like Fighter interception, Air Defence loss, and wounded HP are priced directly by
/// `jtd=3`'s 4-turn minimax arena rollouts (`play_tactical_turn`) rather than pre-clamping with
/// `air.rs` passivity heuristics (which empirically erased the combined-arms gain).
fn build_theater_air_policies(
    arena: &Arena,
    view: &PlayerView,
    theater: &Theater,
    own_planes: &[UnitId],
    scripted_air: &[Order],
    peace_teams: &BTreeSet<legatum_core::TeamId>,
) -> Vec<(&'static str, Vec<Order>)> {
    if own_planes.is_empty() {
        return Vec::new();
    }
    let me = view.me;
    let enemy_team = view.team_of(theater.enemy);
    let is_hostile = |owner: PlayerId| {
        owner != me
            && !owner.is_barbarian()
            && view.team_of(owner) == enemy_team
            && view.at_war(me, owner)
            && !peace_teams.contains(&view.team_of(owner))
    };

    // Policy 0: exact scripted baseline for `own_planes` inside this arena.
    let mut scripted_in_arena = Vec::new();
    for &pid in own_planes {
        if let Some(Order::AirStrike { target, .. }) = scripted_air
            .iter()
            .find(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == pid))
            && let Some(at) = arena.to_arena(*target)
        {
            scripted_in_arena.push(Order::AirStrike {
                plane: pid,
                target: at,
            });
        }
    }

    let mut policies: Vec<(&'static str, Vec<Order>)> = vec![("air_scripted", scripted_in_arena)];
    let mut push_unique = |name: &'static str, os: Vec<Order>| {
        if !policies.iter().any(|(_, existing)| *existing == os) {
            policies.push((name, os));
        }
    };

    // Visible enemy combat units inside this arena (strictly verified on `view`).
    let visible_foes: Vec<(UnitId, Hex, i32, i32)> = view
        .units
        .iter()
        .filter(|u| {
            is_hostile(u.owner)
                && is_combat_unit(u.kind)
                && arena.window.holds(u.pos)
                && view.tile(u.pos).is_some_and(|t| t.visible)
        })
        .filter_map(|u| {
            let at = arena.to_arena(u.pos)?;
            let prio = threat_score(u, theater);
            Some((u.id, at, u.hp, prio))
        })
        .collect();

    // Visible enemy target city (only strike if hp > 0 or garrisoned; never empty 0-HP city).
    let enemy_city_target: Option<(Hex, i32, bool)> = if theater.kind == TheaterKind::Attack {
        theater.city.and_then(|cid| {
            let c = view.cities.iter().find(|c| {
                c.id == cid
                    && is_hostile(c.owner)
                    && c.visible
                    && arena.window.holds(c.pos)
                    && view.tile(c.pos).is_some_and(|t| t.visible)
            })?;
            let at = arena.to_arena(c.pos)?;
            let guarded = visible_foes.iter().any(|&(_, fpos, _, _)| fpos == at);
            Some((at, c.hp, guarded))
        })
    } else {
        None
    };

    let plane_is_guard = |pid: UnitId| -> bool {
        arena
            .state
            .aircraft
            .iter()
            .find(|a| a.id == pid)
            .is_some_and(|a| crate::air::front::is_guard(a.kind))
    };

    let plane_in_range = |pid: UnitId, target_arena: Hex| -> bool {
        let Some(a) = arena.state.aircraft.iter().find(|a| a.id == pid) else {
            return false;
        };
        let Some(base) = arena.state.cities.get(&a.city) else {
            return false;
        };
        let stats = data::unit_stats(a.kind);
        if stats.ranged <= 0 {
            return false;
        }
        let d = base.pos.distance(target_arena);
        d >= 1 && (data::has_unlimited_air_range(a.kind) || d <= stats.range)
    };

    // Policy 1: Bombers strike, Fighters guard (non-guard aircraft strike city or top threat
    // while every Fighter stays on CAP guard to intercept enemy Bombers).
    let has_guard = own_planes.iter().any(|&pid| plane_is_guard(pid));
    let has_non_guard = own_planes.iter().any(|&pid| !plane_is_guard(pid));
    if has_guard && has_non_guard {
        let mut rem_hp: BTreeMap<UnitId, i32> = visible_foes
            .iter()
            .map(|&(id, _, hp, _)| (id, hp))
            .collect();
        let mut bombers_only = Vec::new();
        for &pid in own_planes {
            if plane_is_guard(pid) {
                continue;
            }
            if let Some((cpos, chp, guarded)) = enemy_city_target
                && (chp > 0 || guarded)
                && plane_in_range(pid, cpos)
            {
                bombers_only.push(Order::AirStrike {
                    plane: pid,
                    target: cpos,
                });
                continue;
            }
            let best = visible_foes
                .iter()
                .filter(|&&(id, fpos, _, _)| {
                    rem_hp.get(&id).copied().unwrap_or(0) > 0 && plane_in_range(pid, fpos)
                })
                .max_by_key(|&&(id, _, _, prio)| {
                    let hp = rem_hp[&id];
                    (hp <= 45, prio, std::cmp::Reverse(id))
                })
                .or_else(|| {
                    visible_foes
                        .iter()
                        .filter(|&&(_, fpos, _, _)| plane_in_range(pid, fpos))
                        .max_by_key(|&&(id, _, _, prio)| (prio, std::cmp::Reverse(id)))
                });
            if let Some(&(tid, fpos, _, _)) = best {
                bombers_only.push(Order::AirStrike {
                    plane: pid,
                    target: fpos,
                });
                if let Some(hp) = rem_hp.get_mut(&tid) {
                    *hp = (*hp - 40).max(0);
                }
            }
        }
        push_unique("air_bombers", bombers_only);
    }

    // Policy 2: Focus enemy city while hp > 0 or garrisoned (fall back to top threat if empty 0-HP).
    if let Some((cpos, chp, guarded)) = enemy_city_target
        && (chp > 0 || guarded)
    {
        let mut focus_city = Vec::new();
        for &pid in own_planes {
            if plane_in_range(pid, cpos) {
                focus_city.push(Order::AirStrike {
                    plane: pid,
                    target: cpos,
                });
            } else if let Some(&(_, fpos, _, _)) = visible_foes
                .iter()
                .filter(|&&(_, fpos, _, _)| plane_in_range(pid, fpos))
                .max_by_key(|&&(id, _, hp, prio)| (hp <= 45, prio, std::cmp::Reverse(id)))
            {
                focus_city.push(Order::AirStrike {
                    plane: pid,
                    target: fpos,
                });
            }
        }
        push_unique("air_city", focus_city);
    }

    // Policy 3: Focus highest-threat / killable live enemy unit (spillover-aware, no 0-HP overkill).
    if !visible_foes.is_empty() {
        let mut rem_hp: BTreeMap<UnitId, i32> = visible_foes
            .iter()
            .map(|&(id, _, hp, _)| (id, hp))
            .collect();
        let mut focus_threat = Vec::new();
        for &pid in own_planes {
            let best = visible_foes
                .iter()
                .filter(|&&(id, fpos, _, _)| {
                    rem_hp.get(&id).copied().unwrap_or(0) > 0 && plane_in_range(pid, fpos)
                })
                .max_by_key(|&&(id, _, _, prio)| {
                    let hp = rem_hp[&id];
                    (hp <= 45, prio, std::cmp::Reverse(id))
                })
                .or_else(|| {
                    visible_foes
                        .iter()
                        .filter(|&&(_, fpos, _, _)| plane_in_range(pid, fpos))
                        .max_by_key(|&&(id, _, _, prio)| (prio, std::cmp::Reverse(id)))
                });
            if let Some(&(tid, fpos, _, _)) = best {
                focus_threat.push(Order::AirStrike {
                    plane: pid,
                    target: fpos,
                });
                if let Some(hp) = rem_hp.get_mut(&tid) {
                    *hp = (*hp - 40).max(0);
                }
            }
        }
        push_unique("air_threat", focus_threat);
    }

    // Policy 4: Hold / Guard (Fighters intercept visible enemy bombers; Bombers rest / avoid traps).
    push_unique("air_guard", Vec::new());

    policies
}

/// Entry point: search all active combat theaters and return the improved order set + optional log.
pub(crate) fn choose(
    brain: &ScriptedBrain,
    config: &SearchConfig,
    view: &PlayerView,
    scripted: Vec<Order>,
    allocation: &crate::OperationAllocation,
) -> (Vec<Order>, Option<SearchEvent>) {
    let mut held_planes = BTreeSet::new();
    choose_with_air(
        brain,
        config,
        view,
        scripted,
        allocation,
        &[],
        &mut held_planes,
    )
}

/// Air-aware entry point (`jta`): coordinates own aircraft in range of active theaters alongside
/// ground units, recording any explicitly held planes in `held_planes` so `extend_air` preserves
/// guard holds and empty 0-HP overkill suppressions.
pub(crate) fn choose_with_air(
    brain: &ScriptedBrain,
    config: &SearchConfig,
    view: &PlayerView,
    mut scripted: Vec<Order>,
    allocation: &crate::OperationAllocation,
    scripted_air: &[Order],
    held_planes: &mut BTreeSet<UnitId>,
) -> (Vec<Order>, Option<SearchEvent>) {
    // Lazily project any queued Turn-1 `Order::PromoteUnit` free actions onto a projected
    // `PlayerView` before theater detection and Arena construction (matching core turn resolution,
    // where promotions resolve before combat and movement). Zero clone overhead on non-promo turns.
    let pending_promos: Vec<PendingPromotion> = scripted
        .iter()
        .chain(scripted_air.iter())
        .filter_map(|o| match *o {
            Order::PromoteUnit { unit, perk } => Some(PendingPromotion { unit, perk }),
            _ => None,
        })
        .collect();
    let projected_view: Cow<'_, PlayerView> = if pending_promos.is_empty() {
        Cow::Borrowed(view)
    } else {
        let mut v = view.clone();
        project_promotions_on_view(&mut v, &pending_promos);
        Cow::Owned(v)
    };
    let view: &PlayerView = &projected_view;

    let profile = TacticsProfile::from_config(config);
    // Compute peace_teams BEFORE find_theaters so Attack theaters against a Peace-turn rival are
    // skipped before Field-clash deduplication, theater capping, and unit assignment.
    let peace_teams = peace_teams_for_turn(view, &scripted, profile);
    let theaters = find_theaters(view, profile, &peace_teams);
    if theaters.is_empty() {
        return (scripted, None);
    }

    let total_budget = if config.joint_tactics_budget > 0 {
        config.joint_tactics_budget as usize
    } else {
        profile.default_budget
    };
    let per_theater_budget = (total_budget / theaters.len()).max(profile.min_theater_budget);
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
    // Explicit caller `brain.allocation.protected_units` and active Strike / explicit-gene
    // (`decisions.operations > 0`) operation rosters stay fixed in `joint_tactics`. Live
    // `OperationKind::Defend` roster units (when not explicitly frozen in `brain.allocation`)
    // remain editable in defensive/field theaters so local tactical combat search (jtd=1/2/3)
    // can optimize their fighting, while staying fixed against `TheaterKind::Attack` and
    // shielded by `OperationAllocation::protected_units` from macro/civilian/upgrade/retirement.
    let live_defend_roster: BTreeSet<UnitId> = if brain.decisions.operations == 0 {
        brain
            .campaigns
            .operation
            .as_ref()
            .filter(|op| {
                op.running() && matches!(op.kind, crate::operation::OperationKind::Defend { .. })
            })
            .map(|op| {
                op.roster
                    .iter()
                    .copied()
                    .filter(|uid| !brain.allocation.protected_units.contains(uid))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        BTreeSet::new()
    };
    let mut always_fixed: BTreeSet<UnitId> = BTreeSet::new();
    let me_faction = view.faction_of(view.me);
    for o in &scripted {
        if let Order::FoundCity { unit, .. }
        | Order::UpgradeUnit { unit, .. }
        | Order::UpgradeSiege { unit, .. } = o
        {
            always_fixed.insert(*unit);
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
                    always_fixed.insert(uid);
                }
            }
        }
    }
    let mut fixed_units: BTreeSet<UnitId> = allocation.protected_units.clone();
    fixed_units.extend(always_fixed.iter().copied());

    let mut summary_options: Vec<SearchOption> = Vec::new();
    let mut any_changed = false;
    let mut used_planes: BTreeSet<UnitId> = BTreeSet::new();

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

        let mut arena = Arena::from_view(view, theater, base_seed, profile.arena_window);
        let center_arena = arena.to_arena(theater.center).unwrap_or(Hex::new(0, 0));

        // Optional `jta` air enrichment (strictly PlayerView-only).
        let mut own_theater_planes: Vec<UnitId> = Vec::new();
        let mut air_policy_defs: Vec<(&'static str, Vec<Order>)> = Vec::new();
        let mut single_scripted_air: Vec<Order> = Vec::new();
        if profile.air {
            own_theater_planes = arena.enrich_for_air(
                view,
                theater,
                scripted_air,
                &scripted,
                &allocation.protected_units,
                (&used_planes, held_planes),
            );
            if !own_theater_planes.is_empty() {
                air_policy_defs = build_theater_air_policies(
                    &arena,
                    view,
                    theater,
                    &own_theater_planes,
                    scripted_air,
                    &peace_teams,
                );
                if air_policy_defs.len() <= 1 {
                    if let Some((_, fixed_air)) = air_policy_defs.pop() {
                        single_scripted_air = fixed_air;
                    }
                    air_policy_defs.clear();
                }
            }
        }
        let air_policy_orders: Vec<Vec<Order>> =
            air_policy_defs.iter().map(|(_, os)| os.clone()).collect();
        let has_air_slot = !air_policy_orders.is_empty();

        let public = legatum_core::tactical_public_view(&arena.state);
        let arena_view = legatum_core::tactical_view(&arena.state, view.me, &public);
        let foes = precompute_foes(&arena.state, &public, view.me, theater, base_seed, profile);
        let active_modes = if profile.v2 {
            distinct_v2_foe_modes(&foes, theater.kind)
        } else {
            Vec::new()
        };
        let screen_n = if profile.v2 {
            active_modes.len()
        } else {
            profile.screen_samples
        };

        let search_seeds: Vec<u64> = (0..screen_n as u64)
            .map(|k| Rng::derive(base_seed, &[JOINT_STREAM, 99, k]).next_u64())
            .collect();
        let confirm_seeds: Vec<u64> = (0..CONFIRM_SAMPLES as u64)
            .map(|k| Rng::derive(base_seed, &[JOINT_STREAM, 199, k]).next_u64())
            .collect();

        let theater_set: BTreeSet<UnitId> = theater.units.iter().copied().collect();
        let mut base_other: Vec<Order> = scripted
            .iter()
            .filter(|o| {
                matches!(o, Order::AirStrike { .. })
                    || order_unit(o).is_some_and(|u| !theater_set.contains(&u))
            })
            .filter_map(|o| arena.fight_order_in(o))
            .collect();
        if !single_scripted_air.is_empty() {
            base_other.extend(single_scripted_air.iter().cloned());
        }

        let mut hard_unit_orders: Vec<Order> = theater
            .units
            .iter()
            .map(|&uid| {
                scripted
                    .iter()
                    .find(|o| order_unit(o) == Some(uid))
                    .and_then(|o| arena.fight_order_in(o))
                    .unwrap_or(Order::SkipUnit { unit: uid })
            })
            .collect();
        if has_air_slot {
            hard_unit_orders.push(air_policy_slot(0));
        }

        let peace_city_hexes_arena: BTreeSet<Hex> = if profile.deep && !peace_teams.is_empty() {
            arena_view
                .cities
                .iter()
                .filter(|c| {
                    c.owner != view.me && peace_teams.contains(&arena_view.team_of(c.owner))
                })
                .map(|c| c.pos)
                .collect()
        } else {
            BTreeSet::new()
        };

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
            active_modes,
            value_ctx: value_feats.as_ref(),
            preservation,
            profile,
            peace_teams: &peace_teams,
            air_policies: &air_policy_orders,
            known: Vec::new(),
            cont_tt: ContTable::new(profile.horizon >= 3),
        };

        let theater_fixed: BTreeSet<UnitId> =
            if theater.kind != TheaterKind::Attack && !live_defend_roster.is_empty() {
                fixed_units
                    .iter()
                    .copied()
                    .filter(|uid| always_fixed.contains(uid) || !live_defend_roster.contains(uid))
                    .collect()
            } else {
                fixed_units.clone()
            };

        // Stage 1: Evaluate squad restarts on screen_samples (Hard + Sortie [+ Counter-Focus]).
        let mut restarts: Vec<(&'static str, Vec<Order>)> = Vec::new();
        for (name, cand) in squad_restarts(
            &arena,
            &arena_view,
            view,
            theater,
            &hard_unit_orders[..theater.units.len()],
            &pinned_units,
            &theater_fixed,
            profile,
            &peace_city_hexes_arena,
        ) {
            // A shot the real game refuses keeps that unit's Hard order instead.
            let mut cand: Vec<Order> = cand
                .into_iter()
                .zip(&hard_unit_orders[..theater.units.len()])
                .map(|(o, hard_o)| {
                    if arena.shot_ok_for(view, &o, profile.air) {
                        o
                    } else {
                        hard_o.clone()
                    }
                })
                .collect();
            if has_air_slot {
                cand.push(air_policy_slot(0));
            }
            if restarts.is_empty() || !restarts.iter().any(|(_, r)| *r == cand) {
                restarts.push((name, cand));
            }
        }
        // Seed each distinct non-scripted theater air policy as a Stage-1 restart (`jta` only).
        if has_air_slot {
            for (p_idx, &(p_name, _)) in air_policy_defs.iter().enumerate().skip(1) {
                let mut cand = hard_unit_orders.clone();
                cand[theater.units.len()] = air_policy_slot(p_idx);
                if !restarts.iter().any(|(_, r)| *r == cand) {
                    restarts.push((p_name, cand));
                }
            }
        }
        let mut hard_modes = [0i64; 4];
        let (hard_score, hard_m) = rollouts.eval_modes(
            &restarts[0].1,
            &search_seeds,
            screen_n,
            &mut budget,
            &mut hard_modes,
        );
        let mut best_orders = restarts[0].1.clone();
        let mut best_score = hard_score;
        let mut best_name = restarts[0].0;
        let mut safe_tracker = SafeCandidateTracker::new(profile, hard_score, hard_modes, hard_m);
        let mut scored_restarts: Vec<(&'static str, Vec<Order>, i64)> = if profile.v2 {
            vec![(restarts[0].0, restarts[0].1.clone(), hard_score)]
        } else {
            Vec::new()
        };

        for (name, cand) in restarts.iter().skip(1) {
            if budget < screen_n {
                break;
            }
            let mut cand_modes = [0i64; 4];
            let (sc, cm) =
                rollouts.eval_modes(cand, &search_seeds, screen_n, &mut budget, &mut cand_modes);
            safe_tracker.record(sc, &cand_modes[..cm], cand, name);
            if profile.v2 {
                scored_restarts.push((name, cand.clone(), sc));
            }
            if sc > best_score {
                best_score = sc;
                best_orders = cand.clone();
                best_name = name;
            }
        }

        // Stage 2: Per-unit coordinate descent (up to profile.descent_passes) on screen_samples.
        let mut portfolios: Vec<Vec<Order>> = theater
            .units
            .iter()
            .zip(&hard_unit_orders[..theater.units.len()])
            .map(|(&uid, hard_o)| {
                if theater_fixed.contains(&uid) {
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
                    profile,
                    &peace_city_hexes_arena,
                );
                // The Hard order stays first; other options must stand in the real game.
                let mut first = true;
                opts.retain(|o| {
                    std::mem::take(&mut first) || arena.shot_ok_for(view, o, profile.air)
                });
                opts
            })
            .collect();
        if has_air_slot {
            portfolios.push((0..air_policy_orders.len()).map(air_policy_slot).collect());
        }

        let mut run_descent = |rollouts: &mut Rollouts<'_>,
                               orders: &mut Vec<Order>,
                               score: &mut i64,
                               name: &'static str,
                               local_budget: &mut usize,
                               max_passes: usize| {
            for _pass in 0..max_passes {
                let mut improved_pass = false;
                for (u_idx, opts) in portfolios.iter().enumerate() {
                    if *local_budget < screen_n {
                        break;
                    }
                    if opts.len() <= 1 {
                        continue;
                    }
                    let mut best_u_opt: Option<(i64, Order)> = None;
                    let mut trial = orders.clone();
                    for opt in opts {
                        if *opt == orders[u_idx] {
                            continue;
                        }
                        if *local_budget < screen_n {
                            break;
                        }
                        trial[u_idx] = opt.clone();
                        let mut cand_modes = [0i64; 4];
                        let (sc, cm) = rollouts.eval_modes(
                            &trial,
                            &search_seeds,
                            screen_n,
                            local_budget,
                            &mut cand_modes,
                        );
                        safe_tracker.record(sc, &cand_modes[..cm], &trial, name);
                        if sc > *score && best_u_opt.as_ref().is_none_or(|(b, _)| sc > *b) {
                            best_u_opt = Some((sc, opt.clone()));
                        }
                    }
                    if let Some((sc, cand_opt)) = best_u_opt {
                        *score = sc;
                        orders[u_idx] = cand_opt;
                        improved_pass = true;
                    }
                }
                if !improved_pass {
                    break;
                }
            }
        };

        if !profile.v2 {
            run_descent(
                &mut rollouts,
                &mut best_orders,
                &mut best_score,
                best_name,
                &mut budget,
                profile.descent_passes,
            );
        } else {
            // Top-2 distinct-basin beam descent: also refine the highest-scoring Stage-1 restart
            // that differs from `best_orders` on >=2 units (within 400 pts of `best_score`) so we
            // escape single-basin local optima (e.g. storm vs spillover).
            let runner_up = scored_restarts
                .into_iter()
                .filter(|(_, ord, sc)| {
                    *sc + 400 >= best_score
                        && ord.iter().zip(&best_orders).filter(|(a, b)| a != b).count() >= 2
                })
                .max_by_key(|(_, _, sc)| *sc);

            let pair_reserve = (12 * screen_n).min(budget / 6);
            let descent_total = budget.saturating_sub(pair_reserve);
            if let Some((r_name, mut r_orders, mut r_score)) = runner_up {
                let mut primary_budget = (descent_total * 65 / 100).max(screen_n);
                primary_budget = primary_budget.min(descent_total);
                let leftover_before = budget - primary_budget;
                run_descent(
                    &mut rollouts,
                    &mut best_orders,
                    &mut best_score,
                    best_name,
                    &mut primary_budget,
                    profile.descent_passes,
                );
                budget = leftover_before + primary_budget;

                let mut secondary_budget = budget.saturating_sub(pair_reserve);
                let leftover_after = budget - secondary_budget;
                run_descent(
                    &mut rollouts,
                    &mut r_orders,
                    &mut r_score,
                    r_name,
                    &mut secondary_budget,
                    2,
                );
                budget = leftover_after + secondary_budget;

                if r_score > best_score {
                    best_score = r_score;
                    best_orders = r_orders;
                    best_name = r_name;
                }
            } else {
                let mut primary_budget = descent_total;
                let leftover = budget - primary_budget;
                run_descent(
                    &mut rollouts,
                    &mut best_orders,
                    &mut best_score,
                    best_name,
                    &mut primary_budget,
                    profile.descent_passes,
                );
                budget = leftover + primary_budget;
            }

            // Stage 2b: Bounded round-robin pair-swap polish (at most 12 joint 2-unit trials).
            // Cracks 2-unit local optima: simultaneous shared-target focus (attack/support hexes
            // only, never colliding moves to an empty tile) and overkill target splits.
            let order_target = |o: &Order| match *o {
                Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. } => {
                    Some(target)
                }
                _ => None,
            };
            let shared_focus_hex = |h: Hex| {
                arena_view.units.iter().any(|e| {
                    e.pos == h && e.owner != view.me && arena_view.at_war(view.me, e.owner)
                }) || arena_view.cities.iter().any(|c| {
                    c.pos == h && (c.owner == view.me || arena_view.at_war(view.me, c.owner))
                })
            };
            let max_pair_units = theater.units.len().min(8);
            let mut pair_trials = 0usize;
            const MAX_PAIR_TRIALS: usize = 12;

            // Round-robin by offset `gap` so distinct leading units each get joint trials before
            // the 12-trial cap is exhausted on the first pair of units.
            'pair_polish: for gap in 1..max_pair_units {
                for i in 0..(max_pair_units - gap) {
                    let j = i + gap;
                    if portfolios[i].len() <= 1
                        || portfolios[j].len() <= 1
                        || budget < screen_n
                        || pair_trials >= MAX_PAIR_TRIALS
                    {
                        continue;
                    }
                    let cur_ti = order_target(&best_orders[i]);
                    let cur_tj = order_target(&best_orders[j]);

                    // (a) Simultaneous shared-target focus on an enemy/city hex (never two
                    // units colliding on the same empty tile).
                    let mut joint_cand: Option<(Order, Order)> = None;
                    for oi in &portfolios[i] {
                        let Some(ti) = order_target(oi) else {
                            continue;
                        };
                        if !shared_focus_hex(ti) {
                            continue;
                        }
                        if let Some(oj) =
                            portfolios[j].iter().find(|oj| order_target(oj) == Some(ti))
                            && (*oi != best_orders[i] && *oj != best_orders[j])
                        {
                            joint_cand = Some((oi.clone(), oj.clone()));
                            break;
                        }
                    }

                    // (b) Overkill split: both units currently target the same hex; try splitting
                    // onto distinct non-colliding alternative targets simultaneously.
                    if joint_cand.is_none() && cur_ti.is_some() && cur_ti == cur_tj {
                        for oi in &portfolios[i] {
                            let ti = order_target(oi);
                            if *oi == best_orders[i] || ti == cur_ti {
                                continue;
                            }
                            if let Some(oj) = portfolios[j].iter().find(|oj| {
                                let tj = order_target(oj);
                                **oj != best_orders[j] && tj != cur_tj && tj != ti
                            }) {
                                joint_cand = Some((oi.clone(), oj.clone()));
                                break;
                            }
                        }
                    }

                    if let Some((oi, oj)) = joint_cand {
                        let mut trial = best_orders.clone();
                        trial[i] = oi;
                        trial[j] = oj;
                        pair_trials += 1;
                        let mut cand_modes = [0i64; 4];
                        let (sc, cm) = rollouts.eval_modes(
                            &trial,
                            &search_seeds,
                            screen_n,
                            &mut budget,
                            &mut cand_modes,
                        );
                        safe_tracker.record(sc, &cand_modes[..cm], &trial, best_name);
                        if sc > best_score {
                            best_score = sc;
                            best_orders = trial;
                        }
                        if pair_trials >= MAX_PAIR_TRIALS || budget < screen_n {
                            break 'pair_polish;
                        }
                    }
                }
            }
        }

        // Stage 3: Paired adoption gate (`jtd == 0` preserves the default 12-sample paired gate
        // for bit-identity; `jtd == 1|2` evaluates the 3 distinct Turn-1 opponent responses once;
        // `jtd >= 3` evaluates all deduplicated adversarial modes under risk-aware acceptance).
        // When `profile.deep` search wandered onto a high-variance line rejected by Stage 3,
        // fall back to the highest-scoring Stage-3-confirmable candidate found during search.
        let confirm_candidate = |rollouts: &mut Rollouts<'_>, cand: &[Order]| -> (bool, i64) {
            if profile.v2 {
                let modes = rollouts.active_modes.len().clamp(1, 4);
                let mut h_modes = [0i64; 4];
                let mut b_modes = [0i64; 4];
                for (i, &seed) in confirm_seeds.iter().take(modes).enumerate() {
                    h_modes[i] = rollouts.score(&hard_unit_orders, i, seed);
                    b_modes[i] = rollouts.score(cand, i, seed);
                }
                confirm_adoption_v2(&h_modes[..modes], &b_modes[..modes])
            } else if profile.deep {
                let modes = profile.foe_modes.clamp(1, 3);
                let mut h_modes = [0i64; 3];
                let mut b_modes = [0i64; 3];
                for (i, &seed) in confirm_seeds.iter().take(modes).enumerate() {
                    h_modes[i] = rollouts.score(&hard_unit_orders, i, seed);
                    b_modes[i] = rollouts.score(cand, i, seed);
                }
                confirm_adoption_deep_modes(&h_modes[..modes], &b_modes[..modes])
            } else {
                let mut diffs: [i64; CONFIRM_SAMPLES] = [0; CONFIRM_SAMPLES];
                for (i, &seed) in confirm_seeds.iter().enumerate() {
                    let s_hard = rollouts.score(&hard_unit_orders, i, seed);
                    let s_best = rollouts.score(cand, i, seed);
                    diffs[i] = s_best - s_hard;
                }
                confirm_adoption_base(&diffs)
            }
        };

        let (adopted, final_gain, best_score, best_orders, best_name) = safe_tracker.resolve(
            &hard_unit_orders,
            best_score,
            best_orders,
            best_name,
            |cand| confirm_candidate(&mut rollouts, cand),
        );

        if adopted {
            any_changed = true;
            for (uid, (new_arena_order, orig_arena_order)) in theater.units.iter().zip(
                best_orders[..theater.units.len()]
                    .iter()
                    .zip(&hard_unit_orders[..theater.units.len()]),
            ) {
                if theater_fixed.contains(uid) || new_arena_order == orig_arena_order {
                    continue;
                }
                let real_order = arena.order_out(new_arena_order);
                scripted.retain(|o| order_unit(o) != Some(*uid));
                scripted.push(real_order);
            }
            if has_air_slot
                && let Some(chosen_p) = decode_air_policy_slot(&best_orders[theater.units.len()])
                && let Some(air_os) = air_policy_orders.get(chosen_p)
            {
                let mut struck_here = BTreeSet::new();
                for o in air_os {
                    if let Order::AirStrike { plane, target } = *o {
                        scripted.retain(
                            |ex| !matches!(ex, Order::AirStrike { plane: p, .. } if *p == plane),
                        );
                        scripted.push(Order::AirStrike {
                            plane,
                            target: arena.to_real(target),
                        });
                        struck_here.insert(plane);
                        used_planes.insert(plane);
                    }
                }
                for &pid in &own_theater_planes {
                    if struck_here.contains(&pid) {
                        continue;
                    }
                    let is_guard_plane = arena
                        .state
                        .aircraft
                        .iter()
                        .find(|a| a.id == pid)
                        .is_some_and(|a| crate::air::front::is_guard(a.kind));
                    if chosen_p != 0 || is_guard_plane {
                        used_planes.insert(pid);
                        scripted.retain(
                            |ex| !matches!(ex, Order::AirStrike { plane: p, .. } if *p == pid),
                        );
                        held_planes.insert(pid);
                    }
                }
            } else if !single_scripted_air.is_empty() {
                for o in &single_scripted_air {
                    if let Order::AirStrike { plane, target } = *o {
                        scripted.retain(
                            |ex| !matches!(ex, Order::AirStrike { plane: p, .. } if *p == plane),
                        );
                        scripted.push(Order::AirStrike {
                            plane,
                            target: arena.to_real(target),
                        });
                        used_planes.insert(plane);
                    }
                }
            }
        }

        let kind_tag = match theater.kind {
            TheaterKind::Defend => "defend",
            TheaterKind::Attack => "attack",
            TheaterKind::Field => "field",
        };
        summary_options.push(SearchOption {
            kind: PlanKind::Economy,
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
        horizon: profile.horizon,
    };
    (scripted, Some(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::Faction;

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
        let theaters = find_theaters(&v, TacticsProfile::from_depth(0), &BTreeSet::new());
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
        let (o1, e1) = choose(
            &brain,
            &cfg,
            &v,
            idle.clone(),
            &crate::OperationAllocation::default(),
        );
        let (o2, e2) = choose(
            &brain,
            &cfg,
            &v,
            idle,
            &crate::OperationAllocation::default(),
        );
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

    /// The arena turns a closed neutral empire's land into open Ocean, so a Forest there blocks
    /// nothing in the arena's forecast. The real game refuses that shot, and `shot_ok` must too.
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
        // ME and ENEMY are at War; PlayerId(3) is a genuinely closed neutral (at Peace, no OB),
        // so Arena::from_view still turns PlayerId(3)'s Forest into Ocean.
        v.diplomacy.legacy = false;
        let (t_me, t_enemy) = (v.team_of(ME), v.team_of(ENEMY));
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: t_me,
                b: t_enemy,
                state: legatum_core::diplomacy::RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 0,
                security: None,
                war_id: None,
                declarers: vec![],
            });
        let archer = UnitId(1);
        assert!(forecast_attack_mode_quiet(&v, archer, city, AttackMode::Ranged).is_none());

        let theater = find_theaters(&v, TacticsProfile::from_depth(0), &BTreeSet::new())
            .into_iter()
            .find(|t| t.units.contains(&archer))
            .expect("the archer is in a theater");
        let arena = Arena::from_view(&v, &theater, 1, ARENA_WINDOW);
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
        let (out, ev) = choose(
            &brain,
            &cfg,
            &v,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert_eq!(out, scripted);
        assert!(ev.is_none());
    }

    #[test]
    fn returns_scripted_orders_unchanged_when_stage3_confirmation_rejects() {
        // Hard's orders already capture the 25-HP city and focus-fire the lone defender;
        // no alternative clears Stage 3 confirmation, so scripted orders stand.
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
        let (out, ev) = choose(
            &brain,
            &cfg,
            &v,
            already_strong.clone(),
            &crate::OperationAllocation::default(),
        );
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
        use legatum_core::{GameSetup, view::player_view};
        use std::sync::Arc;

        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let mut setup = GameSetup::all_ai(123);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (24, 16, true, false);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        setup.players[0].difficulty = AiDifficulty::Hard;
        setup.players[1].faction = Faction::Sparta;
        setup.players[1].difficulty = AiDifficulty::Hard;
        let mut state_clean = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        state_clean.turn = 20;

        for (id, owner, kind, pos) in [
            (UnitId(1), p0, UnitKind::Archer, Hex::new(5, 6)),
            (UnitId(2), p0, UnitKind::Spearman, Hex::new(6, 6)),
            (UnitId(10), p1, UnitKind::Spearman, Hex::new(7, 6)),
        ] {
            let u = determinize::fresh_unit(&state_clean, id, owner, kind, pos);
            state_clean.units.insert(u.id, u);
        }
        state_clean.next_unit_id = 11;
        legatum_core::visibility::update_explored(&mut state_clean);

        // 1) Hidden enemy Knight in deep fog must not alter Layer 2 orders or arena scores.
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

        let (view_clean, view_added) =
            (player_view(&state_clean, p0), player_view(&state_added, p0));
        assert!(!view_added.units.iter().any(|u| u.id == UnitId(99)));

        let hard_jt = ScriptedBrain::with_difficulty(Faction::India, 99, p0, AiDifficulty::Hard);
        let cfg_jt = SearchConfig::experimental_tactics();
        let scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let (jt_o1, jt_e1) = choose(
            &hard_jt,
            &cfg_jt,
            &view_clean,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        let (jt_o2, jt_e2) = choose(
            &hard_jt,
            &cfg_jt,
            &view_added,
            scripted,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(jt_o1, jt_o2, "hidden enemy unit must not alter jt orders");
        assert_eq!(
            jt_e1.as_ref().map(|e| &e.options),
            jt_e2.as_ref().map(|e| &e.options),
            "hidden enemy unit must not alter jt arena evaluation"
        );

        // 2) Repositioning hidden Knight in fog must not alter full-stack orders or log.
        let mut state_moved = state_added.clone();
        state_moved.units.get_mut(&UnitId(99)).unwrap().pos = Hex::new(11, 6);
        let view_moved = player_view(&state_moved, p0);
        assert!(!view_moved.units.iter().any(|u| u.id == UnitId(99)));

        let run = |state, view| {
            let mut b = super::super::SearchBrain::new(
                ScriptedBrain::with_difficulty(Faction::India, 99, p0, AiDifficulty::Hard),
                SearchConfig::experimental_full(),
            );
            b.observe_true_state(Arc::new(state));
            (b.plan(view), b.log)
        };
        let (orders_a, log_a) = run(state_added, &view_added);
        let (orders_b, log_b) = run(state_moved, &view_moved);
        assert_eq!(
            orders_a, orders_b,
            "hidden true-state unit position must not alter orders"
        );
        assert_eq!(
            log_a, log_b,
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
        };
        assert_eq!(sym.effective_cost(100, 2), 100);
    }

    #[test]
    fn roman_fixed_upgrade_and_found_city_orders_survive_joint_tactics_in_combat_theater() {
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Rome)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(10, 6), 4)
            .unit(1, ME, UnitKind::Archer, off(6, 6))
            .unit(2, ME, UnitKind::Spearman, off(7, 6))
            .unit(3, ME, UnitKind::Archer, off(6, 7))
            .unit(4, ENEMY, UnitKind::Spearman, off(8, 6))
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
        let brain = ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Hard);
        let cfg = SearchConfig::experimental_full();
        let (out, _ev) = choose(
            &brain,
            &cfg,
            &v,
            scripted,
            &crate::OperationAllocation::default(),
        );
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
        let mut v = ViewBuilder::new(22, 14)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 6), 3)
            .city(2, ENEMY, off(10, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(7, 6))
            .unit(2, ME, UnitKind::Archer, off(6, 7))
            .unit(3, ENEMY, UnitKind::Spearman, off(8, 6))
            .build();
        v.units[0].level = 1;
        v.units[2].hp = 35;

        let site = off(5, 6);
        let march_order = Order::MoveUnit {
            unit: UnitId(1),
            to: site,
        };
        let scripted = vec![march_order.clone(), Order::SkipUnit { unit: UnitId(2) }];
        let mut brain = ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Hard);
        brain.campaigns.rome_found_sites.insert(UnitId(1), site);
        brain.rome_founders_now.insert(UnitId(1));
        let cfg = SearchConfig::experimental_full();

        // At <= 3 cities, the committed founder's MoveUnit march to its remembered site must
        // survive joint_tactics.
        let (out_early, _) = choose(
            &brain,
            &cfg,
            &v,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert!(
            out_early.contains(&march_order),
            "Roman founder march at <= 3 cities must survive joint_tactics: {out_early:?}"
        );

        // At <= 3 cities, a MoveUnit to a *different* tile is NOT a founding march and remains
        // reassignable even when `rome_founders_now` is set.
        let other_move = Order::MoveUnit {
            unit: UnitId(1),
            to: off(6, 6),
        };
        let scripted_other = vec![other_move.clone(), Order::SkipUnit { unit: UnitId(2) }];
        let (out_other, _) = choose(
            &brain,
            &cfg,
            &v,
            scripted_other,
            &crate::OperationAllocation::default(),
        );
        assert!(
            !out_other.contains(&other_move),
            "MoveUnit to a non-founding tile must remain reassignable even at <= 3 cities: {out_other:?}"
        );

        // At <= 3 cities, matching stale coordinates in `rome_found_sites` WITHOUT a current-turn
        // `rome_founders_now` assignment (e.g. a wounded veteran skipped by founding whose old
        // target hex is now an attack/move destination) must remain reassignable.
        brain.rome_founders_now.clear();
        let (out_stale, _) = choose(
            &brain,
            &cfg,
            &v,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert!(
            !out_stale.contains(&march_order),
            "Matching stale coordinates without current-turn rome_founders_now must remain reassignable: {out_stale:?}"
        );
        brain.rome_founders_now.insert(UnitId(1));

        // At 4 cities, the founder is not fixed and joint_tactics may divert it into the kill.
        let mut v4 = ViewBuilder::new(22, 14)
            .faction(Faction::Rome)
            .city(1, ME, off(2, 2), 3)
            .city(3, ME, off(2, 6), 3)
            .city(4, ME, off(2, 10), 3)
            .city(5, ME, off(16, 2), 3)
            .city(2, ENEMY, off(10, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(7, 6))
            .unit(2, ME, UnitKind::Archer, off(6, 7))
            .unit(3, ENEMY, UnitKind::Spearman, off(8, 6))
            .build();
        v4.units[0].level = 1;
        v4.units[2].hp = 35;
        let (out_late, _) = choose(
            &brain,
            &cfg,
            &v4,
            scripted,
            &crate::OperationAllocation::default(),
        );
        assert!(
            !out_late.contains(&march_order),
            "At 4+ cities, joint_tactics should remain free to divert the veteran into a favorable kill: {out_late:?}"
        );
    }

    #[test]
    fn unit_portfolio_uses_unit_step_cost_for_inca_and_ordinary_factions() {
        let (start, mid, hills, city) = (
            Hex::new(5, 6),
            Hex::new(6, 6),
            Hex::new(7, 6),
            Hex::new(8, 6),
        );
        let advance = |faction: Faction| {
            let mut v = ViewBuilder::new(20, 14)
                .faction(faction)
                .city(2, ENEMY, city, 3)
                .unit(1, ME, UnitKind::Spearman, start)
                .terrain(hills, Terrain::Hills)
                .build();
            v.diplomacy.legacy = true;
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city,
                city: Some(CityId(2)),
                enemy: ENEMY,
                units: vec![UnitId(1)],
            };
            let arena = Arena::from_view(&v, &theater, 1, ARENA_WINDOW);
            let av = legatum_core::player_view(&arena.state, ME);
            let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
            let skip = Order::SkipUnit { unit: UnitId(1) };
            unit_portfolio(
                &arena,
                &av,
                &v,
                UnitId(1),
                &theater,
                &skip,
                false,
                pres,
                TacticsProfile::from_depth(0),
                &BTreeSet::new(),
            )
            .into_iter()
            .map(|o| arena.order_out(&o))
            .collect::<Vec<_>>()
        };
        let inca = advance(Faction::Inca);
        assert!(
            inca.contains(&Order::MoveUnit {
                unit: UnitId(1),
                to: hills
            }),
            "Inca: {inca:?}"
        );
        let ger = advance(Faction::Germany);
        assert!(
            ger.contains(&Order::MoveUnit {
                unit: UnitId(1),
                to: mid
            }),
            "Germany: {ger:?}"
        );
        assert!(
            !ger.contains(&Order::MoveUnit {
                unit: UnitId(1),
                to: hills
            }),
            "Germany: {ger:?}"
        );
    }

    #[test]
    fn stage2_continues_past_pinned_garrison_to_improve_later_units() {
        let (city, foe_pos) = (Hex::new(6, 6), Hex::new(7, 6));
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city)
            .unit(2, ME, UnitKind::Spearman, Hex::new(5, 6))
            .unit(3, ME, UnitKind::Horseman, Hex::new(5, 7))
            .unit(10, ENEMY, UnitKind::Archer, foe_pos)
            .build();
        v.diplomacy.legacy = true;
        let brain = ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard);
        let cfg = SearchConfig::experimental_tactics();
        let scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
        ];
        let (out, _) = choose(
            &brain,
            &cfg,
            &v,
            scripted,
            &crate::OperationAllocation::default(),
        );
        assert!(
            out.contains(&Order::MoveUnit {
                unit: UnitId(3),
                to: foe_pos
            }),
            "expected Stage 2 to continue past pinned garrison and engage: {out:?}"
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
        let base_profile = TacticsProfile::from_depth(0);
        // Compare with equal timing (decided_turn = None) so the delta comes purely from sack scoring.
        let no_peace = BTreeSet::new();
        let chip_score = score_arena(
            &start,
            &chipped,
            me,
            &theater,
            center,
            None,
            None,
            pres,
            base_profile,
            &no_peace,
        );
        let sack_score = score_arena(
            &start,
            &sacked,
            me,
            &theater,
            center,
            None,
            None,
            pres,
            base_profile,
            &no_peace,
        );
        assert!(
            sack_score >= chip_score + 400,
            "Celtic non-capital sack ({sack_score}) must score far above chip damage ({chip_score})"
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
            &cap_start,
            &cap_kept,
            me,
            &theater,
            center,
            None,
            None,
            pres,
            base_profile,
            &no_peace,
        );
        assert!(
            cap_score > sack_score,
            "Keeping a captured original capital ({cap_score}) must score higher than sacking a non-capital ({sack_score})"
        );
    }

    #[test]
    fn search_config_jtd_parses_and_labels_cleanly_while_default_is_zero() {
        let full = SearchConfig::experimental_full();
        assert_eq!(full.joint_tactics_depth, 0);
        assert_eq!(full.label(), "k0h20d4-jt-vf-wp");

        let d0_budget = SearchConfig::parse("k=0,jt,jtb=500").unwrap();
        assert_eq!(d0_budget.joint_tactics_depth, 0);
        assert_eq!(d0_budget.label(), "k0h20d4-jt500");

        let d1 = SearchConfig::parse("k=0,jt,jtd=1,vf,wp").unwrap();
        assert_eq!(d1.joint_tactics_depth, 1);
        assert_eq!(d1.label(), "k0h20d4-jtd1-vf-wp");

        let d2 = SearchConfig::parse("k=0,jt,jtd=2,jtb=500").unwrap();
        assert_eq!(d2.joint_tactics_depth, 2);
        assert_eq!(d2.joint_tactics_budget, 500);
        assert_eq!(d2.label(), "k0h20d4-jtd2-jtb500");

        let d3 = SearchConfig::parse("k=0,jt,jtd=3,vf,wp").unwrap();
        assert_eq!(d3.joint_tactics_depth, 3);
        assert_eq!(d3.label(), "k0h20d4-jtd3-vf-wp");

        // Clamped to 3 max.
        let clamped = SearchConfig::parse("k=0,jt,jtd=9").unwrap();
        assert_eq!(clamped.joint_tactics_depth, 3);

        // `jtd >= 1` without `jt` must be rejected instead of silently doing nothing.
        assert!(SearchConfig::parse("k=0,jtd=1").is_err());
        assert!(SearchConfig::parse("k=0,jtd=2,vf,wp").is_err());
        assert!(SearchConfig::parse("k=0,jtd=3,vf,wp").is_err());
        assert!(SearchConfig::parse("k=0,jtd=0").is_ok());
    }

    #[test]
    fn score_arena_deep_rewards_walls_breach_on_intact_and_predamaged_walls_and_penalizes_own_loss()
    {
        use legatum_core::rules::battle::destroy_walls;

        let setup = legatum_core::GameSetup::standard(
            1,
            [
                legatum_core::Faction::Mongols,
                legatum_core::Faction::Athens,
            ],
        );
        let base = legatum_core::new_game(&setup);
        let me = PlayerId(0);
        let own_cid = base
            .cities
            .values()
            .find(|c| c.owner == me)
            .expect("own city")
            .id;
        let foe_cid = base
            .cities
            .values()
            .find(|c| c.owner == PlayerId(1))
            .expect("enemy city")
            .id;
        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
        let deep = TacticsProfile::from_depth(1);

        // 1) Attack theater: intact (walls_damage == 0) and pre-damaged (walls_damage == 90).
        // Breaching via `destroy_walls` (which resets `walls_damage` to 0) must strictly outscore
        // leaving walls standing at 1 HP in both cases.
        for start_damage in [0, 90] {
            let mut start = base.clone();
            let c = start.cities.get_mut(&foe_cid).unwrap();
            c.buildings.insert(legatum_core::BuildingKind::Walls);
            c.walls_level = 1;
            c.walls_damage = start_damage;
            let max_w = c.walls_max_hp();
            assert_eq!(c.walls_hp(), max_w - start_damage);

            let mut one_hp_left = start.clone();
            one_hp_left.cities.get_mut(&foe_cid).unwrap().walls_damage = max_w - 1;
            assert_eq!(one_hp_left.cities[&foe_cid].walls_hp(), 1);

            let mut breached = start.clone();
            destroy_walls(breached.cities.get_mut(&foe_cid).unwrap());
            assert_eq!(breached.cities[&foe_cid].walls_damage, 0);
            assert_eq!(breached.cities[&foe_cid].walls_hp(), 0);

            let center = start.cities[&foe_cid].pos;
            let theater = Theater {
                kind: TheaterKind::Attack,
                center,
                city: Some(foe_cid),
                enemy: PlayerId(1),
                units: Vec::new(),
            };
            let no_peace = BTreeSet::new();
            let s_one_hp = score_arena(
                &start,
                &one_hp_left,
                me,
                &theater,
                center,
                None,
                None,
                pres,
                deep,
                &no_peace,
            );
            let s_breach = score_arena(
                &start, &breached, me, &theater, center, None, None, pres, deep, &no_peace,
            );
            assert!(
                s_breach > s_one_hp,
                "Attack breach (start_damage={start_damage}) score {s_breach} must exceed 1-HP-left score {s_one_hp}"
            );
        }

        // 2) Defend theater: pre-damaged own walls (walls_damage == 90).
        // Losing walls via `destroy_walls` must score strictly worse than keeping them at 1 HP,
        // and never turn into a positive reward.
        let mut start = base.clone();
        let own = start.cities.get_mut(&own_cid).unwrap();
        own.buildings.insert(legatum_core::BuildingKind::Walls);
        own.walls_level = 1;
        own.walls_damage = 90;
        let max_w = own.walls_max_hp();

        let mut kept_one_hp = start.clone();
        kept_one_hp.cities.get_mut(&own_cid).unwrap().walls_damage = max_w - 1;
        assert_eq!(kept_one_hp.cities[&own_cid].walls_hp(), 1);

        let mut lost_walls = start.clone();
        destroy_walls(lost_walls.cities.get_mut(&own_cid).unwrap());
        assert_eq!(lost_walls.cities[&own_cid].walls_hp(), 0);

        let center = start.cities[&own_cid].pos;
        let defend = Theater {
            kind: TheaterKind::Defend,
            center,
            city: Some(own_cid),
            enemy: PlayerId(1),
            units: Vec::new(),
        };
        let no_peace = BTreeSet::new();
        let s_unchanged = score_arena(
            &start, &start, me, &defend, center, None, None, pres, deep, &no_peace,
        );
        let s_one_hp = score_arena(
            &start,
            &kept_one_hp,
            me,
            &defend,
            center,
            None,
            None,
            pres,
            deep,
            &no_peace,
        );
        let s_lost = score_arena(
            &start,
            &lost_walls,
            me,
            &defend,
            center,
            None,
            None,
            pres,
            deep,
            &no_peace,
        );
        assert!(
            s_lost < s_one_hp && s_one_hp < s_unchanged,
            "Defend pre-damaged walls: lost ({s_lost}) must be < 1-HP ({s_one_hp}) < unchanged ({s_unchanged})"
        );
    }

    #[test]
    fn fast_tactical_orders_deep_prevents_suicidal_coordinated_press_into_high_defense_city() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{BuildingKind, GameSetup};

        let mut setup = GameSetup::standard(55, [Faction::India, Faction::Sparta]);
        setup.legacy_all_war = true;
        let mut base = legatum_core::new_game(&setup);
        base.units.clear();
        // Give defender Industrial techs so city defense strength is massive (~65+).
        for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 5) {
            base.player_mut(PlayerId(1)).techs.insert(t.id);
        }
        let cid = base
            .cities
            .values()
            .find(|c| c.owner == PlayerId(1))
            .expect("enemy city")
            .id;
        let cpos = base.cities[&cid].pos;
        // Ensure at least two adjacent land tiles around the enemy city.
        let adj: Vec<Hex> = cpos
            .neighbors()
            .into_iter()
            .filter(|h| base.map.get(*h).is_some())
            .take(2)
            .collect();
        for &h in &adj {
            base.map.get_mut(h).unwrap().terrain = Terrain::Plains;
        }
        {
            let city = base.cities.get_mut(&cid).unwrap();
            city.population = 8;
            city.hp = data::CITY_HP;
            city.buildings.insert(BuildingKind::Walls);
            city.walls_level = 2;
            city.walls_damage = 0;
        }

        // Case A: Two 60-HP Ancient Spearmen must NOT suicide into a massive-strength city.
        let mut two_spears = base.clone();
        let u1 = spawn_unit(&mut two_spears, ME, UnitKind::Spearman, adj[0]);
        let u2 = spawn_unit(&mut two_spears, ME, UnitKind::Spearman, adj[1]);
        two_spears.units.get_mut(&u1).unwrap().hp = 60;
        two_spears.units.get_mut(&u2).unwrap().hp = 60;
        let orders_a = fast_tactical_orders_state_deep(&two_spears, ME, Some(cid), false);
        assert!(
            !orders_a
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { to, .. } if *to == cpos)),
            "two 60-HP Spearmen must not suicide into a massive-strength city: {orders_a:?}"
        );

        // Case B: A single 50-HP Spearman must NOT suicide into a high-defense 130-HP city.
        let mut solo = base;
        {
            let city = solo.cities.get_mut(&cid).unwrap();
            city.buildings.clear();
            city.walls_level = 0;
            city.hp = 130;
        }
        let u3 = spawn_unit(&mut solo, ME, UnitKind::Spearman, adj[0]);
        solo.units.get_mut(&u3).unwrap().hp = 50;
        let orders_b = fast_tactical_orders_state_deep(&solo, ME, Some(cid), false);
        assert!(
            !orders_b
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { to, .. } if *to == cpos)),
            "single 50-HP Spearman must not suicide into a high-defense 130-HP city: {orders_b:?}"
        );
    }

    #[test]
    fn all_in_storm_keeps_near_certain_death_guard_even_on_one_turn_capture() {
        // Low-HP city (20 HP) capturable in one turn by a healthy Knight, with a doomed
        // 40-HP Ancient Spearman next to a high-defense city whose forecast has loss_chance >= 85.
        let city = off(8, 6);
        let mut v = ViewBuilder::new(18, 12)
            .faction(Faction::India)
            .city(9, ENEMY, city, 8)
            .unit(1, ME, UnitKind::Tank, off(7, 6))
            .unit(2, ME, UnitKind::Spearman, off(8, 5))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = 20;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 0;
        v.units[1].hp = 40;
        // Make defender Industrial-era in view so Spearman vs city has fatal counterattack.
        v.players[1].era = 5;
        let theater = Theater {
            kind: TheaterKind::Attack,
            center: city,
            city: Some(CityId(9)),
            enemy: ENEMY,
            units: vec![UnitId(1), UnitId(2)],
        };
        let mut arena = Arena::from_view(&v, &theater, 1, 6);
        for &t in &[
            TechId::BronzeWorking,
            TechId::IronWorking,
            TechId::Feudalism,
            TechId::Gunpowder,
            TechId::Industrialization,
        ] {
            arena.state.player_mut(ENEMY).techs.insert(t);
        }
        let public = legatum_core::tactical_public_view(&arena.state);
        let av = legatum_core::tactical_view(&arena.state, ME, &public);
        let c_arena = arena.to_arena(city).unwrap();
        let spear_forecast =
            forecast_attack_mode_quiet(&av, UnitId(2), c_arena, AttackMode::Melee).unwrap();
        assert!(
            spear_forecast.loss_chance >= 85,
            "test setup expects Spearman to face >=85% loss_chance, got {}",
            spear_forecast.loss_chance
        );

        let hard_orders = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let restarts = squad_restarts(
            &arena,
            &av,
            &v,
            &theater,
            &hard_orders,
            &BTreeSet::new(),
            &BTreeSet::new(),
            TacticsProfile::from_depth(1),
            &BTreeSet::new(),
        );
        let (_, all_in) = restarts
            .iter()
            .find(|(name, _)| *name == "all_in_storm")
            .expect("all_in_storm restart exists");
        assert_eq!(
            all_in[0],
            Order::MoveUnit {
                unit: UnitId(1),
                to: c_arena
            },
            "healthy Tank storms the capturable city"
        );
        assert_ne!(
            all_in[1],
            Order::MoveUnit {
                unit: UnitId(2),
                to: c_arena
            },
            "unit with loss_chance >= 85 must not lose its guard on one-turn capture: {all_in:?}"
        );
    }

    #[test]
    fn confirm_adoption_deep_evaluates_distinct_foe_modes_with_worst_case_bounds() {
        // Collapses by -210 against counter_focus (mode 2) despite +300 on modes 0 and 1:
        // default 12-sample gate passes, but deep distinct-mode worst-case guard rejects it.
        let collapse_12: [i64; CONFIRM_SAMPLES] = [
            300, 300, -210, 300, 300, -210, 300, 300, -210, 300, 300, -210,
        ];
        assert!(
            !confirm_adoption_deep(&[300, 300, -210]).0,
            "deep mode must reject candidate collapsing by -210 on one foe mode"
        );
        assert!(
            confirm_adoption_base(&collapse_12).0,
            "depth 0 preserves default Stage 3 behavior unchanged"
        );

        // Fragile small gain (+25 mean) with -55 downside on one foe mode: rejected in deep mode.
        assert!(
            !confirm_adoption_deep(&[70, 60, -55]).0,
            "deep mode must reject fragile gain whose worst foe mode drops below -mean_d"
        );

        // Single-mode spike with majority regression ([+120, -15, -15]):
        // repeating 4x inflates the 12-sample t-test (t ~= 1.56) into a pass, whereas deep mode
        // evaluates the 3 distinct responses directly and rejects majority-regressing spikes.
        let majority_loss_12: [i64; CONFIRM_SAMPLES] =
            [120, -15, -15, 120, -15, -15, 120, -15, -15, 120, -15, -15];
        assert!(
            confirm_adoption_base(&majority_loss_12).0,
            "default 12-sample t-test passes [+120, -15, -15] repeated 4x via sample inflation"
        );
        assert!(
            !confirm_adoption_deep(&[120, -15, -15]).0,
            "deep mode must reject single-mode spike that regresses against 2 of 3 foe modes"
        );

        // Weakly dominant gain ([+90, 0, 0]): accepted explicitly by the deterministic multi-mode
        // rule (mean=30 >= MIN_GAIN, worst=0, 0 regressing modes) without 4x replay inflation,
        // and invariant to mode ordering.
        let (ok_dom, mean_dom) = confirm_adoption_deep(&[90, 0, 0]);
        assert!(
            ok_dom && mean_dom == 30,
            "weakly dominant gain should adopt under deterministic multi-mode rule: ok={ok_dom}, mean={mean_dom}"
        );

        // Two-mode gain with neutral 3rd mode ([+60, +60, 0], mean=40, worst=0): passes.
        let (ok2, mean2) = confirm_adoption_deep(&[60, 60, 0]);
        assert!(
            ok2 && mean2 == 40,
            "two-mode gain should adopt: ok={ok2}, mean={mean2}"
        );

        // Strong gain with mild bounded variance (-40 on mode 2 vs +300 on modes 0 and 1): passes.
        let (ok, mean) = confirm_adoption_deep(&[300, 300, -40]);
        assert!(
            ok && mean == 186,
            "solid gain should adopt: ok={ok}, mean={mean}"
        );
    }

    #[test]
    fn deep_counter_focus_and_continuation_ignore_teammates_and_target_hostile_seat() {
        use legatum_core::{GameSetup, TeamId, view::player_view};

        let (seat_a, seat_b, seat_c) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let mut setup = GameSetup::all_ai(31);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (20, 14, true, false);
        setup.players.truncate(3);
        setup.players[0].faction = Faction::India;
        setup.players[0].team = TeamId(0);
        setup.players[1].faction = Faction::Sparta;
        setup.players[1].team = TeamId(1);
        setup.players[2].faction = Faction::Athens;
        setup.players[2].team = TeamId(1);

        let mut state = blank_game(&setup, Map::new(20, 14, Terrain::Plains));
        state.turn = 20;
        let a_pos = off(7, 6);
        let b_archer_pos = off(9, 6);
        let c_siege_pos = off(10, 6);
        // Give A a healthy Spearman + second unit so a Field theater forms, B an Archer with
        // clear shots at both C's 40-HP siege-upgraded Crossbowman and A's 100-HP Spearman.
        let mut a1 = determinize::fresh_unit(&state, UnitId(1), seat_a, UnitKind::Spearman, a_pos);
        a1.hp = 100;
        let a2 = determinize::fresh_unit(&state, UnitId(2), seat_a, UnitKind::Archer, off(6, 6));
        let b_archer =
            determinize::fresh_unit(&state, UnitId(10), seat_b, UnitKind::Archer, b_archer_pos);
        let mut c_siege = determinize::fresh_unit(
            &state,
            UnitId(20),
            seat_c,
            UnitKind::Crossbowman,
            c_siege_pos,
        );
        c_siege.hp = 40;
        c_siege.siege = true;
        for u in [a1, a2, b_archer, c_siege] {
            state.units.insert(u.id, u);
        }
        state.next_unit_id = 21;
        legatum_core::visibility::update_explored(&mut state);

        let view_a = player_view(&state, seat_a);
        let deep = TacticsProfile::from_depth(1);
        let theater = find_theaters(&view_a, deep, &BTreeSet::new())
            .into_iter()
            .next()
            .expect("active field theater");
        let arena = Arena::from_view(&view_a, &theater, 7, deep.arena_window);
        assert!(arena.state.player(seat_b).alive && arena.state.player(seat_c).alive);
        assert_eq!(arena.state.team_of(seat_b), arena.state.team_of(seat_c));
        assert!(!arena.state.at_war(seat_b, seat_c));
        assert!(arena.state.at_war(seat_b, seat_a));

        let a_arena = arena.to_arena(a_pos).unwrap();
        let c_arena = arena.to_arena(c_siege_pos).unwrap();
        let public = legatum_core::tactical_public_view(&arena.state);
        let foes = precompute_foes(&arena.state, &public, seat_a, &theater, 7, deep);
        let cf_b = &foes.counter_focus[&seat_b];
        assert!(
            cf_b.contains(&Order::RangedAttack {
                unit: UnitId(10),
                target: a_arena,
            }),
            "B's counter_focus must shoot hostile A ({a_arena:?}), not teammate C ({c_arena:?}): {cf_b:?}"
        );
        assert!(
            !cf_b.iter().any(|o| matches!(
                o,
                Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. }
                    if *target == c_arena
            )),
            "B's counter_focus must never target teammate C: {cf_b:?}"
        );

        let cont_b = fast_tactical_orders_state_deep(&arena.state, seat_b, None, false);
        assert!(
            cont_b.contains(&Order::RangedAttack {
                unit: UnitId(10),
                target: a_arena,
            }),
            "B's deep continuation must shoot hostile A ({a_arena:?}), not teammate C ({c_arena:?}): {cont_b:?}"
        );
        assert!(
            !cont_b.iter().any(|o| matches!(
                o,
                Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. }
                    if *target == c_arena
            )),
            "B's deep continuation must never target teammate C: {cont_b:?}"
        );
    }

    #[test]
    fn fast_tactical_orders_deep_excludes_city_tile_garrison_from_target_foe() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{BuildingKind, GameSetup};

        let mut setup = GameSetup::standard(56, [Faction::India, Faction::Sparta]);
        setup.legacy_all_war = true;
        let mut state = legatum_core::new_game(&setup);
        state.units.clear();
        // Industrial-era defender with Walls -> ~43+ city defense strength.
        for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 5) {
            state.player_mut(PlayerId(1)).techs.insert(t.id);
        }
        let cid = state
            .cities
            .values()
            .find(|c| c.owner == PlayerId(1))
            .expect("enemy city")
            .id;
        let cpos = state.cities[&cid].pos;
        let adj = cpos
            .neighbors()
            .into_iter()
            .find(|h| state.map.get(*h).is_some())
            .expect("adjacent hex");
        state.map.get_mut(adj).unwrap().terrain = Terrain::Plains;
        {
            let city = state.cities.get_mut(&cid).unwrap();
            city.population = 8;
            city.hp = data::CITY_HP;
            city.buildings.insert(BuildingKind::Walls);
            city.walls_level = 2;
            city.walls_damage = 0;
        }
        let city_def = legatum_core::combat::city_defense_vs_total(
            state.setup.rule_experiments,
            state.player(PlayerId(1)).faction,
            state.cities[&cid].population,
            state.cities[&cid].wall_tier(),
            0,
            state.cities[&cid].hp,
            legatum_core::eras::era_of(&state, PlayerId(1)),
        );
        assert!(
            city_def >= 40,
            "expected high-defense walled city (>=40), got {city_def}"
        );

        let spear = spawn_unit(&mut state, ME, UnitKind::Spearman, adj);
        state.units.get_mut(&spear).unwrap().hp = 60;
        let garrison = spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, cpos);
        state.units.get_mut(&garrison).unwrap().hp = 30;

        for (target, focus_threats) in [(Some(cid), false), (Some(cid), true), (None, true)] {
            let orders = fast_tactical_orders_state_deep(&state, ME, target, focus_threats);
            assert!(
                !orders
                    .iter()
                    .any(|o| matches!(o, Order::MoveUnit { to, .. } if *to == cpos)),
                "60-HP Spearman must not suicide into strength-{city_def} walled city holding 30-HP garrison (target={target:?}, focus_threats={focus_threats}): {orders:?}"
            );
        }
    }

    #[test]
    fn score_arena_deep_capture_strictly_outscores_non_capture_damage_without_vf() {
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::battle::destroy_walls;
        use legatum_core::{BuildingKind, GameSetup};

        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
        let deep = TacticsProfile::from_depth(1);

        // Verify across both (pop-1 300-HP walled city, pop-3 500-HP walled city) and
        // normal capture vs Celtic non-capital sack, with `value_ctx = None` (`vf` off) and
        // `decided_turn = None` (worst case: zero early-turn bonus).
        for (faction, pop, walls_level, expected_eff_hp) in [
            (Faction::Mongols, 1, 1u8, 300),
            (Faction::Celts, 1, 1u8, 300),
            (Faction::Mongols, 1, 5u8, 500),
            (Faction::Mongols, 3, 5u8, 500),
            (Faction::Celts, 3, 5u8, 500),
            (Faction::Mongols, 3, 9u8, 700),
        ] {
            let mut setup = GameSetup::standard(11, [faction, Faction::Athens]);
            setup.legacy_all_war = true;
            let mut start = legatum_core::new_game(&setup);
            start.units.clear();
            let me = PlayerId(0);
            let foe_cid = start
                .cities
                .values()
                .find(|c| c.owner == PlayerId(1))
                .expect("enemy city")
                .id;
            let center = start.cities[&foe_cid].pos;
            {
                let c = start.cities.get_mut(&foe_cid).unwrap();
                c.population = pop;
                c.original_capital = false;
                c.hp = data::CITY_HP;
                c.buildings.insert(BuildingKind::Walls);
                c.walls_level = walls_level;
                c.walls_damage = 0;
                assert_eq!(c.hp + c.walls_hp(), expected_eff_hp);
            }
            let adj_hexes: Vec<Hex> = center
                .neighbors()
                .into_iter()
                .filter(|h| start.map.get(*h).is_some())
                .take(3)
                .collect();
            for adj in adj_hexes {
                start.map.get_mut(adj).unwrap().terrain = Terrain::Plains;
                spawn_unit(&mut start, me, UnitKind::Knight, adj);
            }

            let mut uncaptured = start.clone();
            {
                let c = uncaptured.cities.get_mut(&foe_cid).unwrap();
                destroy_walls(c);
                c.hp = 1;
            }
            let mut captured = start.clone();
            if faction == Faction::Celts {
                captured.cities.remove(&foe_cid);
            } else {
                let c = captured.cities.get_mut(&foe_cid).unwrap();
                destroy_walls(c);
                c.owner = me;
            }

            let theater = Theater {
                kind: TheaterKind::Attack,
                center,
                city: Some(foe_cid),
                enemy: PlayerId(1),
                units: Vec::new(),
            };
            let no_peace = BTreeSet::new();
            let s_uncap = score_arena(
                &start,
                &uncaptured,
                me,
                &theater,
                center,
                None,
                None,
                pres,
                deep,
                &no_peace,
            );
            let s_cap = score_arena(
                &start, &captured, me, &theater, center, None, None, pres, deep, &no_peace,
            );
            assert!(
                s_cap > s_uncap,
                "{faction:?} pop={pop} eff_hp={expected_eff_hp} (vf=off): capture ({s_cap}) must strictly outscore 1-HP walls-breached non-capture ({s_uncap})"
            );
        }
    }

    #[test]
    fn deep_joint_tactics_jtd2_runs_four_turn_horizon_deterministically() {
        let city = off(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 5)
            .unit(1, ME, UnitKind::Crossbowman, off(8, 8))
            .unit(2, ME, UnitKind::Knight, off(9, 8))
            .unit(3, ME, UnitKind::Knight, off(10, 7))
            .unit(4, ME, UnitKind::Knight, off(10, 9))
            .unit(5, ME, UnitKind::Knight, off(11, 8))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = data::CITY_HP;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 100;
        v.cities[0].walls_max_hp = 100;

        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let cfg = SearchConfig::parse("k=0,jt,jtd=2").unwrap();
        let timid = vec![
            Order::RangedAttack {
                unit: UnitId(1),
                target: city,
            },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
            Order::SkipUnit { unit: UnitId(4) },
            Order::SkipUnit { unit: UnitId(5) },
        ];
        let (out1, ev1) = choose(
            &brain,
            &cfg,
            &v,
            timid.clone(),
            &crate::OperationAllocation::default(),
        );
        let (out2, ev2) = choose(
            &brain,
            &cfg,
            &v,
            timid,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(out1, out2, "jtd=2 must be deterministic");
        assert_eq!(ev1, ev2);
        let ev = ev1.expect("active Attack theater emits SearchEvent");
        assert_eq!(ev.horizon, 4, "jtd=2 must run a 4-turn horizon");
        let melee_storms = out1
            .iter()
            .filter(|o| matches!(o, Order::MoveUnit { to, .. } if *to == city))
            .count();
        assert!(
            melee_storms >= 3,
            "expected jtd=2 to storm walled city with >=3 Knights, got {melee_storms}: {out1:?}, ev={ev:?}"
        );
    }

    #[test]
    fn deep_profile_expands_theater_and_unit_coverage_beyond_default_caps() {
        // 3 distinct combat theaters (Defend + 2 Attack) and 10 units on the primary attack.
        let own_c = off(3, 4);
        let foe_c1 = off(14, 4);
        let foe_c2 = off(14, 12);
        let mut b = ViewBuilder::new(24, 18)
            .city(1, ME, own_c, 4)
            .city(2, ENEMY, foe_c1, 4)
            .city(3, ENEMY, foe_c2, 4)
            .unit(1, ME, UnitKind::Spearman, own_c)
            .unit(2, ENEMY, UnitKind::Spearman, off(4, 4))
            .unit(30, ME, UnitKind::Knight, off(12, 12))
            .unit(31, ME, UnitKind::Archer, off(12, 11))
            .unit(32, ENEMY, UnitKind::Spearman, foe_c2);
        // 10 friendly units around foe_c1 (9 within dist 3, 1 fast Knight at dist 4).
        for (i, pos) in [
            off(13, 4),
            off(15, 4),
            off(14, 3),
            off(14, 5),
            off(13, 3),
            off(13, 5),
            off(12, 4),
            off(12, 3),
            off(12, 5),
            off(10, 4), // distance 4 Knight
        ]
        .into_iter()
        .enumerate()
        {
            b = b.unit(10 + i as u32, ME, UnitKind::Knight, pos);
        }
        let mut v = b.build();
        v.diplomacy.legacy = true;

        let t0 = find_theaters(&v, TacticsProfile::from_depth(0), &BTreeSet::new());
        assert_eq!(t0.len(), 2, "default profile caps at 2 theaters");
        let attack0 = t0.iter().find(|t| t.city == Some(CityId(2))).unwrap();
        assert_eq!(attack0.units.len(), 7, "default profile caps at 7 units");

        let t1 = find_theaters(&v, TacticsProfile::from_depth(1), &BTreeSet::new());
        assert_eq!(t1.len(), 3, "deep profile covers 3 theaters");
        let attack1 = t1.iter().find(|t| t.city == Some(CityId(2))).unwrap();
        assert_eq!(
            attack1.units.len(),
            10,
            "deep profile includes 10 units (including distance-4 fast cavalry)"
        );
    }

    #[test]
    fn deep_joint_tactics_storms_walled_city_instead_of_backing_off_to_ranged_pings() {
        // Walled 200-HP enemy city surrounded by 4 healthy Knights + 1 Crossbowman.
        // Over a 2-turn horizon with timid continuation, single-unit deviations look worse than
        // pinging with the crossbowman and skipping melee; with jtd=1 (3-turn horizon + all_in_storm
        // + walls-aware continuation), the squad coordinates a simultaneous city storm.
        let city = off(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 5)
            .unit(1, ME, UnitKind::Crossbowman, off(8, 8))
            .unit(2, ME, UnitKind::Knight, off(9, 8))
            .unit(3, ME, UnitKind::Knight, off(10, 7))
            .unit(4, ME, UnitKind::Knight, off(10, 9))
            .unit(5, ME, UnitKind::Knight, off(11, 8))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = data::CITY_HP;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 100;
        v.cities[0].walls_max_hp = 100;

        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let mut cfg = SearchConfig::experimental_tactics();
        cfg.joint_tactics_depth = 1;

        // Scripted baseline: ranged pings city while all 4 Knights passively hold.
        let timid = vec![
            Order::RangedAttack {
                unit: UnitId(1),
                target: city,
            },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
            Order::SkipUnit { unit: UnitId(4) },
            Order::SkipUnit { unit: UnitId(5) },
        ];
        let (out1, ev1) = choose(
            &brain,
            &cfg,
            &v,
            timid.clone(),
            &crate::OperationAllocation::default(),
        );
        let (out2, ev2) = choose(
            &brain,
            &cfg,
            &v,
            timid,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(out1, out2, "deep joint_tactics must be deterministic");
        assert_eq!(ev1, ev2);
        let ev = ev1.expect("active Attack theater emits SearchEvent");
        assert_eq!(ev.horizon, 3);
        let melee_storms = out1
            .iter()
            .filter(|o| matches!(o, Order::MoveUnit { to, .. } if *to == city))
            .count();
        assert!(
            melee_storms >= 3,
            "expected deep jt to coordinate >=3 Knights storming walled city, got {melee_storms}: {out1:?}, ev={ev:?}"
        );
    }

    #[test]
    fn deep_joint_tactics_focus_spillover_kills_multiple_wounded_targets_without_overkill() {
        // Two wounded enemy Spearmen (30 HP each) facing 2 Archers + 2 Pikemen.
        // Spillover focus-fire should split attacks so BOTH targets die instead of overkilling one.
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .unit(1, ME, UnitKind::Archer, off(6, 6))
            .unit(2, ME, UnitKind::Archer, off(6, 7))
            .unit(3, ME, UnitKind::Pikeman, off(7, 6))
            .unit(4, ME, UnitKind::Pikeman, off(7, 7))
            .unit(10, ENEMY, UnitKind::Spearman, off(8, 6))
            .unit(11, ENEMY, UnitKind::Spearman, off(8, 7))
            .build();
        v.diplomacy.legacy = true;
        v.units[4].hp = 30;
        v.units[5].hp = 30;

        let brain = ScriptedBrain::with_difficulty(Faction::India, 19, ME, AiDifficulty::Hard);
        let mut cfg = SearchConfig::experimental_tactics();
        cfg.joint_tactics_depth = 1;
        let idle = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
            Order::SkipUnit { unit: UnitId(4) },
        ];
        let (out, ev) = choose(
            &brain,
            &cfg,
            &v,
            idle,
            &crate::OperationAllocation::default(),
        );
        let hit_a = out.iter().any(|o| {
            matches!(
                o,
                Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. }
                    if *target == off(8, 6)
            )
        });
        let hit_b = out.iter().any(|o| {
            matches!(
                o,
                Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. }
                    if *target == off(8, 7)
            )
        });
        assert!(
            hit_a && hit_b,
            "expected deep jt to attack both wounded enemies, got {out:?}, ev={ev:?}"
        );
    }

    #[test]
    fn deep_joint_tactics_is_fog_safe_under_hidden_units() {
        use legatum_core::{GameSetup, view::player_view};

        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let mut setup = GameSetup::all_ai(77);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (24, 16, true, false);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        setup.players[1].faction = Faction::Sparta;
        let mut clean = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        clean.turn = 25;
        for (id, owner, kind, pos) in [
            (UnitId(1), p0, UnitKind::Archer, off(5, 6)),
            (UnitId(2), p0, UnitKind::Pikeman, off(6, 6)),
            (UnitId(10), p1, UnitKind::Spearman, off(7, 6)),
        ] {
            let u = determinize::fresh_unit(&clean, id, owner, kind, pos);
            clean.units.insert(u.id, u);
        }
        clean.next_unit_id = 11;
        legatum_core::visibility::update_explored(&mut clean);

        let mut hidden_state = clean.clone();
        let hidden =
            determinize::fresh_unit(&hidden_state, UnitId(99), p1, UnitKind::Knight, off(20, 12));
        hidden_state.units.insert(hidden.id, hidden);
        hidden_state.next_unit_id = 100;

        let v1 = player_view(&clean, p0);
        let v2 = player_view(&hidden_state, p0);
        assert!(!v2.units.iter().any(|u| u.id == UnitId(99)));

        let brain = ScriptedBrain::with_difficulty(Faction::India, 77, p0, AiDifficulty::Hard);
        let mut cfg = SearchConfig::experimental_tactics();
        cfg.joint_tactics_depth = 1;
        let scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let (o1, e1) = choose(
            &brain,
            &cfg,
            &v1,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        let (o2, e2) = choose(
            &brain,
            &cfg,
            &v2,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert_eq!(o1, o2, "hidden enemy must not alter deep jt orders");
        assert_eq!(
            e1.as_ref().map(|e| &e.options),
            e2.as_ref().map(|e| &e.options),
            "hidden enemy must not alter deep jt arena evaluation"
        );

        // Repositioning the hidden unit inside fog must leave both orders and full event identical.
        let mut moved_state = hidden_state.clone();
        moved_state.units.get_mut(&UnitId(99)).unwrap().pos = off(12, 6);
        let v3 = player_view(&moved_state, p0);
        assert!(!v3.units.iter().any(|u| u.id == UnitId(99)));
        let (o3, e3) = choose(
            &brain,
            &cfg,
            &v3,
            scripted,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(o2, o3, "repositioned hidden enemy must not alter orders");
        assert_eq!(e2, e3, "repositioned hidden enemy must not alter event");
    }

    #[test]
    fn live_defend_roster_editable_in_defend_and_field_but_fixed_in_attack_and_explicit_allocation()
    {
        use crate::operation::{Operation, OperationKind};

        // 1. Defend theater: our 15-HP city(1) is adjacent to a 25-HP enemy Spearman(10) that
        //    will capture it if we skip. With SkipUnit scripted, jt finds the city-saving kill
        //    when our units are in a live Defend roster (decisions.operations == 0), stays fixed
        //    when they are ALSO explicitly frozen in brain.allocation.protected_units, and stays
        //    fixed when scripted has Order::UpgradeUnit (always_fixed).
        let mut v_def = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 6), 3)
            .unit(1, ME, UnitKind::Pikeman, off(6, 7))
            .unit(2, ME, UnitKind::Archer, off(5, 5))
            .unit(10, ENEMY, UnitKind::Spearman, off(6, 6))
            .build();
        v_def.diplomacy.legacy = true;
        v_def.cities[0].hp = 15;
        v_def
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .hp = 25;
        let def_theaters = find_theaters(&v_def, TacticsProfile::from_depth(1), &BTreeSet::new());
        assert_eq!(
            def_theaters.first().map(|t| t.kind),
            Some(TheaterKind::Defend),
            "expected TheaterKind::Defend: {def_theaters:?}"
        );

        let mut def_op = Operation::new(
            OperationKind::Defend {
                city: CityId(1),
                reserve: 0,
            },
            25,
            12,
            6,
        );
        def_op.auto = true;
        def_op.roster = vec![UnitId(1), UnitId(2)];

        let mut brain = ScriptedBrain::with_difficulty(Faction::India, 77, ME, AiDifficulty::Hard);
        assert_eq!(brain.decisions.operations, 0);
        brain.campaigns.operation = Some(def_op.clone());
        let mut turn_alloc = crate::OperationAllocation::default();
        turn_alloc.protected_units.insert(UnitId(1));
        turn_alloc.protected_units.insert(UnitId(2));

        let mut cfg = SearchConfig::experimental_tactics();
        cfg.joint_tactics_depth = 1;
        let skip_scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];

        // (a) Live Defend roster units ARE editable in TheaterKind::Defend -> jt replaces SkipUnit.
        let (orders_def, _) = choose(&brain, &cfg, &v_def, skip_scripted.clone(), &turn_alloc);
        assert!(
            orders_def != skip_scripted,
            "live Defend roster units must be editable by jt in TheaterKind::Defend: {orders_def:?}"
        );

        // (b) Explicit brain.allocation.protected_units MUST stay fixed even in TheaterKind::Defend.
        let mut explicit_brain =
            ScriptedBrain::with_difficulty(Faction::India, 77, ME, AiDifficulty::Hard);
        explicit_brain.campaigns.operation = Some(def_op);
        explicit_brain.allocation.protected_units.insert(UnitId(1));
        explicit_brain.allocation.protected_units.insert(UnitId(2));
        let (orders_exp, _) = choose(
            &explicit_brain,
            &cfg,
            &v_def,
            skip_scripted.clone(),
            &turn_alloc,
        );
        assert_eq!(
            orders_exp, skip_scripted,
            "explicit brain.allocation.protected_units must stay fixed in jt: {orders_exp:?}"
        );

        // (c) Order::UpgradeUnit (always_fixed) MUST stay fixed even for live Defend roster.
        let upg_scripted = vec![
            Order::UpgradeUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let (orders_upg, _) = choose(&brain, &cfg, &v_def, upg_scripted, &turn_alloc);
        assert!(
            orders_upg
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit: UnitId(1) })),
            "Order::UpgradeUnit must stay always_fixed even for live Defend roster: {orders_upg:?}"
        );

        // 2. Field theater (no own city nearby, >=2 friendly units): enemy Spearman threatens our
        //    low-HP Archer; live Defend roster IS editable and replaces SkipUnit.
        let mut v_field = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .unit(1, ME, UnitKind::Pikeman, off(6, 6))
            .unit(2, ME, UnitKind::Archer, off(5, 6))
            .unit(10, ENEMY, UnitKind::Spearman, off(5, 5))
            .build();
        v_field.diplomacy.legacy = true;
        v_field
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(2))
            .unwrap()
            .hp = 25;
        v_field
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .hp = 25;
        let field_theaters =
            find_theaters(&v_field, TacticsProfile::from_depth(1), &BTreeSet::new());
        assert_eq!(
            field_theaters.first().map(|t| t.kind),
            Some(TheaterKind::Field),
            "expected TheaterKind::Field: {field_theaters:?}"
        );
        let (orders_field, _) = choose(&brain, &cfg, &v_field, skip_scripted.clone(), &turn_alloc);
        assert!(
            orders_field != skip_scripted,
            "live Defend roster unit must remain editable in TheaterKind::Field: {orders_field:?}"
        );

        // 3. Attack theater (enemy 0-HP city nearby, no own city nearby): unprotected units capture
        //    the city, while live Defend roster units stay FIXED so an Attack theater cannot pull
        //    a Defend roster unit off defense.
        let mut v_atk = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(2, ENEMY, off(7, 6), 3)
            .unit(1, ME, UnitKind::Pikeman, off(6, 6))
            .unit(2, ME, UnitKind::Pikeman, off(6, 7))
            .build();
        v_atk.diplomacy.legacy = true;
        v_atk.cities[0].hp = 0;
        let atk_theaters = find_theaters(&v_atk, TacticsProfile::from_depth(1), &BTreeSet::new());
        assert_eq!(
            atk_theaters.first().map(|t| t.kind),
            Some(TheaterKind::Attack),
            "expected TheaterKind::Attack: {atk_theaters:?}"
        );
        let (orders_atk_free, _) = choose(
            &brain,
            &cfg,
            &v_atk,
            skip_scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert!(
            orders_atk_free != skip_scripted,
            "control: unprotected units should capture the 0-HP enemy city: {orders_atk_free:?}"
        );
        let (orders_atk, _) = choose(&brain, &cfg, &v_atk, skip_scripted.clone(), &turn_alloc);
        assert_eq!(
            orders_atk, skip_scripted,
            "live Defend roster units must stay fixed in TheaterKind::Attack: {orders_atk:?}"
        );
    }

    #[test]
    fn jtd0_jtd1_jtd2_profiles_remain_unchanged_and_jtd3_enables_v2() {
        let p0 = TacticsProfile::from_depth(0);
        assert!(
            !p0.deep && !p0.v2 && p0.horizon == 2 && p0.max_theater_units == 7 && p0.foe_modes == 2
        );
        let p1 = TacticsProfile::from_depth(1);
        assert!(
            p1.deep && !p1.v2 && p1.horizon == 3 && p1.max_theater_units == 10 && p1.foe_modes == 3
        );
        let p2 = TacticsProfile::from_depth(2);
        assert!(
            p2.deep && !p2.v2 && p2.horizon == 4 && p2.max_theater_units == 12 && p2.foe_modes == 3
        );
        let p3 = TacticsProfile::from_depth(3);
        assert!(
            p3.deep && p3.v2 && p3.horizon == 4 && p3.max_theater_units == 14 && p3.foe_modes == 4
        );
    }

    #[test]
    fn jtd3_three_turn_siege_capture_and_determinism() {
        // Walled 200-HP enemy city facing a Crossbowman + 4 Knights: jtd=3 coordinates a
        // multi-turn wall breach & capture over passive ranged pings and replays deterministically.
        let city = off(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 5)
            .unit(1, ME, UnitKind::Crossbowman, off(8, 8))
            .unit(2, ME, UnitKind::Knight, off(9, 8))
            .unit(3, ME, UnitKind::Knight, off(10, 7))
            .unit(4, ME, UnitKind::Knight, off(10, 9))
            .unit(5, ME, UnitKind::Knight, off(11, 8))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = data::CITY_HP;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 100;
        v.cities[0].walls_max_hp = 100;

        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let cfg = SearchConfig::parse("k=0,jt,jtd=3,vf,wp").unwrap();
        let timid = vec![
            Order::RangedAttack {
                unit: UnitId(1),
                target: city,
            },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
            Order::SkipUnit { unit: UnitId(4) },
            Order::SkipUnit { unit: UnitId(5) },
        ];
        let (out1, ev1) = choose(
            &brain,
            &cfg,
            &v,
            timid.clone(),
            &crate::OperationAllocation::default(),
        );
        let (out2, ev2) = choose(
            &brain,
            &cfg,
            &v,
            timid,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(out1, out2, "jtd=3 must be deterministic");
        assert_eq!(ev1, ev2);
        let ev = ev1.expect("active Attack theater emits SearchEvent");
        assert_eq!(ev.horizon, 4, "jtd=3 runs a 4-turn horizon");
        let melee_storms = out1
            .iter()
            .filter(|o| matches!(o, Order::MoveUnit { to, .. } if *to == city))
            .count();
        assert!(
            melee_storms >= 3,
            "expected jtd=3 to coordinate >=3 Knights storming walled city, got {melee_storms}: {out1:?}, ev={ev:?}"
        );
    }

    #[test]
    fn jtd3_confirm_adoption_v2_accepts_catastrophe_save_and_rejects_brittle_spikes() {
        // Catastrophe save: Hard loses city (-700) against CityRush, candidate saves it (+100)
        // at a small -20 cost on the other 3 modes -> must adopt!
        let (ok_save, mean_save) = confirm_adoption_v2(&[100, 100, 100, -700], &[80, 80, 80, 100]);
        assert!(
            ok_save && mean_save == 185,
            "jtd=3 must adopt catastrophe save against CityRush: ok={ok_save}, mean={mean_save}"
        );

        // Brittle single-mode spike with majority regression and no catastrophe save -> reject!
        assert!(
            !confirm_adoption_v2(&[100, 100, 100, 100], &[260, 85, 85, 85]).0,
            "jtd=3 must reject brittle 1-mode spike regressing on 3/4 modes"
        );

        // Collapse on one foe mode -> reject!
        assert!(
            !confirm_adoption_v2(&[100, 100, 100, 100], &[400, 400, 400, -120]).0,
            "jtd=3 must reject single-mode collapse"
        );

        // Solid multi-mode gain -> adopt!
        let (ok_solid, mean_solid) = confirm_adoption_v2(&[50, 50, 50, 50], &[120, 110, 90, 80]);
        assert!(
            ok_solid && mean_solid == 50,
            "jtd=3 must adopt solid multi-mode gain: ok={ok_solid}, mean={mean_solid}"
        );
    }

    #[test]
    fn jtd3_portfolio_includes_city_supporter_only_for_melee_units() {
        let city = off(6, 6);
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city) // existing wounded garrison
            .unit(2, ME, UnitKind::Pikeman, off(5, 6)) // healthy adjacent melee supporter
            .unit(3, ME, UnitKind::Archer, off(6, 5)) // healthy adjacent ranged (NOT attacks_in_melee)
            .unit(10, ENEMY, UnitKind::Knight, off(7, 6))
            .build();
        v.diplomacy.legacy = true;
        v.units[0].hp = 30;
        let theater = Theater {
            kind: TheaterKind::Defend,
            center: city,
            city: Some(CityId(1)),
            enemy: ENEMY,
            units: vec![UnitId(1), UnitId(2), UnitId(3)],
        };
        let arena = Arena::from_view(&v, &theater, 7, 6);
        let av = legatum_core::player_view(&arena.state, ME);
        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
        let skip_pike = Order::SkipUnit { unit: UnitId(2) };
        let skip_arch = Order::SkipUnit { unit: UnitId(3) };
        let c_arena = arena.to_arena(city).unwrap();

        let opts_v1 = unit_portfolio(
            &arena,
            &av,
            &v,
            UnitId(2),
            &theater,
            &skip_pike,
            false,
            pres,
            TacticsProfile::from_depth(2),
            &BTreeSet::new(),
        );
        assert!(
            !opts_v1.contains(&Order::MoveUnit {
                unit: UnitId(2),
                to: c_arena
            }),
            "jtd=2 remains unchanged (occupied city excluded from dist_cost)"
        );

        let opts_v2_pike = unit_portfolio(
            &arena,
            &av,
            &v,
            UnitId(2),
            &theater,
            &skip_pike,
            false,
            pres,
            TacticsProfile::from_depth(3),
            &BTreeSet::new(),
        );
        assert!(
            opts_v2_pike.contains(&Order::MoveUnit {
                unit: UnitId(2),
                to: c_arena
            }),
            "jtd=3 must expose city-defense supporter move for melee Pikeman: {opts_v2_pike:?}"
        );

        let opts_v2_arch = unit_portfolio(
            &arena,
            &av,
            &v,
            UnitId(3),
            &theater,
            &skip_arch,
            false,
            pres,
            TacticsProfile::from_depth(3),
            &BTreeSet::new(),
        );
        assert!(
            !opts_v2_arch.contains(&Order::MoveUnit {
                unit: UnitId(3),
                to: c_arena
            }),
            "jtd=3 must NOT offer occupied-city supporter move to non-melee Archer: {opts_v2_arch:?}"
        );
    }

    #[test]
    fn jtd3_detects_artillery_builtin_siege_and_skips_hp_pos_city_garrison_in_pick_foe() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{BuildingKind, GameSetup};

        // 1) Built-in Siege (Artillery, u.siege == false) is recognized by `data::has_siege` in
        //    v2 unit_portfolio and Defend prioritization.
        let own_city = off(6, 6);
        let art_pos = off(8, 6);
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, own_city, 4)
            .unit(1, ME, UnitKind::Crossbowman, own_city)
            .unit(10, ENEMY, UnitKind::Spearman, off(7, 6))
            .unit(11, ENEMY, UnitKind::Knight, off(7, 5))
            .unit(12, ENEMY, UnitKind::Artillery, art_pos) // built-in Siege, u.siege == false
            .build();
        v.diplomacy.legacy = true;
        v.units[1].hp = 40; // lowest HP -> taken by `low`
        v.units[2].hp = 90; // adjacent to city -> high threat
        v.units[3].hp = 100;
        assert!(
            !v.units[3].siege,
            "Artillery has built-in Siege, u.siege == false"
        );
        assert!(data::has_siege(UnitKind::Artillery, false));

        let theater = Theater {
            kind: TheaterKind::Defend,
            center: own_city,
            city: Some(CityId(1)),
            enemy: ENEMY,
            units: vec![UnitId(1)],
        };
        let arena = Arena::from_view(&v, &theater, 9, 6);
        let av = legatum_core::player_view(&arena.state, ME);
        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
        let opts = unit_portfolio(
            &arena,
            &av,
            &v,
            UnitId(1),
            &theater,
            &Order::SkipUnit { unit: UnitId(1) },
            true,
            pres,
            TacticsProfile::from_depth(3),
            &BTreeSet::new(),
        );
        let art_arena = arena.to_arena(art_pos).unwrap();
        assert!(
            opts.contains(&Order::RangedAttack {
                unit: UnitId(1),
                target: art_arena,
            }),
            "jtd=3 portfolio must include built-in Siege Artillery even when u.siege == false: {opts:?}"
        );

        // 2) Hostile city with hp > 0 absorbs ranged shots (`rules::battle::target_at`), so
        //    `pick_foe` in `fast_tactical_orders_state_v2` must NOT book a shot at a 20-HP
        //    garrison inside a 100-HP hostile city as a unit kill when an exposed field foe exists
        //    (AntiSiege mode targets field foe instead of firing into the 100-HP city).
        let mut setup = GameSetup::all_ai(71);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        setup.players[1].faction = Faction::Sparta;
        setup.legacy_all_war = true;
        setup.barbarians = false;
        let mut state = legatum_core::new_game(&setup);
        state.units.clear();
        let cid = state
            .cities
            .values()
            .find(|c| c.owner == PlayerId(1))
            .expect("enemy city")
            .id;
        let cpos = state.cities[&cid].pos;
        let nbrs: Vec<Hex> = cpos
            .neighbors()
            .into_iter()
            .filter(|h| state.map.get(*h).is_some())
            .collect();
        let shooter_pos = nbrs[0];
        let exposed_foe_pos = nbrs
            .iter()
            .copied()
            .find(|&h| h != shooter_pos && h.distance(shooter_pos) == 1)
            .unwrap_or(nbrs[1]);
        state.map.get_mut(cpos).unwrap().terrain = Terrain::Plains;
        state.map.get_mut(shooter_pos).unwrap().terrain = Terrain::Plains;
        state.map.get_mut(exposed_foe_pos).unwrap().terrain = Terrain::Plains;
        {
            let city = state.cities.get_mut(&cid).unwrap();
            city.hp = 100;
            city.buildings.insert(BuildingKind::Walls);
            city.walls_level = 1;
        }
        let xbow = spawn_unit(&mut state, ME, UnitKind::Crossbowman, shooter_pos);
        let gar = spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, cpos);
        state.units.get_mut(&gar).unwrap().hp = 15; // inside 100-HP city -> absorbed by city!
        let field_foe = spawn_unit(&mut state, PlayerId(1), UnitKind::Spearman, exposed_foe_pos);
        state.units.get_mut(&field_foe).unwrap().hp = 90;

        let orders =
            fast_tactical_orders_state_v2(&state, ME, Some(cid), ContinuationMode::AntiSiege);
        assert!(
            orders.contains(&Order::RangedAttack {
                unit: xbow,
                target: exposed_foe_pos,
            }),
            "AntiSiege must skip 15-HP garrison inside 100-HP city (absorbed by city) and shoot exposed field foe: {orders:?}"
        );

        // 3) `combined_siege` restart must also skip a 15-HP garrison inside a 100-HP city when
        //    looking for killable ranged targets, instead finishing a killable exposed field foe.
        state.units.get_mut(&field_foe).unwrap().hp = 15;
        legatum_core::visibility::update_explored(&mut state);
        let rv = legatum_core::view::player_view(&state, ME);
        let atk_theater = Theater {
            kind: TheaterKind::Attack,
            center: cpos,
            city: Some(cid),
            enemy: PlayerId(1),
            units: vec![xbow],
        };
        let atk_arena = Arena::from_view(&rv, &atk_theater, 11, 6);
        let atk_pub = legatum_core::tactical_public_view(&atk_arena.state);
        let atk_av = legatum_core::tactical_view(&atk_arena.state, ME, &atk_pub);
        let restarts = squad_restarts(
            &atk_arena,
            &atk_av,
            &rv,
            &atk_theater,
            &[Order::SkipUnit { unit: xbow }],
            &BTreeSet::new(),
            &BTreeSet::new(),
            TacticsProfile::from_depth(3),
            &BTreeSet::new(),
        );
        let (_, combined) = restarts
            .iter()
            .find(|(name, _)| *name == "combined_siege")
            .expect("combined_siege restart exists");
        let exposed_arena = atk_arena.to_arena(exposed_foe_pos).unwrap();
        assert_eq!(
            combined[0],
            Order::RangedAttack {
                unit: xbow,
                target: exposed_arena,
            },
            "combined_siege must skip 15-HP garrison inside 100-HP city and shoot exposed 15-HP field foe: {combined:?}"
        );
    }

    #[test]
    fn jtd3_attack_field_distinct_modes_and_deduplication() {
        // Mode 2 (AntiSiege) and Mode 3 (DefensiveHold) must have distinct continuation policies
        // in Attack/Field theaters, and `distinct_v2_foe_modes` must collapse identical modes.
        assert_eq!(
            v2_foe_cont_mode(TheaterKind::Attack, 2),
            ContinuationMode::AntiSiege
        );
        assert_eq!(
            v2_foe_cont_mode(TheaterKind::Attack, 3),
            ContinuationMode::DefensiveHold
        );
        assert_eq!(
            v2_foe_cont_mode(TheaterKind::Field, 3),
            ContinuationMode::DefensiveHold
        );
        assert_eq!(
            v2_foe_cont_mode(TheaterKind::Defend, 3),
            ContinuationMode::CityRush
        );

        // When mode 0 (Hard) and mode 1 (Sortie) produce identical Turn-1 orders (both continue as
        // Standard), deduplication collapses mode 1 while keeping distinct modes 2 and 3.
        let same = BTreeMap::from([(PlayerId(1), vec![Order::SkipUnit { unit: UnitId(10) }])]);
        let foes = PrecomputedFoes {
            hard: same.clone(),
            sortie: same.clone(),
            counter_focus: same.clone(),
            siege_rush: same,
        };
        let active = distinct_v2_foe_modes(&foes, TheaterKind::Attack);
        assert_eq!(
            active,
            vec![0, 2, 3],
            "identical (hard, Standard) and (sortie, Standard) must deduplicate while distinct continuations stay"
        );

        // With 3 distinct modes, [+300, +300, -10] passes confirm_adoption_v2 cleanly instead of
        // being rejected by a double-counted mode 2 (-10, -10).
        let (ok, mean_d) = confirm_adoption_v2(&[100, 100, 100], &[400, 400, 90]);
        assert!(
            ok && mean_d == 196,
            "3 distinct modes [+300, +300, -10] must adopt cleanly: ok={ok}, mean_d={mean_d}"
        );
    }

    #[test]
    fn jtd3_respects_teammate_filter_and_fog_of_war() {
        use legatum_core::{GameSetup, TeamId, view::player_view};

        let (seat_a, seat_b, seat_c) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let mut setup = GameSetup::all_ai(88);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (24, 16, true, false);
        setup.players.truncate(3);
        setup.players[0].faction = Faction::India;
        setup.players[0].team = TeamId(0);
        setup.players[1].faction = Faction::Sparta;
        setup.players[1].team = TeamId(1);
        setup.players[2].faction = Faction::Athens;
        setup.players[2].team = TeamId(1);

        let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        state.turn = 25;
        let a_pos = off(7, 6);
        let b_archer_pos = off(9, 6);
        let c_siege_pos = off(10, 6);
        let a1 = determinize::fresh_unit(&state, UnitId(1), seat_a, UnitKind::Spearman, a_pos);
        let a2 = determinize::fresh_unit(&state, UnitId(2), seat_a, UnitKind::Archer, off(6, 6));
        let b_archer =
            determinize::fresh_unit(&state, UnitId(10), seat_b, UnitKind::Archer, b_archer_pos);
        let mut c_siege = determinize::fresh_unit(
            &state,
            UnitId(20),
            seat_c,
            UnitKind::Crossbowman,
            c_siege_pos,
        );
        c_siege.hp = 30;
        c_siege.siege = true;
        for u in [a1, a2, b_archer, c_siege] {
            state.units.insert(u.id, u);
        }
        state.next_unit_id = 21;
        legatum_core::visibility::update_explored(&mut state);

        let view_a = player_view(&state, seat_a);
        let p3 = TacticsProfile::from_depth(3);
        let theater = find_theaters(&view_a, p3, &BTreeSet::new())
            .into_iter()
            .next()
            .expect("active field theater");
        let arena = Arena::from_view(&view_a, &theater, 7, p3.arena_window);
        let a_arena = arena.to_arena(a_pos).unwrap();
        let c_arena = arena.to_arena(c_siege_pos).unwrap();
        let public = legatum_core::tactical_public_view(&arena.state);
        let foes = precompute_foes(&arena.state, &public, seat_a, &theater, 7, p3);
        for (label, map) in [
            ("hard", &foes.hard),
            ("sortie", &foes.sortie),
            ("counter_focus", &foes.counter_focus),
            ("siege_rush", &foes.siege_rush),
        ] {
            let orders_b = &map[&seat_b];
            assert!(
                orders_b.contains(&Order::RangedAttack {
                    unit: UnitId(10),
                    target: a_arena,
                }),
                "B's {label} must shoot hostile A ({a_arena:?}), not teammate C ({c_arena:?}): {orders_b:?}"
            );
            assert!(
                !orders_b.iter().any(|o| matches!(
                    o,
                    Order::RangedAttack { target, .. } | Order::MoveUnit { to: target, .. }
                        if *target == c_arena
                )),
                "B's {label} must never target teammate C: {orders_b:?}"
            );
        }

        // Fog safety: (1) adding a hidden unit in deep fog must not alter jtd=3 orders or arena
        // scores when vf is off (public military power changes `chance` in PlayerView), and
        // (2) repositioning a hidden unit in fog with `vf,wp` on must leave orders and event identical.
        let mut hidden_state = state.clone();
        let hidden = determinize::fresh_unit(
            &hidden_state,
            UnitId(99),
            seat_b,
            UnitKind::Knight,
            off(20, 12),
        );
        hidden_state.units.insert(hidden.id, hidden);
        hidden_state.next_unit_id = 100;
        let view_hidden = player_view(&hidden_state, seat_a);
        assert!(!view_hidden.units.iter().any(|u| u.id == UnitId(99)));

        let brain = ScriptedBrain::with_difficulty(Faction::India, 88, seat_a, AiDifficulty::Hard);
        let cfg_jt = SearchConfig::parse("k=0,jt,jtd=3").unwrap();
        let scripted = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let (o1, e1) = choose(
            &brain,
            &cfg_jt,
            &view_a,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        let (o2, e2) = choose(
            &brain,
            &cfg_jt,
            &view_hidden,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        assert_eq!(o1, o2, "jtd=3 must be fog-safe (hidden unit ignored)");
        assert_eq!(
            e1.as_ref().map(|e| &e.options),
            e2.as_ref().map(|e| &e.options),
            "jtd=3 arena evaluation must ignore hidden unit"
        );

        let mut moved_state = hidden_state.clone();
        moved_state.units.get_mut(&UnitId(99)).unwrap().pos = off(18, 12);
        let view_moved = player_view(&moved_state, seat_a);
        assert!(!view_moved.units.iter().any(|u| u.id == UnitId(99)));
        let cfg_full = SearchConfig::parse("k=0,jt,jtd=3,vf,wp").unwrap();
        let (o3, e3) = choose(
            &brain,
            &cfg_full,
            &view_hidden,
            scripted.clone(),
            &crate::OperationAllocation::default(),
        );
        let (o4, e4) = choose(
            &brain,
            &cfg_full,
            &view_moved,
            scripted,
            &crate::OperationAllocation::default(),
        );
        assert_eq!(
            o3, o4,
            "repositioned hidden enemy must not alter jtd=3+vf+wp orders"
        );
        assert_eq!(
            e3, e4,
            "repositioned hidden enemy must not alter jtd=3+vf+wp event"
        );
    }

    #[test]
    fn deep_joint_tactics_does_not_feed_melee_into_uncrackable_walled_fortress() {
        // Reproduces the exact T105 Mongols-vs-Therapne tactical failure: 2 melee units (no ranged,
        // no siege) passing within 2-3 hexes of a full-HP walled enemy city (200 HP + 250 walls)
        // with Hard ordering withdrawal / hold. Deep jtd=2 and jtd=3 must NOT invent fake
        // siege-ring/progress bonuses to march melee units adjacent to the undamaged fortress.
        let city = off(10, 8);
        let retreat = off(13, 10);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 8)
            .unit(1, ME, UnitKind::Phalangite, off(10, 10))
            .unit(2, ME, UnitKind::Spearman, off(11, 10))
            .unit(10, ENEMY, UnitKind::Pikeman, city)
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = data::CITY_HP;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 250;
        v.cities[0].walls_max_hp = 250;
        v.units[1].hp = 79;

        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let disengage = vec![
            Order::MoveUnit {
                unit: UnitId(1),
                to: retreat,
            },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        for spec in ["k=0,jt,jtd=2,vf,wp", "k=0,jt,jtd=3,vf,wp"] {
            let cfg = SearchConfig::parse(spec).unwrap();
            let (out, _ev) = choose(
                &brain,
                &cfg,
                &v,
                disengage.clone(),
                &crate::OperationAllocation::default(),
            );
            assert!(
                !out.iter().any(|o| matches!(
                    o,
                    Order::MoveUnit { to, .. } if to.distance(city) <= 1
                )),
                "{spec} must not override disengagement to march melee adjacent to undamaged walled fortress: {out:?}"
            );
        }
    }

    #[test]
    fn deep_joint_tactics_skips_attack_theater_when_proposing_peace() {
        let city = off(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 4)
            .unit(1, ME, UnitKind::Crossbowman, off(8, 8))
            .unit(2, ME, UnitKind::Knight, off(9, 8))
            .unit(3, ME, UnitKind::Knight, off(10, 7))
            .unit(4, ME, UnitKind::Knight, off(10, 9))
            .unit(5, ME, UnitKind::Knight, off(11, 8))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = data::CITY_HP;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 100;
        v.cities[0].walls_max_hp = 100;

        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let plain = Order::ProposeTreaty {
            to: v.team_of(ENEMY),
            kind: legatum_core::diplomacy::TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let with_terms = Order::ProposeSettlement {
            to: v.team_of(ENEMY),
            cities: Vec::new(),
            impose: false,
        };
        for offer in [plain, with_terms] {
            let mut peace_scripted = vec![offer];
            peace_scripted.extend((1..=5).map(|id| Order::SkipUnit { unit: UnitId(id) }));
            for spec in ["k=0,jt,jtd=2", "k=0,jt,jtd=3"] {
                let cfg = SearchConfig::parse(spec).unwrap();
                let (out, ev) = choose(
                    &brain,
                    &cfg,
                    &v,
                    peace_scripted.clone(),
                    &crate::OperationAllocation::default(),
                );
                assert_eq!(
                    out, peace_scripted,
                    "{spec} must not override units to storm a rival we are proposing Peace to"
                );
                assert!(
                    ev.is_none(),
                    "{spec} must skip the Attack theater when proposing Peace"
                );
            }
        }
    }

    #[test]
    fn deep_and_v2_confirm_accept_minimax_upgrade_while_rejecting_collapse() {
        // Strict minimax upgrade: mean improves (+538), worst improves (+190: 450 -> 640),
        // 3 of 4 modes win, and the single regressing mode (1292) stays far above old worst (450).
        let (ok_v2, mean_v2) =
            confirm_adoption_v2(&[2050, 599, 556, 450], &[1292, 2148, 640, 1729]);
        assert!(
            ok_v2 && mean_v2 == 538,
            "v2 must accept strict minimax upgrade: ok={ok_v2}, mean={mean_v2}"
        );
        let (ok_d, mean_d) = confirm_adoption_deep_modes(&[331, 522, 296], &[725, 440, 655]);
        assert!(
            ok_d && mean_d == 223,
            "deep must accept strict minimax upgrade: ok={ok_d}, mean={mean_d}"
        );
        // Single-mode collapse and brittle 1-mode spikes remain strictly rejected.
        assert!(!confirm_adoption_v2(&[100, 100, 100, 100], &[400, 400, 400, -120]).0);
        assert!(!confirm_adoption_v2(&[100, 100, 100, 100], &[260, 85, 85, 85]).0);
        assert!(!confirm_adoption_deep_modes(&[100, 100, 100], &[400, 400, -120]).0);
    }

    #[test]
    fn peace_guard_inside_find_theaters_preserves_nearby_field_clash() {
        // Enemy city at (10,8) + enemy unit 2 hexes away at (12,8) + 2 friendly units nearby.
        // Without filtering Peace teams INSIDE find_theaters, the Attack theater at (10,8)
        // suppresses the Field clash at (12,8) (distance 2 <= 4) and post-filtering drops both.
        let city = off(10, 8);
        let foe_pos = off(12, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 4)
            .unit(1, ME, UnitKind::Knight, off(11, 8))
            .unit(2, ME, UnitKind::Knight, off(12, 7))
            .unit(10, ENEMY, UnitKind::Spearman, foe_pos)
            .build();
        v.diplomacy.legacy = true;
        let peace = BTreeSet::from([v.team_of(ENEMY)]);
        let p2 = TacticsProfile::from_depth(2);

        // Baseline sanity: without peace filtering, Attack at `city` suppresses the nearby Field clash.
        let unfiltered = find_theaters(&v, p2, &BTreeSet::new());
        assert_eq!(unfiltered.len(), 1);
        assert_eq!(unfiltered[0].kind, TheaterKind::Attack);

        let theaters = find_theaters(&v, p2, &peace);
        assert_eq!(
            theaters.len(),
            1,
            "skipping Peace-team Attack must still form the nearby Field theater: {theaters:?}"
        );
        assert_eq!(theaters[0].kind, TheaterKind::Field);
        assert_eq!(theaters[0].center, foe_pos);
        assert_eq!(theaters[0].units.len(), 2);
    }

    #[test]
    fn peace_guard_inside_find_theaters_preserves_second_rival_theater_and_slot() {
        // 3 higher-priority Peace-team Attack cities would otherwise fill all 3 deep max_theaters
        // slots, starving a 2nd at-war rival's Attack theater. Filtering inside find_theaters
        // keeps the 2nd rival's Attack theater intact with its units.
        // Note: ViewBuilder defines ME=PlayerId(0), ALLY=PlayerId(1), ENEMY=PlayerId(2), rival2=PlayerId(3).
        let rival2 = PlayerId(3);
        let r2_city = off(20, 12);
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::Mongols)
            .city(1, ENEMY, off(4, 4), 4)
            .city(2, ENEMY, off(12, 4), 4)
            .city(3, ENEMY, off(20, 4), 4)
            .city(4, rival2, r2_city, 4)
            // 3 units near each ENEMY city (higher priority than rival2's 2 units)
            .unit(10, ME, UnitKind::Knight, off(3, 4))
            .unit(11, ME, UnitKind::Knight, off(5, 4))
            .unit(12, ME, UnitKind::Knight, off(4, 5))
            .unit(13, ME, UnitKind::Knight, off(11, 4))
            .unit(14, ME, UnitKind::Knight, off(13, 4))
            .unit(15, ME, UnitKind::Knight, off(12, 5))
            .unit(16, ME, UnitKind::Knight, off(19, 4))
            .unit(17, ME, UnitKind::Knight, off(21, 4))
            .unit(18, ME, UnitKind::Knight, off(20, 5))
            // 2 units attacking rival2's city
            .unit(20, ME, UnitKind::Knight, off(19, 12))
            .unit(21, ME, UnitKind::Knight, off(21, 12))
            .build();
        v.diplomacy.legacy = true;
        let peace = BTreeSet::from([v.team_of(ENEMY)]);
        let p3 = TacticsProfile::from_depth(3);

        // Baseline sanity: without peace filtering, ENEMY's 3 cities fill all 3 slots and evict rival2.
        let unfiltered = find_theaters(&v, p3, &BTreeSet::new());
        assert_eq!(unfiltered.len(), 3);
        assert!(
            unfiltered.iter().all(|t| t.enemy == ENEMY),
            "unfiltered max_theaters=3 should evict lower-priority rival2: {unfiltered:?}"
        );

        let theaters = find_theaters(&v, p3, &peace);
        assert_eq!(
            theaters.len(),
            1,
            "only rival2's Attack theater should remain after skipping Peace-team cities: {theaters:?}"
        );
        assert_eq!(theaters[0].kind, TheaterKind::Attack);
        assert_eq!(theaters[0].city, Some(CityId(4)));
        assert_eq!(theaters[0].enemy, rival2);
        assert_eq!(theaters[0].units.len(), 2);
    }

    #[test]
    fn score_arena_siege_live_gates_fortress_positional_bonus_and_allows_damaged_walls() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{BuildingKind, GameSetup};

        let mut setup = GameSetup::standard(91, [Faction::Mongols, Faction::Sparta]);
        setup.legacy_all_war = true;
        let mut start = legatum_core::new_game(&setup);
        start.units.clear();
        assert!(
            start.at_war(ME, ENEMY),
            "test setup requires ME and ENEMY to be at war"
        );
        let cid = start
            .cities
            .values()
            .find(|c| c.owner == ENEMY)
            .expect("enemy city")
            .id;
        let cpos = start.cities[&cid].pos;
        let adj: Vec<Hex> = cpos
            .neighbors()
            .into_iter()
            .filter(|h| start.map.get(*h).is_some())
            .take(2)
            .collect();
        let far: Vec<Hex> = adj
            .iter()
            .map(|&a| {
                a.neighbors()
                    .into_iter()
                    .find(|&h| h.distance(cpos) == 2 && start.map.get(h).is_some())
                    .expect("distance-2 hex")
            })
            .collect();
        for &h in std::iter::once(&cpos).chain(&adj).chain(&far) {
            start.map.get_mut(h).unwrap().terrain = Terrain::Plains;
        }
        {
            let c = start.cities.get_mut(&cid).unwrap();
            c.hp = data::CITY_HP;
            c.buildings.insert(BuildingKind::Walls);
            c.walls_level = 2;
            c.walls_damage = 0;
        }
        let u1 = spawn_unit(&mut start, ME, UnitKind::Phalangite, far[0]);
        let u2 = spawn_unit(&mut start, ME, UnitKind::Spearman, far[1]);

        let mut end = start.clone();
        end.units.get_mut(&u1).unwrap().pos = adj[0];
        end.units.get_mut(&u2).unwrap().pos = adj[1];

        let theater = Theater {
            kind: TheaterKind::Attack,
            center: cpos,
            city: Some(cid),
            enemy: ENEMY,
            units: vec![u1, u2],
        };
        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());

        let no_peace = BTreeSet::new();
        // Undamaged full-HP walled fortress with 0 damage dealt: deep mode awards 0 fake
        // siege_ring / progress points (would be +38 if siege_live were forced true).
        let sc_deep_undamaged = score_arena(
            &start,
            &end,
            ME,
            &theater,
            cpos,
            None,
            None,
            pres,
            TacticsProfile::from_depth(2),
            &no_peace,
        );
        assert_eq!(
            sc_deep_undamaged, 0,
            "deep score_arena must award 0 siege_ring/progress bonus on undamaged walled fortress with 0 damage"
        );

        // Pre-damaged walls (walls_damage > 0): siege_live is true, so siege_ring + progress apply.
        let mut start_dmg = start.clone();
        start_dmg.cities.get_mut(&cid).unwrap().walls_damage = 30;
        let mut end_dmg = end.clone();
        end_dmg.cities.get_mut(&cid).unwrap().walls_damage = 30;
        let sc_deep_damaged = score_arena(
            &start_dmg,
            &end_dmg,
            ME,
            &theater,
            cpos,
            None,
            None,
            pres,
            TacticsProfile::from_depth(2),
            &no_peace,
        );
        assert!(
            sc_deep_damaged >= 30,
            "pre-damaged walls (walls_damage > 0) must keep siege_live active: got {sc_deep_damaged}"
        );

        // Also verify `city_assaultable` honors `walls_damage > 0` in both deep continuations:
        // undamaged fortress holds melee back, while walls_damage > 0 lets melee advance onto ring.
        let deep_undmg = fast_tactical_orders_state_deep(&start, ME, Some(cid), false);
        let v2_undmg =
            fast_tactical_orders_state_v2(&start, ME, Some(cid), ContinuationMode::Standard);
        assert!(
            !deep_undmg
                .iter()
                .chain(&v2_undmg)
                .any(|o| matches!(o, Order::MoveUnit { to, .. } if to.distance(cpos) <= 1)),
            "undamaged walled fortress must not pull melee into city bombardment range"
        );
        let deep_dmg = fast_tactical_orders_state_deep(&start_dmg, ME, Some(cid), false);
        let v2_dmg =
            fast_tactical_orders_state_v2(&start_dmg, ME, Some(cid), ContinuationMode::Standard);
        assert!(
            deep_dmg
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { to, .. } if to.distance(cpos) == 1)),
            "walls_damage > 0 must mark city_assaultable in deep continuation: {deep_dmg:?}"
        );
        assert!(
            v2_dmg
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { to, .. } if to.distance(cpos) == 1)),
            "walls_damage > 0 must mark city_assaultable in v2 continuation: {v2_dmg:?}"
        );

        // Base jtd=0 stays bit-identical (keeps its original +4/hex progress bonus = +8).
        let sc_base = score_arena(
            &start,
            &end,
            ME,
            &theater,
            cpos,
            None,
            None,
            pres,
            TacticsProfile::from_depth(0),
            &no_peace,
        );
        assert_eq!(sc_base, 8, "jtd=0 score_arena must remain bit-identical");
    }

    #[test]
    fn peace_guard_skips_garrisoned_peace_city_in_field_loop() {
        // Garrison standing inside a Peace-team city must NOT spawn a Field theater centered on
        // that city once the Attack theater is skipped.
        let city = off(10, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 4)
            .unit(1, ME, UnitKind::Knight, off(9, 8))
            .unit(2, ME, UnitKind::Knight, off(11, 8))
            .unit(10, ENEMY, UnitKind::Pikeman, city)
            .build();
        v.diplomacy.legacy = true;
        let peace = BTreeSet::from([v.team_of(ENEMY)]);
        let p3 = TacticsProfile::from_depth(3);

        // Baseline sanity: unfiltered forms an Attack theater at `city`.
        let unfiltered = find_theaters(&v, p3, &BTreeSet::new());
        assert_eq!(unfiltered.len(), 1);
        assert_eq!(unfiltered[0].center, city);

        // With `peace`: neither Attack nor Field forms at the garrisoned Peace city.
        let filtered = find_theaters(&v, p3, &peace);
        assert!(
            filtered.is_empty(),
            "garrisoned Peace city must not come back as a Field theater: {filtered:?}"
        );
    }

    #[test]
    fn peace_guard_nearby_field_theater_never_targets_garrisoned_peace_city() {
        // Field enemy at (12,8) near a garrisoned Peace-team city at (10,8) with a tempting 15-HP
        // garrison. Both friendly units (Knight + Archer at distance 1 from both) can hit either.
        let city = off(10, 8);
        let field_foe = off(12, 8);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(9, ENEMY, city, 4)
            .unit(1, ME, UnitKind::Knight, off(11, 8))
            .unit(2, ME, UnitKind::Archer, off(11, 7))
            .unit(10, ENEMY, UnitKind::Spearman, city) // garrison inside Peace city
            .unit(11, ENEMY, UnitKind::Spearman, field_foe) // exposed field enemy
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].hp = 0; // capturable & ranged-reachable garrison -> maximally tempting!
        v.units[2].hp = 15; // low-HP garrison inside Peace city
        v.units[3].hp = 60; // healthier field foe

        let peace = BTreeSet::from([v.team_of(ENEMY)]);
        let p3 = TacticsProfile::from_depth(3);
        let theaters = find_theaters(&v, p3, &peace);
        assert_eq!(
            theaters.len(),
            1,
            "nearby field foe must still form a Field theater: {theaters:?}"
        );
        assert_eq!(theaters[0].kind, TheaterKind::Field);
        assert_eq!(theaters[0].center, field_foe);

        let theater = &theaters[0];
        let arena = Arena::from_view(&v, theater, 17, p3.arena_window);
        let public = legatum_core::tactical_public_view(&arena.state);
        let av = legatum_core::tactical_view(&arena.state, ME, &public);
        let city_arena = arena.to_arena(city).expect("peace city inside arena");
        let peace_hexes = BTreeSet::from([city_arena]);
        let hard_orders: Vec<Order> = theater
            .units
            .iter()
            .map(|&u| Order::SkipUnit { unit: u })
            .collect();
        let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());

        // Baseline sanity (non-vacuous): without peace_hexes, restarts & portfolios DO target the
        // low-HP garrison at `city_arena`.
        let unfiltered_restarts = squad_restarts(
            &arena,
            &av,
            &v,
            theater,
            &hard_orders,
            &BTreeSet::new(),
            &BTreeSet::new(),
            p3,
            &BTreeSet::new(),
        );
        assert!(
            unfiltered_restarts
                .iter()
                .flat_map(|(_, os)| os.iter())
                .any(|o| order_targets_hex(o, &peace_hexes)),
            "baseline sanity: unfiltered restarts should target the 15-HP garrison at Peace city"
        );
        let unfiltered_opts: Vec<Order> = theater
            .units
            .iter()
            .zip(&hard_orders)
            .flat_map(|(&u, ho)| {
                unit_portfolio(
                    &arena,
                    &av,
                    &v,
                    u,
                    theater,
                    ho,
                    false,
                    pres,
                    p3,
                    &BTreeSet::new(),
                )
            })
            .collect();
        assert!(
            unfiltered_opts
                .iter()
                .any(|o| order_targets_hex(o, &peace_hexes)),
            "baseline sanity: unfiltered unit_portfolio should target the 15-HP garrison at Peace city"
        );

        // Filtered with peace_hexes: NO generated order in restarts or portfolios targets Peace city.
        let filtered_restarts = squad_restarts(
            &arena,
            &av,
            &v,
            theater,
            &hard_orders,
            &BTreeSet::new(),
            &BTreeSet::new(),
            p3,
            &peace_hexes,
        );
        for (name, os) in &filtered_restarts {
            assert!(
                !os.iter().any(|o| order_targets_hex(o, &peace_hexes)),
                "restart `{name}` must never target Peace city hex {city_arena:?}: {os:?}"
            );
        }
        for (&u, ho) in theater.units.iter().zip(&hard_orders) {
            let opts = unit_portfolio(
                &arena,
                &av,
                &v,
                u,
                theater,
                ho,
                false,
                pres,
                p3,
                &peace_hexes,
            );
            assert!(
                !opts.iter().any(|o| order_targets_hex(o, &peace_hexes)),
                "unit_portfolio for {u:?} must never target Peace city hex {city_arena:?}: {opts:?}"
            );
        }

        // Also verify `score_arena` awards 0 city-capture bonus for a Peace-team city.
        let mut cap_end = arena.state.clone();
        cap_end.cities.get_mut(&CityId(9)).unwrap().owner = ME;
        let center_arena = arena.to_arena(theater.center).unwrap();
        let sc_unfiltered = score_arena(
            &arena.state,
            &cap_end,
            ME,
            theater,
            center_arena,
            None,
            None,
            pres,
            p3,
            &BTreeSet::new(),
        );
        let sc_peace = score_arena(
            &arena.state,
            &cap_end,
            ME,
            theater,
            center_arena,
            None,
            None,
            pres,
            p3,
            &peace,
        );
        assert!(
            sc_unfiltered - sc_peace >= 520,
            "score_arena must not pay capture bonus for a Peace-team city: unfiltered={sc_unfiltered}, peace={sc_peace}"
        );

        // End-to-end `choose()` check for both jtd=2 and jtd=3 when proposing Peace to ENEMY:
        // no returned order targets the Peace city hex (in world coords).
        let brain = ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard);
        let peace_scripted = vec![
            Order::ProposeTreaty {
                to: v.team_of(ENEMY),
                kind: legatum_core::diplomacy::TreatyKind::Peace,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            },
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
        ];
        let world_peace_hex = BTreeSet::from([city]);
        for spec in ["k=0,jt,jtd=2", "k=0,jt,jtd=3"] {
            let cfg = SearchConfig::parse(spec).unwrap();
            let (out, _ev) = choose(
                &brain,
                &cfg,
                &v,
                peace_scripted.clone(),
                &crate::OperationAllocation::default(),
            );
            assert!(
                !out.iter().any(|o| order_targets_hex(o, &world_peace_hex)),
                "{spec} end-to-end choose() must never target Peace city hex {city:?}: {out:?}"
            );
        }
    }

    #[test]
    fn safe_candidate_tracker_falls_back_when_top_raw_candidate_fails_stage3() {
        let p3 = TacticsProfile::from_depth(3);
        let hard = vec![Order::SkipUnit { unit: UnitId(1) }];
        let safe = vec![Order::MoveUnit {
            unit: UnitId(1),
            to: off(5, 5),
        }];
        let brittle = vec![Order::MoveUnit {
            unit: UnitId(1),
            to: off(6, 5),
        }];
        let hard_modes = [100, 100, 100, 100];
        let safe_modes = [220, 220, 220, 220]; // mean +120, passes Stage 3 cleanly
        let brittle_modes = [500, 500, 500, -120]; // higher mean (+245), collapses mode 3 (-220 < -60)

        let hard_score = 100;
        let safe_score = 220;
        let brittle_score = (345 * 3 - 120) / 4; // 228 > 220 (beats safe on raw score!)
        assert!(brittle_score > safe_score);

        let mut tracker = SafeCandidateTracker::new(p3, hard_score, hard_modes, 4);
        tracker.record(safe_score, &safe_modes, &safe, "safe_line");
        tracker.record(brittle_score, &brittle_modes, &brittle, "brittle_line");

        let (adopted, gain, final_sc, final_orders, final_name) =
            tracker.resolve(&hard, brittle_score, brittle.clone(), "brittle_line", |c| {
                if c == brittle {
                    confirm_adoption_v2(&hard_modes, &brittle_modes)
                } else {
                    confirm_adoption_v2(&hard_modes, &safe_modes)
                }
            });
        assert!(
            adopted,
            "SafeCandidateTracker must fall back to the confirmed safe candidate when top raw candidate fails Stage 3"
        );
        assert_eq!(final_orders, safe);
        assert_eq!(final_name, "safe_line");
        assert_eq!(final_sc, safe_score);
        assert_eq!(gain, 120);
    }

    #[test]
    fn jta_parse_label_and_rollout_continuation_reset() {
        use super::super::RolloutContinuation;

        let cfg = SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp").expect("valid jta config");
        assert!(cfg.joint_tactics);
        assert_eq!(cfg.joint_tactics_depth, 3);
        assert!(cfg.joint_tactics_air);
        assert!(cfg.label().contains("-jta"), "label={}", cfg.label());
        assert!(TacticsProfile::from_config(&cfg).air);

        let no_jta = SearchConfig::parse("k=0,jt,jtd=3,vf,wp").expect("valid jtd=3 config");
        assert!(!no_jta.joint_tactics_air);
        assert!(!no_jta.label().contains("-jta"));
        assert!(!TacticsProfile::from_config(&no_jta).air);

        // jta requires both jt and jtd>=1 (never silently ignored).
        assert!(SearchConfig::parse("k=0,jta").is_err());
        assert!(SearchConfig::parse("k=0,jt,jta").is_err());
        assert!(SearchConfig::parse("k=0,jt,jtd=0,jta").is_err());

        // Rollout continuations always reset joint_tactics_air to false.
        for rc in [
            RolloutContinuation::LegacyPlain,
            RolloutContinuation::MacroRefined,
            RolloutContinuation::FullNonRecursive,
        ] {
            if let Some(cont) = rc.continuation_search_config(cfg) {
                assert!(
                    !cont.joint_tactics_air,
                    "continuation {rc:?} must reset joint_tactics_air to false"
                );
            }
        }
    }

    fn real_jta_air_state() -> (GameState, CityId, CityId) {
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::cities::found_city;
        use legatum_core::{Faction, GameSetup};

        let mut setup = GameSetup::all_ai(888);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::India;
        setup.players[1].faction = Faction::India;
        setup.legacy_all_war = true;
        setup.barbarians = false;
        setup.width = 20;
        setup.height = 12;

        let mut state = blank_game(&setup, Map::new(20, 12, Terrain::Plains));
        state.turn = 140;
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        for t in [TechId::Flight, TechId::AirPower, TechId::Combustion] {
            state.player_mut(p0).techs.insert(t);
            state.player_mut(p1).techs.insert(t);
        }
        for i in 0..state.map.len() {
            state.player_mut(p0).explored.set(i);
            state.player_mut(p1).explored.set(i);
        }

        let s0 = spawn_unit(&mut state, p0, UnitKind::Settler, off(5, 6));
        found_city(&mut state, s0, &mut Vec::new()).expect("found own city");
        let own_cid = state
            .cities
            .values()
            .find(|c| c.owner == p0)
            .expect("own city")
            .id;
        state.cities.get_mut(&own_cid).unwrap().population = 4;

        let s1 = spawn_unit(&mut state, p1, UnitKind::Settler, off(11, 6));
        found_city(&mut state, s1, &mut Vec::new()).expect("found enemy city");
        let enemy_cid = state
            .cities
            .values()
            .find(|c| c.owner == p1)
            .expect("enemy city")
            .id;
        state.cities.get_mut(&enemy_cid).unwrap().population = 4;

        (state, own_cid, enemy_cid)
    }

    #[test]
    fn jta_damaged_fighter_rests_even_under_bomber_threat() {
        let (mut state, own, enemy) = real_jta_air_state();
        legatum_core::rules::air::base_new(&mut state, own, UnitKind::Fighter);
        legatum_core::rules::air::base_new(&mut state, enemy, UnitKind::Bomber);
        let plane = state.aircraft[0].id;
        for hp in [50, 20] {
            state.aircraft[0].hp = hp;
            assert_eq!(
                fast_air_orders_state(&state, PlayerId(0), Some(enemy), false),
                vec![Order::AirHeal { plane }]
            );
        }
    }

    #[test]
    fn jta_true_avoids_0hp_empty_city_overkill_and_redirects_bomber_to_threat() {
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let enemy_pos = state.cities[&enemy_cid].pos;
        state.cities.get_mut(&enemy_cid).unwrap().hp = 0;

        // Own Infantry adjacent ready to capture the empty 0-HP city, plus an enemy Infantry
        // beside it that threatens our capturer. Own Bomber sits in `own_cid` (6 hexes away).
        let u1 = spawn_unit(&mut state, p0, UnitKind::Infantry, off(10, 6));
        let u2 = spawn_unit(&mut state, p0, UnitKind::Infantry, off(10, 5));
        let foe_pos = off(11, 5);
        spawn_unit(&mut state, p1, UnitKind::Infantry, foe_pos);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Bomber);
        let bomber_id = state.aircraft[0].id;

        let view = legatum_core::player_view(&state, p0);
        let brain = ScriptedBrain::with_difficulty(Faction::India, 55, p0, AiDifficulty::Hard);
        let scripted = vec![
            Order::MoveUnit {
                unit: u1,
                to: enemy_pos,
            },
            Order::SkipUnit { unit: u2 },
        ];
        // Scripted air foolishly strikes the empty 0-HP city (pop-kill overkill!).
        let scripted_air = vec![Order::AirStrike {
            plane: bomber_id,
            target: enemy_pos,
        }];

        // 1. jta=false never emits AirStrike or touches held_planes.
        let cfg_off = SearchConfig::parse("k=0,jt,jtd=3").unwrap();
        let mut held_off = BTreeSet::new();
        let (out_off, _) = choose_with_air(
            &brain,
            &cfg_off,
            &view,
            scripted.clone(),
            &crate::OperationAllocation::default(),
            &scripted_air,
            &mut held_off,
        );
        assert!(!out_off.iter().any(|o| matches!(o, Order::AirStrike { .. })));
        assert!(held_off.is_empty());

        // 2. jta=true redirects the Bomber from the empty 0-HP city onto the live enemy threat!
        let cfg_on = SearchConfig::parse("k=0,jt,jtd=3,jta").unwrap();
        let mut held_on = BTreeSet::new();
        let (out_on_1, _) = choose_with_air(
            &brain,
            &cfg_on,
            &view,
            scripted.clone(),
            &crate::OperationAllocation::default(),
            &scripted_air,
            &mut held_on,
        );
        let mut held_on_2 = BTreeSet::new();
        let (out_on_2, _) = choose_with_air(
            &brain,
            &cfg_on,
            &view,
            scripted,
            &crate::OperationAllocation::default(),
            &scripted_air,
            &mut held_on_2,
        );
        assert_eq!(out_on_1, out_on_2, "jta must be deterministic");
        assert_eq!(held_on, held_on_2);
        assert!(
            out_on_1.contains(&Order::AirStrike {
                plane: bomber_id,
                target: foe_pos,
            }),
            "jta=true must redirect Bomber away from empty 0-HP city onto live threat {foe_pos:?}, got {out_on_1:?}, held={held_on:?}"
        );
    }

    #[test]
    fn jta_true_holds_fighter_on_guard_against_visible_enemy_bomber() {
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let own_pos = state.cities[&own_cid].pos;
        state.cities.get_mut(&own_cid).unwrap().hp = 25;

        // Wounded own Infantry defends low-HP `own_cid`, enemy Infantry threatens to capture it,
        // AND visible enemy Bomber sits in `enemy_cid` (6 hexes away, visible via forward Scout).
        // If our Fighter strikes ground instead of guarding, the enemy Bomber breaches `own_cid`
        // to 0 HP and the enemy Infantry captures the city; holding our Fighter on guard intercepts
        // the Bomber and saves the city!
        let gar = spawn_unit(&mut state, p0, UnitKind::Infantry, own_pos);
        state.units.get_mut(&gar).unwrap().hp = 35;
        spawn_unit(&mut state, p0, UnitKind::Scout, off(10, 6));
        let enemy_attacker_pos = off(6, 6);
        spawn_unit(&mut state, p1, UnitKind::Infantry, enemy_attacker_pos);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Fighter);
        let own_fighter = state.aircraft[0].id;
        legatum_core::rules::air::base_new(&mut state, enemy_cid, UnitKind::Bomber);

        let view = legatum_core::player_view(&state, p0);
        assert!(
            view.air_sightings
                .iter()
                .any(|s| s.owner == p1 && s.kind == UnitKind::Bomber),
            "test setup requires visible enemy Bomber in view.air_sightings"
        );

        let brain = ScriptedBrain::with_difficulty(Faction::India, 77, p0, AiDifficulty::Hard);
        let scripted = vec![Order::SkipUnit { unit: gar }];
        // Scripted air foolishly orders our Fighter to strike the ground Infantry instead of
        // guarding against the visible enemy Bomber!
        let scripted_air = vec![Order::AirStrike {
            plane: own_fighter,
            target: enemy_attacker_pos,
        }];
        let cfg_on = SearchConfig::parse("k=0,jt,jtd=3,jta").unwrap();
        let mut held = BTreeSet::new();
        let (out_on, _) = choose_with_air(
            &brain,
            &cfg_on,
            &view,
            scripted,
            &crate::OperationAllocation::default(),
            &scripted_air,
            &mut held,
        );
        assert!(
            held.contains(&own_fighter)
                && !out_on
                    .iter()
                    .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == own_fighter)),
            "jta=true must hold Fighter on guard against visible enemy Bomber, got out={out_on:?}, held={held:?}"
        );
    }

    #[test]
    fn jta_true_is_fog_safe_and_ignores_unseen_enemy_aircraft() {
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let own_pos = state.cities[&own_cid].pos;
        spawn_unit(&mut state, p0, UnitKind::Infantry, own_pos);
        spawn_unit(&mut state, p1, UnitKind::Infantry, off(6, 6));
        // Enemy Bomber in fogged `enemy_cid` (NO Scout near `enemy_cid` -> NOT in air_sightings!).
        legatum_core::rules::air::base_new(&mut state, enemy_cid, UnitKind::Bomber);

        let view = legatum_core::player_view(&state, p0);
        assert!(
            view.air_sightings.is_empty(),
            "fogged enemy hangar must not leak into view.air_sightings"
        );

        let theaters = find_theaters(&view, TacticsProfile::from_depth(3), &BTreeSet::new());
        let mut arena = Arena::from_view(&view, &theaters[0], 1, 6);
        let own_planes = arena.enrich_for_air(
            &view,
            &theaters[0],
            &[],
            &[],
            &BTreeSet::new(),
            (&BTreeSet::new(), &BTreeSet::new()),
        );
        assert!(own_planes.is_empty());
        assert!(
            arena.state.aircraft.is_empty(),
            "Arena must contain zero enemy aircraft when view.air_sightings is empty (zero fog cheating)"
        );
    }

    #[test]
    fn jta_offers_bombers_only_cap_policy_and_replays_cross_theater_strikes() {
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let enemy_pos = state.cities[&enemy_cid].pos;
        state.cities.get_mut(&enemy_cid).unwrap().hp = 60;

        spawn_unit(&mut state, p0, UnitKind::Infantry, off(10, 6));
        spawn_unit(&mut state, p0, UnitKind::Infantry, off(10, 5));
        // Distance 4 from `own_cid` (within BOTH Fighter range 5 and Bomber range 6).
        let foe_pos = off(9, 6);
        spawn_unit(&mut state, p1, UnitKind::Infantry, foe_pos);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Fighter);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Bomber);
        let fighter_id = state.aircraft[0].id;
        let bomber_id = state.aircraft[1].id;

        // 1. With Fighter + Bomber, `air_bombers` strikes with Bomber while keeping Fighter on CAP,
        //    and `air_city`/`air_threat` allow full combined-arms strikes priced by minimax rollouts.
        let view = legatum_core::player_view(&state, p0);
        let theaters = find_theaters(&view, TacticsProfile::from_depth(3), &BTreeSet::new());
        let mut arena = Arena::from_view(&view, &theaters[0], 1, 6);
        let own_planes = arena.enrich_for_air(
            &view,
            &theaters[0],
            &[],
            &[],
            &BTreeSet::new(),
            (&BTreeSet::new(), &BTreeSet::new()),
        );
        let policies = build_theater_air_policies(
            &arena,
            &view,
            &theaters[0],
            &own_planes,
            &[],
            &BTreeSet::new(),
        );
        let bombers_only = policies
            .iter()
            .find(|(name, _)| *name == "air_bombers")
            .expect("must offer air_bombers (Bombers strike, Fighters guard) policy");
        assert!(
            bombers_only
                .1
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == bomber_id)),
            "air_bombers must strike with Bomber: {:?}",
            bombers_only.1
        );
        assert!(
            !bombers_only
                .1
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == fighter_id)),
            "air_bombers must keep Fighter on CAP guard: {:?}",
            bombers_only.1
        );

        // 2. Cross-theater replay: an already-committed jta strike from an earlier theater whose
        //    target lies inside this arena is copied into `arena.state.aircraft` (NOT returned in
        //    `own_planes`) and translated by `fight_order_in` so `base_other` replays its damage.
        let mut used = BTreeSet::new();
        used.insert(bomber_id);
        let committed_strike = Order::AirStrike {
            plane: bomber_id,
            target: enemy_pos,
        };
        let mut arena2 = Arena::from_view(&view, &theaters[0], 1, 6);
        let own2 = arena2.enrich_for_air(
            &view,
            &theaters[0],
            &[],
            std::slice::from_ref(&committed_strike),
            &BTreeSet::new(),
            (&used, &BTreeSet::new()),
        );
        assert!(
            !own2.contains(&bomber_id) && own2.contains(&fighter_id),
            "already-used bomber must not be re-offered as controllable: {own2:?}"
        );
        assert!(
            arena2.state.aircraft.iter().any(|a| a.id == bomber_id),
            "already-used bomber striking inside window must be present in arena.state.aircraft"
        );
        assert!(
            matches!(
                arena2.fight_order_in(&committed_strike),
                Some(Order::AirStrike { plane, .. }) if plane == bomber_id
            ),
            "fight_order_in must translate cross-theater committed AirStrike for base_other replay"
        );

        // 3. Slot-0 (`air_scripted`) pinning: when ground orders change and slot 0 wins, the
        //    scored `scripted_air` strike is pinned into returned orders so `air.rs` cannot replan
        //    it differently after ground changes.
        let (mut state3, own_c3, enemy_c3) = real_jta_air_state();
        let enemy_pos3 = state3.cities[&enemy_c3].pos;
        state3.cities.get_mut(&enemy_c3).unwrap().hp = 25;
        let u1 = spawn_unit(&mut state3, p0, UnitKind::Infantry, off(10, 6));
        let u2 = spawn_unit(&mut state3, p0, UnitKind::Infantry, off(10, 5));
        legatum_core::rules::air::base_new(&mut state3, own_c3, UnitKind::Bomber);
        let b3 = state3.aircraft[0].id;
        let view3 = legatum_core::player_view(&state3, p0);
        let brain3 = ScriptedBrain::with_difficulty(Faction::India, 33, p0, AiDifficulty::Hard);
        let scripted3 = vec![Order::SkipUnit { unit: u1 }, Order::SkipUnit { unit: u2 }];
        let scripted_air3 = vec![Order::AirStrike {
            plane: b3,
            target: enemy_pos3,
        }];
        let cfg3 = SearchConfig::parse("k=0,jt,jtd=3,jta").unwrap();
        let mut held3 = BTreeSet::new();
        let (out3, _) = choose_with_air(
            &brain3,
            &cfg3,
            &view3,
            scripted3,
            &crate::OperationAllocation::default(),
            &scripted_air3,
            &mut held3,
        );
        assert!(
            out3.contains(&Order::AirStrike {
                plane: b3,
                target: enemy_pos3,
            }),
            "when ground orders change and slot 0 air_scripted wins, scored AirStrike must be pinned in returned orders: {out3:?}"
        );
        assert!(
            out3.iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, to } if (*unit == u1 || *unit == u2) && *to == enemy_pos3)),
            "ground unit must advance to capture the breached city: {out3:?}"
        );

        // 4. Cross-theater held Fighter passive CAP interception:
        //    Two theaters A (off(5,6)) and B (off(10,6)) separated by 5 hexes, with own Fighter
        //    based at B (distance 5 from A -> within A's inclusion range, guard radius 3 covering
        //    B) and a visible non-stealth enemy Bomber targeting B.
        //    - When Theater A holds the Fighter, Theater B's arena still includes it as a fixed
        //      passive defender (offering NO new orders for it) and resolves 1 interception.
        //    - Reversing theater order (Theater B holds the Fighter based at A/in guard radius)
        //      produces the same passive interception and zero new orders.
        //    - With 2 incoming enemy Bombers in core `play_tactical_turn`, only 1 interception
        //      occurs in ascending striker aircraft-ID order.
        {
            use legatum_core::rules::cities::found_city;
            use legatum_core::{Faction, GameSetup};

            let mut setup4 = GameSetup::all_ai(991);
            setup4.players.truncate(2);
            setup4.players[0].faction = Faction::India;
            setup4.players[1].faction = Faction::India;
            setup4.legacy_all_war = true;
            setup4.barbarians = false;
            setup4.width = 20;
            setup4.height = 12;

            let mut state4 = blank_game(&setup4, Map::new(20, 12, Terrain::Plains));
            state4.turn = 140;
            for t in [TechId::Flight, TechId::AirPower, TechId::Combustion] {
                state4.player_mut(p0).techs.insert(t);
                state4.player_mut(p1).techs.insert(t);
            }
            for i in 0..state4.map.len() {
                state4.player_mut(p0).explored.set(i);
                state4.player_mut(p1).explored.set(i);
            }
            // Theater A at off(5,6), Theater B at off(10,6) (5 hexes apart).
            let sa = spawn_unit(&mut state4, p0, UnitKind::Settler, off(5, 6));
            found_city(&mut state4, sa, &mut Vec::new()).expect("found city A");
            let cid_a = state4
                .cities
                .values()
                .find(|c| c.pos == off(5, 6))
                .unwrap()
                .id;
            let sb = spawn_unit(&mut state4, p0, UnitKind::Settler, off(10, 6));
            found_city(&mut state4, sb, &mut Vec::new()).expect("found city B");
            let cid_b = state4
                .cities
                .values()
                .find(|c| c.pos == off(10, 6))
                .unwrap()
                .id;
            // Enemy base at off(10, 1) (distance 5 from B, within Bomber range 6).
            let se = spawn_unit(&mut state4, p1, UnitKind::Settler, off(10, 1));
            found_city(&mut state4, se, &mut Vec::new()).expect("found enemy air base");
            let cid_e = state4
                .cities
                .values()
                .find(|c| c.pos == off(10, 1))
                .unwrap()
                .id;

            // Active Defend theaters at both A and B + Scout keeping `cid_e` visible.
            spawn_unit(&mut state4, p0, UnitKind::Infantry, off(5, 6));
            spawn_unit(&mut state4, p1, UnitKind::Infantry, off(4, 6));
            spawn_unit(&mut state4, p0, UnitKind::Infantry, off(10, 6));
            spawn_unit(&mut state4, p1, UnitKind::Infantry, off(11, 6));
            spawn_unit(&mut state4, p0, UnitKind::Scout, off(10, 2));

            // Own Fighter based at B (distance 5 from A -> inside A's reach+3 inclusion range,
            // distance 0 from B -> covers B with guard radius 3).
            legatum_core::rules::air::base_new(&mut state4, cid_b, UnitKind::Fighter);
            let held_f = state4.aircraft[0].id;
            legatum_core::rules::air::base_new(&mut state4, cid_e, UnitKind::Bomber);
            let eb1 = state4.aircraft[1].id;

            let view4 = legatum_core::player_view(&state4, p0);
            let theaters4 = find_theaters(&view4, TacticsProfile::from_depth(3), &BTreeSet::new());
            let theater_a = theaters4
                .iter()
                .find(|t| t.city == Some(cid_a))
                .expect("theater A");
            let theater_b = theaters4
                .iter()
                .find(|t| t.city == Some(cid_b))
                .expect("theater B");

            // Confirm Fighter at B is in Theater A's inclusion range.
            let mut arena_a_check = Arena::from_view(&view4, theater_a, 1, 6);
            let own_a = arena_a_check.enrich_for_air(
                &view4,
                theater_a,
                &[],
                &[],
                &BTreeSet::new(),
                (&BTreeSet::new(), &BTreeSet::new()),
            );
            assert!(
                own_a.contains(&held_f),
                "Fighter based at B (5 hexes from A) must be in Theater A's inclusion range"
            );

            // Theater A adopts a hold on `held_f` -> enrich Theater B with `used={held_f}, held={held_f}`.
            let mut used_f = BTreeSet::new();
            used_f.insert(held_f);
            let mut held_f_set = BTreeSet::new();
            held_f_set.insert(held_f);

            let check_passive_cap = |target_theater: &Theater, target_cid: CityId| {
                let mut arena_t = Arena::from_view(&view4, target_theater, 1, 6);
                let own_t = arena_t.enrich_for_air(
                    &view4,
                    target_theater,
                    &[],
                    &[],
                    &BTreeSet::new(),
                    (&used_f, &held_f_set),
                );
                assert!(
                    !own_t.contains(&held_f),
                    "held Fighter must NOT be re-offered as controllable in subsequent theater: {own_t:?}"
                );
                assert!(
                    arena_t.state.aircraft.iter().any(|a| a.id == held_f),
                    "held Fighter must be present as fixed passive interceptor in subsequent theater"
                );
                // Execute Turn 1 with visible enemy Bomber striking `target_cid` and NO order for `held_f`.
                let arena_eb = arena_t
                    .state
                    .aircraft
                    .iter()
                    .find(|a| {
                        arena_t
                            .state
                            .cities
                            .get(&a.city)
                            .is_some_and(|c| c.owner == p1)
                    })
                    .expect("enemy bomber in arena")
                    .id;
                let target_arena = arena_t.state.cities[&target_cid].pos;
                let city_hp_before = arena_t.state.cities[&target_cid].hp;
                let mut orders_map = BTreeMap::new();
                orders_map.insert(
                    p1,
                    vec![Order::AirStrike {
                        plane: arena_eb,
                        target: target_arena,
                    }],
                );
                let mut sim = arena_t.state.clone();
                play_tactical_turn(&mut sim, &orders_map);
                let fighter_unhurt = sim
                    .aircraft
                    .iter()
                    .find(|a| a.id == held_f)
                    .is_some_and(|a| a.hp == data::UNIT_HP);
                let bomber_fought = sim
                    .aircraft
                    .iter()
                    .find(|a| a.id == arena_eb)
                    .is_none_or(|a| a.hp < data::UNIT_HP);
                assert!(
                    fighter_unhurt && bomber_fought,
                    "held Fighter must intercept the Bomber without taking return fire"
                );
                assert_eq!(
                    sim.cities[&target_cid].hp, city_hp_before,
                    "intercepted enemy Bomber must deal zero damage to city"
                );
            };
            check_passive_cap(theater_b, cid_b);

            // Reversed order: place Fighter at A (distance 0 from A -> covers A; distance 5 from B
            // -> within B's inclusion range), hold in B, verify A resolves 1 passive interception
            // and offers no new orders.
            let mut state4_rev = state4.clone();
            // Enemy base at off(5, 1) (distance 5 from A, within Bomber range 6).
            let se_a = spawn_unit(&mut state4_rev, p1, UnitKind::Settler, off(5, 1));
            found_city(&mut state4_rev, se_a, &mut Vec::new()).expect("found enemy base near A");
            let cid_ea = state4_rev
                .cities
                .values()
                .find(|c| c.pos == off(5, 1))
                .unwrap()
                .id;
            spawn_unit(&mut state4_rev, p0, UnitKind::Scout, off(5, 2));
            // Move Fighter to A (distance 0 from A -> covers A; distance 5 from B -> in B's range).
            state4_rev
                .aircraft
                .iter_mut()
                .find(|a| a.id == held_f)
                .unwrap()
                .city = cid_a;
            legatum_core::rules::air::base_new(&mut state4_rev, cid_ea, UnitKind::Bomber);
            let view4_rev = legatum_core::player_view(&state4_rev, p0);
            let theaters_rev =
                find_theaters(&view4_rev, TacticsProfile::from_depth(3), &BTreeSet::new());
            let theater_a_rev = theaters_rev
                .iter()
                .find(|t| t.city == Some(cid_a))
                .expect("theater A rev");
            let mut arena_rev = Arena::from_view(&view4_rev, theater_a_rev, 1, 6);
            let own_rev = arena_rev.enrich_for_air(
                &view4_rev,
                theater_a_rev,
                &[],
                &[],
                &BTreeSet::new(),
                (&used_f, &held_f_set),
            );
            assert!(!own_rev.contains(&held_f));
            let arena_eb_rev = arena_rev
                .state
                .aircraft
                .iter()
                .find(|a| a.city == cid_ea)
                .expect("enemy bomber targeting A")
                .id;
            let a_hp_before = arena_rev.state.cities[&cid_a].hp;
            let mut orders_rev = BTreeMap::new();
            orders_rev.insert(
                p1,
                vec![Order::AirStrike {
                    plane: arena_eb_rev,
                    target: arena_rev.state.cities[&cid_a].pos,
                }],
            );
            let mut sim_rev = arena_rev.state.clone();
            play_tactical_turn(&mut sim_rev, &orders_rev);
            assert!(
                sim_rev
                    .aircraft
                    .iter()
                    .find(|a| a.id == held_f)
                    .is_some_and(|a| a.hp == data::UNIT_HP)
                    && sim_rev
                        .aircraft
                        .iter()
                        .find(|a| a.id == arena_eb_rev)
                        .is_none_or(|a| a.hp < data::UNIT_HP),
                "reversed theater order must also resolve passive Fighter interception"
            );
            assert_eq!(
                sim_rev.cities[&cid_a].hp, a_hp_before,
                "reversed theater interception must protect city A from enemy Bomber"
            );

            // Core 2-bomber single-interception invariant: with 2 incoming enemy Bombers (eb1 < eb2)
            // targeting B (submitted in reverse order eb2, eb1), core resolves ONLY 1 interception
            // against lower-ID `eb1` in ascending striker aircraft-ID order while `eb2` lands!
            let mut state_core = state4.clone();
            legatum_core::rules::air::base_new(&mut state_core, cid_e, UnitKind::Bomber);
            let eb2 = state_core.aircraft.last().unwrap().id;
            assert!(eb1 < eb2);
            let b_pos = state_core.cities[&cid_b].pos;
            let b_hp_before = state_core.cities[&cid_b].hp;
            let mut core_orders = BTreeMap::new();
            core_orders.insert(
                p1,
                vec![
                    Order::AirStrike {
                        plane: eb2,
                        target: b_pos,
                    },
                    Order::AirStrike {
                        plane: eb1,
                        target: b_pos,
                    },
                ],
            );
            play_tactical_turn(&mut state_core, &core_orders);
            let eb1_intercepted = state_core
                .aircraft
                .iter()
                .find(|a| a.id == eb1)
                .is_none_or(|a| a.hp < data::UNIT_HP);
            let eb2_unintercepted = state_core
                .aircraft
                .iter()
                .find(|a| a.id == eb2)
                .is_some_and(|a| a.hp == data::UNIT_HP);
            let fighter_unhurt = state_core
                .aircraft
                .iter()
                .find(|a| a.id == held_f)
                .is_some_and(|a| a.hp == data::UNIT_HP);
            assert!(
                eb1_intercepted && eb2_unintercepted && fighter_unhurt,
                "core must intercept ONLY lower-ID eb1 in ascending aircraft-ID order while eb2 lands unintercepted"
            );
            assert!(
                state_core.cities[&cid_b].hp < b_hp_before,
                "unintercepted second bomber eb2 must land its strike on city B"
            );
        }
    }

    #[test]
    fn jta_air_rs_excludes_held_and_preordered_planes_from_committed_drawing_drawn_by_and_rebase() {
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::cities::found_city;

        // Part A: `coverage::rebase` & `front_rebase` exclude both held and pre-ordered planes so
        // they never steal destination hangar slots.
        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let enemy_pos = state.cities[&enemy_cid].pos;

        let s_rear = spawn_unit(&mut state, p0, UnitKind::Settler, off(1, 6));
        found_city(&mut state, s_rear, &mut Vec::new()).expect("found rear city");
        let rear_cid = state
            .cities
            .values()
            .find(|c| c.owner == p0 && c.id != own_cid)
            .expect("rear city")
            .id;

        // Visible enemy Bomber at enemy_cid creates an active air front at `own_cid`.
        spawn_unit(&mut state, p0, UnitKind::Scout, off(10, 6));
        legatum_core::rules::air::base_new(&mut state, enemy_cid, UnitKind::Bomber);

        // Fill `own_cid` to `AIR_BASE_CAP - 1` with Biplanes (leaving exactly 1 free slot).
        for _ in 0..(data::AIR_BASE_CAP - 1) {
            legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Biplane);
        }
        // Two Fighters in `rear_cid`: F1 (lower id) is held/pre-ordered; F2 (higher id) is free.
        legatum_core::rules::air::base_new(&mut state, rear_cid, UnitKind::Fighter);
        legatum_core::rules::air::base_new(&mut state, rear_cid, UnitKind::Fighter);
        let f1 = state.aircraft[state.aircraft.len() - 2].id;
        let f2 = state.aircraft[state.aircraft.len() - 1].id;

        let view = legatum_core::player_view(&state, p0);
        let mut held = BTreeSet::new();
        held.insert(f1);
        let fp = crate::air::FrontPolicy {
            rebase: true,
            hold: 1,
            by_era: 2,
            ..crate::air::FrontPolicy::default()
        };
        let out = crate::air::air_orders_with_offense_floor_and_held(
            &view,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            fp.clone(),
            0,
            Some(&held),
        );
        assert!(
            !out.iter().any(|o| matches!(
                o,
                Order::Rebase { plane, .. } | Order::AirStrike { plane, .. } if *plane == f1
            )),
            "held Fighter F1 must not be rebased or tasked by air.rs: {out:?}"
        );
        assert!(
            out.iter().any(
                |o| matches!(o, Order::Rebase { plane, to } if *plane == f2 && *to == own_cid)
            ),
            "free Fighter F2 must get the sole front hangar slot (F1 must not steal it): {out:?}"
        );

        let out_pre = crate::air::air_orders_with_offense_floor_and_held(
            &view,
            true,
            true,
            &[Order::AirStrike {
                plane: f1,
                target: enemy_pos,
            }],
            100,
            true,
            true,
            true,
            fp,
            0,
            None,
        );
        assert!(
            !out_pre
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == f1)),
            "pre-ordered Fighter F1 must not be rebased by coverage::rebase: {out_pre:?}"
        );
        assert!(
            out_pre.iter().any(
                |o| matches!(o, Order::Rebase { plane, to } if *plane == f2 && *to == own_cid)
            ),
            "free Fighter F2 must still receive the sole front hangar slot when F1 is pre-ordered: {out_pre:?}"
        );

        // Part A2: Main `coverage::rebase` loop (non-guard Bombers with `FrontPolicy::default()`
        // so `front_rebase` does NOT run) excludes held and pre-ordered planes so they never
        // steal the sole free hangar slot.
        let (mut state_a2, own_a2, enemy_a2) = real_jta_air_state();
        let enemy_a2_pos = state_a2.cities[&enemy_a2].pos;
        let s_rear_a2 = spawn_unit(&mut state_a2, p0, UnitKind::Settler, off(1, 6));
        found_city(&mut state_a2, s_rear_a2, &mut Vec::new()).expect("found rear city");
        let rear_a2 = state_a2
            .cities
            .values()
            .find(|c| c.owner == p0 && c.id != own_a2)
            .expect("rear city")
            .id;
        spawn_unit(&mut state_a2, p0, UnitKind::Scout, off(10, 6));
        for _ in 0..(data::AIR_BASE_CAP - 1) {
            legatum_core::rules::air::base_new(&mut state_a2, own_a2, UnitKind::Biplane);
        }
        // Two Bombers in `rear_a2` (distance 10 from `enemy_a2`, out of Bomber range 6; rebasing
        // to `own_a2` puts them at distance 6 in strike range).
        legatum_core::rules::air::base_new(&mut state_a2, rear_a2, UnitKind::Bomber);
        legatum_core::rules::air::base_new(&mut state_a2, rear_a2, UnitKind::Bomber);
        let rb1 = state_a2.aircraft[state_a2.aircraft.len() - 2].id;
        let rb2 = state_a2.aircraft[state_a2.aircraft.len() - 1].id;
        let view_a2 = legatum_core::player_view(&state_a2, p0);
        // Non-vacuous control: nothing held -> lower-ID Bomber rb1 takes the sole slot in own_a2.
        let out_a2_ctrl = crate::air::air_orders_with_offense_floor_and_held(
            &view_a2,
            true,
            true,
            &[],
            0,
            true,
            false,
            true,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            out_a2_ctrl.contains(&Order::Rebase {
                plane: rb1,
                to: own_a2,
            }) && !out_a2_ctrl
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == rb2)),
            "non-vacuous control: unheld rb1 must take sole front slot in coverage::rebase: {out_a2_ctrl:?}"
        );
        // Holding rb1 lets rb2 take the sole slot in own_a2.
        let mut held_rb1 = BTreeSet::new();
        held_rb1.insert(rb1);
        let out_a2_held = crate::air::air_orders_with_offense_floor_and_held(
            &view_a2,
            true,
            true,
            &[],
            0,
            true,
            false,
            true,
            crate::air::FrontPolicy::default(),
            0,
            Some(&held_rb1),
        );
        assert!(
            !out_a2_held
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == rb1))
                && out_a2_held.contains(&Order::Rebase {
                    plane: rb2,
                    to: own_a2,
                }),
            "held Bomber rb1 must be skipped in coverage::rebase so rb2 takes own_a2: {out_a2_held:?}"
        );
        // Pre-ordering rb1 in ground_orders also lets rb2 take the sole slot in own_a2.
        let out_a2_pre = crate::air::air_orders_with_offense_floor_and_held(
            &view_a2,
            true,
            true,
            &[Order::AirStrike {
                plane: rb1,
                target: enemy_a2_pos,
            }],
            0,
            true,
            false,
            true,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            !out_a2_pre
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == rb1))
                && out_a2_pre.contains(&Order::Rebase {
                    plane: rb2,
                    to: own_a2,
                }),
            "pre-ordered Bomber rb1 must be skipped in coverage::rebase so rb2 takes own_a2: {out_a2_pre:?}"
        );

        // Part B: Held Bomber does NOT pollute `committed` for a free Bomber.
        let (mut state_b, own_b, enemy_b) = real_jta_air_state();
        // Put AirDefence on enemy_b so Bombers focus the two ground units below.
        state_b
            .cities
            .get_mut(&enemy_b)
            .unwrap()
            .buildings
            .insert(legatum_core::BuildingKind::AirDefence);
        spawn_unit(&mut state_b, p0, UnitKind::Scout, off(9, 6));
        let low_pos = off(10, 6);
        let low_foe = spawn_unit(&mut state_b, p1, UnitKind::Tank, low_pos);
        state_b.units.get_mut(&low_foe).unwrap().hp = 40;
        let hi_pos = off(10, 5);
        spawn_unit(&mut state_b, p1, UnitKind::Infantry, hi_pos);
        legatum_core::rules::air::base_new(&mut state_b, own_b, UnitKind::Bomber);
        legatum_core::rules::air::base_new(&mut state_b, own_b, UnitKind::Bomber);
        let b1 = state_b.aircraft[0].id;
        let b2 = state_b.aircraft[1].id;
        let view_b = legatum_core::player_view(&state_b, p0);
        // Non-vacuous control: without `held_b`, b1 strikes `low_pos` and commits enough damage
        // to make b2 switch to `hi_pos`.
        let out_b_ctrl = crate::air::air_orders_with_offense_floor_and_held(
            &view_b,
            true,
            true,
            &[],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            out_b_ctrl.contains(&Order::AirStrike {
                plane: b1,
                target: low_pos,
            }) && out_b_ctrl.contains(&Order::AirStrike {
                plane: b2,
                target: hi_pos,
            }),
            "non-vacuous control: unheld b1 must take low_pos so b2 spills to hi_pos: {out_b_ctrl:?}"
        );
        let mut held_b = BTreeSet::new();
        held_b.insert(b1);
        let out_b = crate::air::air_orders_with_offense_floor_and_held(
            &view_b,
            true,
            true,
            &[],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            Some(&held_b),
        );
        assert!(
            !out_b
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == b1)),
            "held Bomber b1 must not strike: {out_b:?}"
        );
        assert!(
            out_b.contains(&Order::AirStrike {
                plane: b2,
                target: low_pos,
            }),
            "free Bomber b2 must still finish low-HP Tank (held b1 must not pollute committed): {out_b:?}"
        );

        // Part C: `drawing` excludes held/pre-ordered follower Bombers, AND `drawn_by` honors
        // aircraft-ID resolution order (a higher-ID pre-ordered JetBomber cannot mark Air Defence
        // as drawn for a lower-ID free JetBomber, whereas a lower-ID pre-ordered JetBomber DOES
        // mark Air Defence as drawn for a higher-ID free JetBomber).
        // Use level-2 JetBombers so `air_defence.loss_chance < 100` and `consider` genuinely
        // evaluates `drawing()`.
        let (mut state_c, own_c, enemy_c) = real_jta_air_state();
        state_c.player_mut(p0).techs.insert(TechId::JetEngines);
        let enemy_c_pos = state_c.cities[&enemy_c].pos;
        state_c
            .cities
            .get_mut(&enemy_c)
            .unwrap()
            .buildings
            .insert(legatum_core::BuildingKind::AirDefence);
        spawn_unit(&mut state_c, p0, UnitKind::Scout, off(10, 6));
        legatum_core::rules::air::base_new(&mut state_c, own_c, UnitKind::JetBomber);
        legatum_core::rules::air::base_new(&mut state_c, own_c, UnitKind::JetBomber);
        let lo_b = state_c.aircraft[0].id;
        let hi_b = state_c.aircraft[1].id;
        assert!(lo_b < hi_b);
        let mut view_c = legatum_core::player_view(&state_c, p0);
        for a in &mut view_c.aircraft {
            a.level = 2;
        }

        // Non-vacuous control: with nothing held, `lo_b` draws Air Defence because `hi_b` follows,
        // and BOTH `lo_b` and `hi_b` strike `enemy_c_pos`!
        let out_c_ctrl = crate::air::air_orders_with_offense_floor_and_held(
            &view_c,
            true,
            true,
            &[],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            out_c_ctrl.contains(&Order::AirStrike {
                plane: lo_b,
                target: enemy_c_pos,
            }) && out_c_ctrl.contains(&Order::AirStrike {
                plane: hi_b,
                target: enemy_c_pos,
            }),
            "non-vacuous control: with nothing held, both level-2 JetBombers must strike past Air Defence: {out_c_ctrl:?}"
        );

        // C1: `hi_b` is held -> `lo_b` is effectively a lone JetBomber facing Air Defence, so
        // `drawing` must count 0 unexcluded followers and emit NO strikes!
        let mut held_hi = BTreeSet::new();
        held_hi.insert(hi_b);
        let out_c1 = crate::air::air_orders_with_offense_floor_and_held(
            &view_c,
            true,
            true,
            &[],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            Some(&held_hi),
        );
        assert!(
            !out_c1.iter().any(|o| matches!(o, Order::AirStrike { .. })),
            "lone free JetBomber lo_b must not draw Air Defence when follower hi_b is held: {out_c1:?}"
        );

        // C2: `hi_b` (HIGHER ID) is pre-ordered to strike `enemy_c_pos` -> because core resolves
        // strikes in aircraft ID order, `lo_b` strikes BEFORE `hi_b`, so Air Defence is NOT yet
        // drawn for `lo_b` (and `hi_b` is excluded from `drawing` followers).
        let out_c2 = crate::air::air_orders_with_offense_floor_and_held(
            &view_c,
            true,
            true,
            &[Order::AirStrike {
                plane: hi_b,
                target: enemy_c_pos,
            }],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            !out_c2.iter().any(
                |o| matches!(o, Order::AirStrike { plane, target } if *plane == lo_b && *target == enemy_c_pos)
            ),
            "higher-ID pre-ordered hi_b must NOT mark Air Defence as already drawn for lower-ID lo_b: {out_c2:?}"
        );

        // C3: `lo_b` (LOWER ID) is pre-ordered to strike `enemy_c_pos` -> `lo_b` draws Air Defence
        // BEFORE `hi_b` resolves, so `hi_b` lands cleanly past Air Defence!
        let out_c3 = crate::air::air_orders_with_offense_floor_and_held(
            &view_c,
            true,
            true,
            &[Order::AirStrike {
                plane: lo_b,
                target: enemy_c_pos,
            }],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            out_c3.contains(&Order::AirStrike {
                plane: hi_b,
                target: enemy_c_pos,
            }),
            "lower-ID pre-ordered lo_b MUST mark Air Defence drawn so higher-ID hi_b strikes cleanly: {out_c3:?}"
        );

        // C4: Mixed aircraft-ID displaced pre-ordered strike (`L < M < H`):
        // Pre-order `M` alone at a walled Air-Defence city whose HP equals one unopposed `M` hit;
        // keep `L` and `H` free (all level-2 JetBombers, using a second own base for the 3rd plane).
        // `L` draws Air Defence because `H` follows, displacing `M` so `M` now lands unopposed ->
        // `M`'s damage is credited ONCE into `committed`, so `H` emits NO wasted strike!
        let (mut state_c4, own_c4, enemy_c4) = real_jta_air_state();
        state_c4.player_mut(p0).techs.insert(TechId::JetEngines);
        let enemy_c4_pos = state_c4.cities[&enemy_c4].pos;
        let s_own2 = spawn_unit(&mut state_c4, p0, UnitKind::Settler, off(5, 3));
        found_city(&mut state_c4, s_own2, &mut Vec::new()).expect("found second air base");
        let own_c4_b = state_c4
            .cities
            .values()
            .find(|c| c.owner == p0 && c.id != own_c4)
            .expect("second air base")
            .id;
        {
            let ec = state_c4.cities.get_mut(&enemy_c4).unwrap();
            ec.buildings.insert(legatum_core::BuildingKind::AirDefence);
            ec.buildings.insert(legatum_core::BuildingKind::Walls);
        }
        spawn_unit(&mut state_c4, p0, UnitKind::Scout, off(10, 6));
        legatum_core::rules::air::base_new(&mut state_c4, own_c4, UnitKind::JetBomber);
        legatum_core::rules::air::base_new(&mut state_c4, own_c4, UnitKind::JetBomber);
        legatum_core::rules::air::base_new(&mut state_c4, own_c4_b, UnitKind::JetBomber);
        let l_b = state_c4.aircraft[0].id;
        let m_b = state_c4.aircraft[1].id;
        let h_b = state_c4.aircraft[2].id;
        assert!(l_b < m_b && m_b < h_b);

        let mut view_c4 = legatum_core::player_view(&state_c4, p0);
        for a in &mut view_c4.aircraft {
            a.level = 2;
        }
        let m_unopposed_dmg =
            legatum_core::forecast::forecast_air_strike(&view_c4, m_b, enemy_c4_pos)
                .expect("M forecast")
                .expected_damage_to_defender;
        assert!(
            m_unopposed_dmg >= data::CITY_HP,
            "one unopposed level-2 JetBomber hit must finish enemy_c4: {m_unopposed_dmg}"
        );

        // Non-vacuous control: when `M` is held (not pre-ordered), `L` draws Air Defence because
        // `H` follows, and `H` strikes `enemy_c4` (since `committed` is 0).
        let mut held_m = BTreeSet::new();
        held_m.insert(m_b);
        let out_c4_ctrl = crate::air::air_orders_with_offense_floor_and_held(
            &view_c4,
            true,
            true,
            &[],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            Some(&held_m),
        );
        assert!(
            out_c4_ctrl.contains(&Order::AirStrike {
                plane: l_b,
                target: enemy_c4_pos,
            }) && out_c4_ctrl.contains(&Order::AirStrike {
                plane: h_b,
                target: enemy_c4_pos,
            }),
            "non-vacuous control: without M's pre-ordered damage, both L and H must strike: {out_c4_ctrl:?}"
        );

        // Displaced pre-ordered M: `M` is pre-ordered at `enemy_c4_pos`, `L` and `H` are free.
        // `L` draws Air Defence because `H` follows -> displacing `M` so `M` now lands unopposed ->
        // `M`'s damage is credited once into `committed` -> `remaining == 0` -> `H` emits NO strike!
        let out_c4 = crate::air::air_orders_with_offense_floor_and_held(
            &view_c4,
            true,
            true,
            &[Order::AirStrike {
                plane: m_b,
                target: enemy_c4_pos,
            }],
            0,
            false,
            false,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            out_c4.contains(&Order::AirStrike {
                plane: l_b,
                target: enemy_c4_pos,
            }),
            "L must draw Air Defence because free follower H exists: {out_c4:?}"
        );
        assert!(
            !out_c4
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == h_b)),
            "displaced pre-ordered M's damage must be credited once into committed so H emits NO strike: {out_c4:?}"
        );

        // Part D: `prize_guard_value` sees chained `ground_orders + orders`: when lower-ID Fighter
        // `pf1` is pre-ordered to strike in `ground_orders`, it no longer counts as covering the
        // capital, so higher-ID Fighter `pf2` must stay on guard instead of striking.
        let (mut state_d, own_d, enemy_d) = real_jta_air_state();
        spawn_unit(&mut state_d, p0, UnitKind::Scout, off(10, 6));
        let foe_d_pos = off(8, 6);
        spawn_unit(&mut state_d, p1, UnitKind::Infantry, foe_d_pos);
        // Sighted enemy Bomber proves Flight is known, activating `prize_guard_value` (300) on our
        // capital `own_d` (distance 6 from `enemy_d`, within Bomber range).
        legatum_core::rules::air::base_new(&mut state_d, enemy_d, UnitKind::Bomber);
        legatum_core::rules::air::base_new(&mut state_d, own_d, UnitKind::Fighter);
        legatum_core::rules::air::base_new(&mut state_d, own_d, UnitKind::Fighter);
        let pf1 = state_d.aircraft[1].id;
        let pf2 = state_d.aircraft[2].id;
        let view_d = legatum_core::player_view(&state_d, p0);
        // Non-vacuous control: with neither Fighter pre-ordered, `pf1` guards the capital (value <=
        // 300), so `pf2` sees the capital already covered by `pf1` and strikes `foe_d_pos`!
        let out_d_ctrl = crate::air::air_orders_with_offense_floor_and_held(
            &view_d,
            true,
            true,
            &[],
            0,
            false,
            true,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            !out_d_ctrl
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == pf1))
                && out_d_ctrl.contains(&Order::AirStrike {
                    plane: pf2,
                    target: foe_d_pos,
                }),
            "non-vacuous control: pf1 guards capital so pf2 strikes foe_d_pos: {out_d_ctrl:?}"
        );
        // When `pf1` is pre-ordered to strike in `ground_orders`, `prize_guard_value` must see
        // `pf1` is busy and keep `pf2` on CAP guard over the capital!
        let out_d_pre = crate::air::air_orders_with_offense_floor_and_held(
            &view_d,
            true,
            true,
            &[Order::AirStrike {
                plane: pf1,
                target: foe_d_pos,
            }],
            0,
            false,
            true,
            false,
            crate::air::FrontPolicy::default(),
            0,
            None,
        );
        assert!(
            !out_d_pre
                .iter()
                .any(|o| matches!(o, Order::AirStrike { plane, .. } if *plane == pf2)),
            "with pf1 pre-ordered in ground_orders, prize_guard_value must hold pf2 on capital guard: {out_d_pre:?}"
        );
    }

    #[test]
    fn jta_shot_ok_for_blocks_ranged_shots_into_fogged_observed_threats() {
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, _enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let own_pos = state.cities[&own_cid].pos;
        // RocketArtillery has range 3 so distance-3 `fog_foe_pos` is strictly in range and clear
        // of terrain blockers; ONLY the `require_visible` gate should reject it!
        let r_art = spawn_unit(&mut state, p0, UnitKind::RocketArtillery, own_pos);
        // Visible foe 2 tiles east (puts an AirRecon at off(7,6) with radius 2 in the arena!).
        let vis_foe_pos = off(7, 6);
        spawn_unit(&mut state, p1, UnitKind::Infantry, vis_foe_pos);
        // Remembered-but-currently-fogged foe at off(8,6) (distance 3: within RocketArtillery
        // range 3 and within AirRecon radius 2 of off(7,6), but NOT visible in real `view`!).
        let fog_foe_pos = off(8, 6);
        let fog_foe = spawn_unit(&mut state, p1, UnitKind::Infantry, fog_foe_pos);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Bomber);

        let mut view = legatum_core::player_view(&state, p0);
        // Hide off(8,6) in fog and expose `fog_foe` only as an `observed_threats` entry.
        let (fc, fr) = fog_foe_pos.to_offset();
        view.tiles[(fr * view.width + fc) as usize].visible = false;
        view.units.retain(|u| u.id != fog_foe);
        view.observed_threats
            .push(legatum_core::state::ThreatObservation {
                unit: fog_foe,
                owner: p1,
                kind: UnitKind::Infantry,
                pos: fog_foe_pos,
                seen_turn: view.turn,
            });

        let theaters = find_theaters(&view, TacticsProfile::from_depth(3), &BTreeSet::new());
        let mut arena = Arena::from_view(&view, &theaters[0], 1, 6);
        let _ = arena.enrich_for_air(
            &view,
            &theaters[0],
            &[],
            &[],
            &BTreeSet::new(),
            (&BTreeSet::new(), &BTreeSet::new()),
        );
        let fog_shot = Order::RangedAttack {
            unit: r_art,
            target: arena.to_arena(fog_foe_pos).unwrap(),
        };
        assert!(
            arena.shot_ok_for(&view, &fog_shot, false),
            "non-vacuous precondition: RocketArtillery range 3 + clear LOS must pass when require_visible=false"
        );
        assert!(
            !arena.shot_ok_for(&view, &fog_shot, true),
            "under profile.air (require_visible=true), shot_ok_for must reject ranged attacks targeting fogged tiles"
        );
        let vis_shot = Order::RangedAttack {
            unit: r_art,
            target: arena.to_arena(vis_foe_pos).unwrap(),
        };
        assert!(
            arena.shot_ok_for(&view, &vis_shot, true),
            "shot_ok_for must allow ranged attacks targeting visible tiles"
        );
    }

    #[test]
    fn jta_save_reload_opponent_memory_determinism() {
        use crate::Brain;
        use legatum_core::game::spawn_unit;

        let (mut state, own_cid, enemy_cid) = real_jta_air_state();
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let own_pos = state.cities[&own_cid].pos;
        state.cities.get_mut(&own_cid).unwrap().hp = 25;
        let gar = spawn_unit(&mut state, p0, UnitKind::Infantry, own_pos);
        state.units.get_mut(&gar).unwrap().hp = 35;
        spawn_unit(&mut state, p0, UnitKind::Scout, off(10, 6));
        spawn_unit(&mut state, p1, UnitKind::Infantry, off(6, 6));
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Fighter);
        legatum_core::rules::air::base_new(&mut state, own_cid, UnitKind::Bomber);
        legatum_core::rules::air::base_new(&mut state, enemy_cid, UnitKind::Bomber);

        let view = legatum_core::player_view(&state, p0);
        let cfg = SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp").unwrap();

        let mut live = ScriptedBrain::with_difficulty(Faction::India, 91, p0, AiDifficulty::Hard)
            .with_search(cfg);
        let live_orders = live.plan(&view);

        // Save/reload round-trip: fresh brain with restored opponent_memory produces identical
        // orders on the same turn (no stale `jta_held_planes` leakage across reload/replan).
        let saved_mem = live.opponent_memory().expect("hard opponent memory");
        let mut reloaded =
            ScriptedBrain::with_difficulty(Faction::India, 91, p0, AiDifficulty::Hard)
                .with_search(cfg);
        reloaded.restore_opponent_memory(saved_mem);
        let reloaded_orders = reloaded.plan(&view);

        assert_eq!(
            live_orders, reloaded_orders,
            "jta orders must be bit-identical across save/reload opponent_memory restore"
        );
    }

    fn place_test_city(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
        let s = legatum_core::game::spawn_unit(state, owner, UnitKind::Settler, pos);
        legatum_core::rules::cities::found_city(state, s, &mut Vec::new()).expect("found city");
        state
            .cities
            .values()
            .find(|c| c.owner == owner && c.pos == pos)
            .expect("founded city")
            .id
    }

    fn set_test_war(state: &mut GameState, a: legatum_core::TeamId, b: legatum_core::TeamId) {
        let dip = state.diplomacy.as_mut().expect("diplomacy enabled");
        dip.meet(a, b);
        if let Some(rel) = dip.relations.iter_mut().find(|r| r.between(a, b)) {
            rel.state = legatum_core::diplomacy::RelationState::War;
        } else {
            dip.relations.push(legatum_core::diplomacy::Relation {
                a,
                b,
                state: legatum_core::diplomacy::RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 0,
                security: None,
                war_id: None,
                declarers: vec![],
            });
        }
    }

    #[test]
    fn swiss_alpine_passes_reachable_empty_hexes_roads_and_core_step_cost_parity() {
        use legatum_core::experiments::FactionRule;
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, rules::validate_orders, view::player_view};

        let (start, peak, beyond, city) = (off(5, 6), off(6, 6), off(7, 6), off(8, 6));
        let make_state = |faction: Faction, alpine_off: bool, roaded: bool, kind: UnitKind| {
            let mut setup = GameSetup::all_ai(43);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            setup.players[1].faction = Faction::Germany;
            if alpine_off {
                setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(FactionRule::SwissAlpinePasses);
            }
            let mut map = Map::new(20, 14, Terrain::Ocean);
            for (h, terrain) in [
                (start, Terrain::Plains),
                (peak, Terrain::Mountains),
                (beyond, Terrain::Plains),
                (city, Terrain::Plains),
            ] {
                map.get_mut(h).unwrap().terrain = terrain;
            }
            if roaded {
                map.get_mut(peak).unwrap().road = legatum_core::roads::NODE;
                map.roaded = true;
            }
            let mut state = blank_game(&setup, map);
            state.turn = 20;
            let cid = place_test_city(&mut state, PlayerId(1), city);
            let uid = spawn_unit(&mut state, PlayerId(0), kind, start);
            for i in 0..state.map.len() {
                state.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut state);
            (state, cid, uid)
        };

        let eval_reach = |state: &GameState, cid: CityId, uid: UnitId| {
            let view = player_view(state, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, 7, ARENA_WINDOW);
            let av = player_view(&arena.state, PlayerId(0));
            let u = av.units.iter().find(|u| u.id == uid).unwrap();
            let moves = data::unit_moves_for(state.player(PlayerId(0)).faction, u.kind).max(1);
            let dist_real: BTreeMap<Hex, i32> = reachable_empty_hexes(&arena, &av, &view, u, moves)
                .into_iter()
                .map(|(h, c)| (arena.to_real(h), c))
                .collect();
            let pres = PreservationWeights::from_decisions(&crate::DecisionParams::default());
            let skip = Order::SkipUnit { unit: uid };
            let portfolio: Vec<Order> = unit_portfolio(
                &arena,
                &av,
                &view,
                uid,
                &theater,
                &skip,
                false,
                pres,
                TacticsProfile::from_depth(3),
                &BTreeSet::new(),
            )
            .into_iter()
            .map(|o| arena.order_out(&o))
            .collect();
            (dist_real, portfolio)
        };

        // 1. Enabled Alpine Passes, unroaded Mountain: Spearman pays Hills cost (2), Horseman crosses.
        let (state_sw, cid, uid) =
            make_state(Faction::Switzerland, false, false, UnitKind::Spearman);
        let (dist_sw, port_sw) = eval_reach(&state_sw, cid, uid);
        let core_step = state_sw
            .unit_step_cost_from(&state_sw.units[&uid], start, peak)
            .expect("Swiss enters unroaded Mountains");
        assert_eq!(core_step, 2);
        assert_eq!(dist_sw.get(&peak), Some(&core_step));
        assert!(!dist_sw.contains_key(&beyond));
        assert!(
            port_sw.contains(&Order::MoveUnit {
                unit: uid,
                to: peak
            }),
            "Swiss Spearman portfolio must include unroaded Mountain advance: {port_sw:?}"
        );
        for o in &port_sw {
            assert!(
                validate_orders(&state_sw, PlayerId(0), std::slice::from_ref(o)).is_empty(),
                "invalid portfolio order {o:?}"
            );
        }
        let mut sim = state_sw.clone();
        play_tactical_turn(
            &mut sim,
            &BTreeMap::from([(
                PlayerId(0),
                vec![Order::MoveUnit {
                    unit: uid,
                    to: peak,
                }],
            )]),
        );
        assert_eq!(sim.units[&uid].pos, peak);

        let (state_horse, cid_h, uid_h) =
            make_state(Faction::Switzerland, false, false, UnitKind::Horseman);
        let (dist_h, port_h) = eval_reach(&state_horse, cid_h, uid_h);
        assert_eq!(dist_h.get(&peak), Some(&2));
        assert_eq!(dist_h.get(&beyond), Some(&3));
        assert!(
            validate_orders(
                &state_horse,
                PlayerId(0),
                &[Order::MoveUnit {
                    unit: uid_h,
                    to: beyond
                }]
            )
            .is_empty()
        );
        assert!(
            port_h.contains(&Order::MoveUnit {
                unit: uid_h,
                to: beyond
            }),
            "Swiss Horseman should cross unroaded Mountain in one turn: {port_h:?}"
        );

        // 2. Enabled Alpine Passes, roaded Mountain: Spearman pays cost 1 and reaches `beyond` (cost 2).
        let (state_rd, cid_r, uid_r) =
            make_state(Faction::Switzerland, false, true, UnitKind::Spearman);
        let (dist_rd, port_rd) = eval_reach(&state_rd, cid_r, uid_r);
        let core_rd_step = state_rd
            .unit_step_cost_from(&state_rd.units[&uid_r], start, peak)
            .expect("Swiss enters roaded Mountains");
        assert_eq!(core_rd_step, 1);
        assert_eq!(dist_rd.get(&peak), Some(&1));
        assert_eq!(dist_rd.get(&beyond), Some(&2));
        assert!(
            port_rd.contains(&Order::MoveUnit {
                unit: uid_r,
                to: beyond
            }),
            "Swiss Spearman must cross roaded Mountain to `beyond`: {port_rd:?}"
        );
        for o in &port_rd {
            assert!(
                validate_orders(&state_rd, PlayerId(0), std::slice::from_ref(o)).is_empty(),
                "invalid roaded portfolio order {o:?}"
            );
        }
        let mut sim_rd = state_rd.clone();
        play_tactical_turn(
            &mut sim_rd,
            &BTreeMap::from([(
                PlayerId(0),
                vec![Order::MoveUnit {
                    unit: uid_r,
                    to: beyond,
                }],
            )]),
        );
        assert_eq!(sim_rd.units[&uid_r].pos, beyond);

        // 3. Disabled Alpine Passes (unroaded & roaded): neither peak nor beyond is reachable.
        for roaded in [false, true] {
            let (st, c, u) = make_state(Faction::Switzerland, true, roaded, UnitKind::Spearman);
            let (dist, port) = eval_reach(&st, c, u);
            assert!(!dist.contains_key(&peak), "roaded={roaded}: {dist:?}");
            assert!(!dist.contains_key(&beyond), "roaded={roaded}: {dist:?}");
            assert!(
                !port.iter().any(
                    |o| matches!(o, Order::MoveUnit { to, .. } if *to == peak || *to == beyond)
                ),
                "disabled Alpine Passes must never propose mountain move: {port:?}"
            );
        }

        // 4. Non-Swiss exclusion (Germany, unroaded & roaded): neither peak nor beyond is reachable.
        for roaded in [false, true] {
            let (st, c, u) = make_state(Faction::Germany, false, roaded, UnitKind::Spearman);
            let (dist, port) = eval_reach(&st, c, u);
            assert!(!dist.contains_key(&peak), "roaded={roaded}: {dist:?}");
            assert!(!dist.contains_key(&beyond), "roaded={roaded}: {dist:?}");
            assert!(
                !port.iter().any(
                    |o| matches!(o, Order::MoveUnit { to, .. } if *to == peak || *to == beyond)
                ),
                "non-Swiss must never propose mountain move: {port:?}"
            );
        }
    }

    #[test]
    fn arena_from_view_preserves_remembered_swiss_mountain_threat_and_drops_illegal() {
        use legatum_core::experiments::FactionRule;
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, TeamId, view::player_view};

        let (own_pos, enemy_city_pos, threat_pos) = (off(5, 6), off(9, 6), off(7, 6));
        let has_remembered = |enemy_faction: Faction,
                              alpine_off: bool,
                              threat_terrain: Terrain,
                              neutral_owner: bool,
                              knows_currency: bool|
         -> bool {
            let mut setup = GameSetup::all_ai(44);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, false, false);
            setup.players.truncate(3);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = enemy_faction;
            setup.players[2].faction = Faction::India;
            if alpine_off {
                setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(FactionRule::SwissAlpinePasses);
            }
            let mut map = Map::new(20, 14, Terrain::Plains);
            map.get_mut(threat_pos).unwrap().terrain = threat_terrain;
            if neutral_owner {
                map.get_mut(threat_pos).unwrap().owner = Some(PlayerId(2));
            }
            let mut state = blank_game(&setup, map);
            state.turn = 25;
            set_test_war(&mut state, TeamId(0), TeamId(1));
            if knows_currency {
                state
                    .player_mut(PlayerId(0))
                    .techs
                    .insert(legatum_core::data::EMBARK_TECH);
                state
                    .player_mut(PlayerId(1))
                    .techs
                    .insert(legatum_core::data::EMBARK_TECH);
            }
            let ecid = place_test_city(&mut state, PlayerId(1), enemy_city_pos);
            let uid = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, own_pos);
            legatum_core::visibility::update_explored(&mut state);

            let mut view = player_view(&state, PlayerId(0));
            let (tc, tr) = threat_pos.to_offset();
            let idx = (tr * view.width + tc) as usize;
            view.tiles[idx].explored = true;
            view.tiles[idx].terrain = Some(threat_terrain);
            view.tiles[idx].visible = false;
            view.observed_threats
                .push(legatum_core::state::ThreatObservation {
                    unit: UnitId(77),
                    owner: PlayerId(1),
                    kind: UnitKind::Spearman,
                    pos: threat_pos,
                    seen_turn: view.turn,
                });

            let theater = Theater {
                kind: TheaterKind::Attack,
                center: enemy_city_pos,
                city: Some(ecid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, 9, ARENA_WINDOW);
            arena.state.units.contains_key(&UnitId(77))
        };

        assert!(
            has_remembered(
                Faction::Switzerland,
                false,
                Terrain::Mountains,
                false,
                false
            ),
            "remembered enemy Swiss unit on open Mountains must survive Arena::from_view"
        );
        assert!(
            !has_remembered(Faction::Switzerland, true, Terrain::Mountains, false, false),
            "disabled SwissAlpinePasses must drop remembered mountain threat"
        );
        assert!(
            !has_remembered(Faction::Germany, false, Terrain::Mountains, false, false),
            "non-Swiss enemy remembered on Mountains must be dropped"
        );
        assert!(
            !has_remembered(Faction::Switzerland, false, Terrain::Mountains, true, false),
            "closed neutral Mountains must remain Ocean and drop remembered Swiss threat"
        );
        assert!(
            !has_remembered(Faction::Germany, false, Terrain::Coast, false, false),
            "pre-Currency Coast remembered threat must stay dropped"
        );
        assert!(
            !has_remembered(Faction::Germany, false, Terrain::Coast, false, true),
            "post-Currency Coast remembered threat must stay dropped (zero non-Swiss drift)"
        );
        assert!(
            !has_remembered(Faction::Switzerland, false, Terrain::Coast, false, true),
            "post-Currency Swiss Coast remembered threat must stay dropped"
        );
    }

    #[test]
    fn swiss_alpine_passes_continuations_cover_ranged_melee_retreat_and_enemy_precompute_foes() {
        use legatum_core::experiments::FactionRule;
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, rules::validate_orders};

        // Advance layout: mover at (5,6) -> peak Mountains (6,6) -> (7,6) -> enemy city (9,6).
        // All other tiles are Ocean so the Mountain pass is the ONLY step closer to the city.
        let (start, peak, mid, city_pos) = (off(5, 6), off(6, 6), off(7, 6), off(9, 6));
        let build_advance_state = |mover_faction: Faction, alpine_off: bool, kind: UnitKind| {
            let mut setup = GameSetup::all_ai(45);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = mover_faction;
            setup.players[1].faction = Faction::Germany;
            if alpine_off {
                setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(FactionRule::SwissAlpinePasses);
            }
            let mut map = Map::new(20, 14, Terrain::Ocean);
            for (h, t) in [
                (start, Terrain::Plains),
                (peak, Terrain::Mountains),
                (mid, Terrain::Plains),
                (city_pos, Terrain::Plains),
            ] {
                map.get_mut(h).unwrap().terrain = t;
            }
            let mut state = blank_game(&setup, map);
            state.turn = 25;
            let cid = place_test_city(&mut state, PlayerId(1), city_pos);
            let uid = spawn_unit(&mut state, PlayerId(0), kind, start);
            (state, cid, uid)
        };

        // Sites 2 & 4: out-of-range healthy Archer stepping onto Mountain pass (deep & v2).
        for (faction, alpine_off, expect_step) in [
            (Faction::Switzerland, false, true),
            (Faction::Switzerland, true, false),
            (Faction::Germany, false, false),
        ] {
            let (st, cid, uid) = build_advance_state(faction, alpine_off, UnitKind::Archer);
            let deep_orders = fast_tactical_orders_state_deep(&st, PlayerId(0), Some(cid), false);
            let v2_orders = fast_tactical_orders_state_v2(
                &st,
                PlayerId(0),
                Some(cid),
                ContinuationMode::Standard,
            );
            let expected = Order::MoveUnit {
                unit: uid,
                to: peak,
            };
            assert_eq!(
                deep_orders.contains(&expected),
                expect_step,
                "site2 deep ranged ({faction:?}, off={alpine_off}): {deep_orders:?}"
            );
            assert_eq!(
                v2_orders.contains(&expected),
                expect_step,
                "site4 v2 ranged ({faction:?}, off={alpine_off}): {v2_orders:?}"
            );
            assert!(validate_orders(&st, PlayerId(0), &deep_orders).is_empty());
            assert!(validate_orders(&st, PlayerId(0), &v2_orders).is_empty());
        }

        // Sites 3 & 6: healthy Spearman stepping onto Mountain pass (base, deep, & v2).
        for (faction, alpine_off, expect_step) in [
            (Faction::Switzerland, false, true),
            (Faction::Switzerland, true, false),
            (Faction::Germany, false, false),
        ] {
            let (st, cid, uid) = build_advance_state(faction, alpine_off, UnitKind::Spearman);
            let base_orders = fast_tactical_orders_state(&st, PlayerId(0), Some(cid));
            let deep_orders = fast_tactical_orders_state_deep(&st, PlayerId(0), Some(cid), false);
            let v2_orders = fast_tactical_orders_state_v2(
                &st,
                PlayerId(0),
                Some(cid),
                ContinuationMode::Standard,
            );
            let expected = Order::MoveUnit {
                unit: uid,
                to: peak,
            };
            assert_eq!(
                base_orders.contains(&expected),
                expect_step,
                "site3 base melee ({faction:?}, off={alpine_off}): {base_orders:?}"
            );
            assert_eq!(
                deep_orders.contains(&expected),
                expect_step,
                "site3 deep melee ({faction:?}, off={alpine_off}): {deep_orders:?}"
            );
            assert_eq!(
                v2_orders.contains(&expected),
                expect_step,
                "site6 v2 melee ({faction:?}, off={alpine_off}): {v2_orders:?}"
            );
            assert!(validate_orders(&st, PlayerId(0), &base_orders).is_empty());
            assert!(validate_orders(&st, PlayerId(0), &deep_orders).is_empty());
            assert!(validate_orders(&st, PlayerId(0), &v2_orders).is_empty());
        }

        // Site 5: wounded melee unit retreating onto Mountain pass in v2 (`Standard` & `DefensiveHold`).
        let (ret_peak, wounded_pos, adj_foe_pos) = (off(4, 6), off(5, 6), off(6, 6));
        for (faction, alpine_off, expect_retreat) in [
            (Faction::Switzerland, false, true),
            (Faction::Switzerland, true, false),
            (Faction::Germany, false, false),
        ] {
            let mut setup = GameSetup::all_ai(46);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            setup.players[1].faction = Faction::Germany;
            if alpine_off {
                setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(FactionRule::SwissAlpinePasses);
            }
            let mut map = Map::new(20, 14, Terrain::Ocean);
            map.get_mut(ret_peak).unwrap().terrain = Terrain::Mountains;
            map.get_mut(wounded_pos).unwrap().terrain = Terrain::Plains;
            map.get_mut(adj_foe_pos).unwrap().terrain = Terrain::Plains;
            let mut st = blank_game(&setup, map);
            st.turn = 25;
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, wounded_pos);
            st.units.get_mut(&uid).unwrap().hp = 25;
            spawn_unit(&mut st, PlayerId(1), UnitKind::Knight, adj_foe_pos);
            let expected = Order::MoveUnit {
                unit: uid,
                to: ret_peak,
            };
            for mode in [ContinuationMode::Standard, ContinuationMode::DefensiveHold] {
                let orders = fast_tactical_orders_state_v2(&st, PlayerId(0), None, mode);
                assert_eq!(
                    orders.contains(&expected),
                    expect_retreat,
                    "site5 retreat ({faction:?}, off={alpine_off}, {mode:?}): {orders:?}"
                );
                assert!(validate_orders(&st, PlayerId(0), &orders).is_empty());
            }
        }

        // Enemy Swiss movement in `precompute_foes` (me = Germany, enemy = Switzerland).
        for (enemy_faction, alpine_off, expect_enemy_step) in [
            (Faction::Switzerland, false, true),
            (Faction::Switzerland, true, false),
            (Faction::Germany, false, false),
        ] {
            let mut setup = GameSetup::all_ai(47);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = enemy_faction;
            if alpine_off {
                setup
                    .rule_experiments
                    .faction_rules_off
                    .insert(FactionRule::SwissAlpinePasses);
            }
            let mut map = Map::new(20, 14, Terrain::Ocean);
            for (h, t) in [
                (off(5, 6), Terrain::Plains),
                (off(6, 6), Terrain::Plains),
                (off(7, 6), Terrain::Mountains),
                (off(8, 6), Terrain::Plains),
            ] {
                map.get_mut(h).unwrap().terrain = t;
            }
            let mut st = blank_game(&setup, map);
            st.turn = 25;
            let my_cid = place_test_city(&mut st, PlayerId(0), off(5, 6));
            let foe_uid = spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(8, 6));
            legatum_core::visibility::update_explored(&mut st);
            let public = legatum_core::tactical_public_view(&st);
            let theater = Theater {
                kind: TheaterKind::Defend,
                center: off(5, 6),
                city: Some(my_cid),
                enemy: PlayerId(1),
                units: vec![],
            };
            let foes = precompute_foes(
                &st,
                &public,
                PlayerId(0),
                &theater,
                11,
                TacticsProfile::from_depth(3),
            );
            let step_peak = Order::MoveUnit {
                unit: foe_uid,
                to: off(7, 6),
            };
            assert_eq!(
                foes.sortie[&PlayerId(1)].contains(&step_peak),
                expect_enemy_step,
                "enemy sortie ({enemy_faction:?}, off={alpine_off}): {:?}",
                foes.sortie[&PlayerId(1)]
            );
            assert_eq!(
                foes.siege_rush[&PlayerId(1)].contains(&step_peak),
                expect_enemy_step,
                "enemy siege_rush ({enemy_faction:?}, off={alpine_off}): {:?}",
                foes.siege_rush[&PlayerId(1)]
            );
            assert!(validate_orders(&st, PlayerId(1), &foes.sortie[&PlayerId(1)]).is_empty());
            assert!(validate_orders(&st, PlayerId(1), &foes.siege_rush[&PlayerId(1)]).is_empty());
        }
    }

    #[test]
    fn swiss_alpine_passes_respects_coast_embarkation_neutral_borders_and_choose_legality() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, TeamId, rules::validate_orders, view::player_view};

        // 1. Pre- and post-Currency Coast stays closed for both Swiss and non-Swiss movers.
        let (start, coast, city_pos) = (off(5, 6), off(6, 6), off(8, 6));
        for faction in [Faction::Switzerland, Faction::Germany] {
            for knows_currency in [false, true] {
                let mut setup = GameSetup::all_ai(48);
                (
                    setup.width,
                    setup.height,
                    setup.legacy_all_war,
                    setup.barbarians,
                ) = (20, 14, true, false);
                setup.players.truncate(2);
                setup.players[0].faction = faction;
                setup.players[1].faction = Faction::India;
                let mut map = Map::new(20, 14, Terrain::Ocean);
                map.get_mut(start).unwrap().terrain = Terrain::Plains;
                map.get_mut(coast).unwrap().terrain = Terrain::Coast;
                map.get_mut(city_pos).unwrap().terrain = Terrain::Plains;
                let mut st = blank_game(&setup, map);
                st.turn = 25;
                if knows_currency {
                    st.player_mut(PlayerId(0))
                        .techs
                        .insert(legatum_core::data::EMBARK_TECH);
                }
                let cid = place_test_city(&mut st, PlayerId(1), city_pos);
                let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, start);
                legatum_core::visibility::update_explored(&mut st);
                let view = player_view(&st, PlayerId(0));
                let theater = Theater {
                    kind: TheaterKind::Attack,
                    center: city_pos,
                    city: Some(cid),
                    enemy: PlayerId(1),
                    units: vec![uid],
                };
                let arena = Arena::from_view(&view, &theater, 3, ARENA_WINDOW);
                let av = player_view(&arena.state, PlayerId(0));
                let u = av.units.iter().find(|u| u.id == uid).unwrap();
                let dist = reachable_empty_hexes(&arena, &av, &view, u, 2);
                assert!(
                    !dist.contains_key(&arena.to_arena(coast).unwrap()),
                    "Coast must stay excluded ({faction:?}, currency={knows_currency}): {dist:?}"
                );
                let cont_v2 = fast_tactical_orders_state_v2(
                    &arena.state,
                    PlayerId(0),
                    Some(cid),
                    ContinuationMode::Standard,
                );
                assert!(
                    !cont_v2.iter().any(
                        |o| matches!(o, Order::MoveUnit { to, .. } if arena.to_real(*to) == coast)
                    ),
                    "continuation must not step onto Coast ({faction:?}, currency={knows_currency}): {cont_v2:?}"
                );
            }
        }

        // 2. Embarked Swiss unit on Coast CAN disembark onto open Mountain for cost 1; Germany cannot.
        for (faction, expect_disembark) in [(Faction::Switzerland, true), (Faction::Germany, false)]
        {
            let (embarked_pos, peak, enemy_pos) = (off(5, 6), off(6, 6), off(8, 6));
            let mut setup = GameSetup::all_ai(49);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            setup.players[1].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Ocean);
            map.get_mut(embarked_pos).unwrap().terrain = Terrain::Coast;
            map.get_mut(peak).unwrap().terrain = Terrain::Mountains;
            map.get_mut(enemy_pos).unwrap().terrain = Terrain::Plains;
            let mut st = blank_game(&setup, map);
            st.turn = 30;
            st.player_mut(PlayerId(0))
                .techs
                .insert(legatum_core::data::EMBARK_TECH);
            let cid = place_test_city(&mut st, PlayerId(1), enemy_pos);
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, embarked_pos);
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: enemy_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, 5, ARENA_WINDOW);
            let av = player_view(&arena.state, PlayerId(0));
            let u = av.units.iter().find(|u| u.id == uid).unwrap();
            let dist = reachable_empty_hexes(&arena, &av, &view, u, 2);
            let peak_a = arena.to_arena(peak).unwrap();
            if expect_disembark {
                assert_eq!(dist.get(&peak_a), Some(&1));
                assert!(
                    validate_orders(
                        &st,
                        PlayerId(0),
                        &[Order::MoveUnit {
                            unit: uid,
                            to: peak
                        }]
                    )
                    .is_empty()
                );
            } else {
                assert!(!dist.contains_key(&peak_a));
            }
        }

        // 3. Closed neutral Mountain border stays blocked even for Switzerland (non-vacuous: same
        //    Mountain is reachable when unowned).
        for neutral_owner in [false, true] {
            let (s_pos, neutral_peak, foe_city_pos) = (off(5, 6), off(6, 6), off(8, 6));
            let mut setup = GameSetup::all_ai(50);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, false, false);
            setup.players.truncate(3);
            setup.players[0].faction = Faction::Switzerland;
            setup.players[1].faction = Faction::Germany;
            setup.players[2].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Ocean);
            map.get_mut(s_pos).unwrap().terrain = Terrain::Plains;
            map.get_mut(neutral_peak).unwrap().terrain = Terrain::Mountains;
            if neutral_owner {
                map.get_mut(neutral_peak).unwrap().owner = Some(PlayerId(2));
            }
            map.get_mut(foe_city_pos).unwrap().terrain = Terrain::Plains;
            let mut st = blank_game(&setup, map);
            st.turn = 25;
            set_test_war(&mut st, TeamId(0), TeamId(1));
            let cid = place_test_city(&mut st, PlayerId(1), foe_city_pos);
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, s_pos);
            for i in 0..st.map.len() {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            assert!(view.at_war(PlayerId(0), PlayerId(1)));
            assert!(!view.at_war(PlayerId(0), PlayerId(2)));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: foe_city_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, 5, ARENA_WINDOW);
            let av = player_view(&arena.state, PlayerId(0));
            let u = av.units.iter().find(|u| u.id == uid).unwrap();
            let dist = reachable_empty_hexes(&arena, &av, &view, u, 2);
            assert_eq!(
                dist.contains_key(&arena.to_arena(neutral_peak).unwrap()),
                !neutral_owner,
                "neutral_owner={neutral_owner}: {dist:?}"
            );
        }

        // 4. End-to-end `choose()` determinism and `validate_orders` parity across a Swiss pass.
        {
            let mut setup = GameSetup::all_ai(51);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Switzerland;
            setup.players[1].faction = Faction::Germany;
            let mut map = Map::new(20, 14, Terrain::Ocean);
            for (h, t) in [
                (off(5, 6), Terrain::Plains),
                (off(6, 6), Terrain::Mountains),
                (off(7, 6), Terrain::Plains),
                (off(8, 6), Terrain::Plains),
            ] {
                map.get_mut(h).unwrap().terrain = t;
            }
            let mut st = blank_game(&setup, map);
            st.turn = 25;
            let cid = place_test_city(&mut st, PlayerId(1), off(8, 6));
            st.cities.get_mut(&cid).unwrap().hp = 30;
            let u1 = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(5, 6));
            let u2 = spawn_unit(&mut st, PlayerId(0), UnitKind::Archer, off(6, 6));
            spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 6));
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let brain = ScriptedBrain::with_difficulty(
                Faction::Switzerland,
                51,
                PlayerId(0),
                AiDifficulty::Hard,
            );
            let scripted = vec![Order::SkipUnit { unit: u1 }, Order::SkipUnit { unit: u2 }];
            for depth in [0u8, 3u8] {
                let mut cfg = SearchConfig::experimental_tactics();
                cfg.joint_tactics_depth = depth;
                let alloc = crate::OperationAllocation::default();
                let (o1, e1) = choose(&brain, &cfg, &view, scripted.clone(), &alloc);
                let (o2, e2) = choose(&brain, &cfg, &view, scripted.clone(), &alloc);
                assert_eq!(o1, o2, "depth {depth} must be deterministic");
                assert_eq!(
                    e1.as_ref().map(|e| &e.options),
                    e2.as_ref().map(|e| &e.options),
                    "depth {depth} events must be deterministic"
                );
                let errs = validate_orders(&st, PlayerId(0), &o1);
                assert!(
                    errs.is_empty(),
                    "depth {depth} emitted invalid orders {errs:?} for {o1:?}"
                );
            }
        }
    }

    fn place_test_unit(st: &mut GameState, owner: PlayerId, kind: UnitKind, pos: Hex) -> UnitId {
        let id = st.alloc_unit_id();
        let u = determinize::fresh_unit(st, id, owner, kind, pos);
        st.units.insert(id, u);
        id
    }

    #[test]
    fn search_worlds_keep_the_sight_of_an_attacker_in_the_fog_for_one_turn() {
        use legatum_core::{GameSetup, player_view, validate_orders, visibility};

        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let mut setup = GameSetup::all_ai(123);
        setup.players.truncate(2);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (24, 16, true, false);
        let mut st = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        st.turn = 20;
        place_test_city(&mut st, p0, off(2, 6));
        place_test_city(&mut st, p1, off(21, 6));
        let (gun_at, shooter_at) = (Hex::new(6, 7), Hex::new(8, 7));
        for h in shooter_at.neighbors() {
            st.map.get_mut(h).unwrap().terrain = Terrain::Forest;
        }
        st.player_mut(p0).techs.insert(legatum_core::TechId::Steel);
        let gun = place_test_unit(&mut st, p0, UnitKind::Howitzer, gun_at);
        let shooter = place_test_unit(&mut st, p1, UnitKind::Howitzer, shooter_at);
        let hidden_at = Hex::new(9, 9);
        place_test_unit(&mut st, p1, UnitKind::Spearman, hidden_at);
        visibility::update_explored(&mut st);
        assert!(
            !player_view(&st, p0).units.iter().any(|u| u.id == shooter),
            "the forest hides it until it attacks"
        );
        let u = st.units.get_mut(&shooter).unwrap();
        u.attack_revealed_to = [st.setup.players[0].team].into();
        u.attack_revealed_turn = Some(19);
        u.attack_revealed_at = Some(shooter_at);
        visibility::update_explored(&mut st);
        let view = player_view(&st, p0);

        let theater = Theater {
            kind: TheaterKind::Field,
            center: shooter_at,
            city: None,
            enemy: p1,
            units: vec![gun],
        };
        let arena = Arena::from_view(&view, &theater, 1, 6);
        let sampled = determinize::determinize(&view, &determinize::prior_map(&view, 1), 1);
        for (name, world) in [("arena", arena.state), ("sampled", sampled)] {
            let target = world.units[&shooter].pos;
            let shot = [Order::RangedAttack { unit: gun, target }];
            assert_eq!(validate_orders(&world, p0, &shot), vec![], "{name}");
            let lit = visibility::visible_tiles(&world, world.team_of(p0));
            assert!(
                target
                    .neighbors()
                    .iter()
                    .any(|&h| world.map.index(h).is_some_and(|i| !lit.get(i))),
                "{name}: only its own tile"
            );
            let foes_seen: Vec<_> = world
                .units
                .values()
                .filter(|u| u.owner == p1 && world.map.index(u.pos).is_some_and(|i| lit.get(i)))
                .map(|u| u.id)
                .collect();
            assert_eq!(foes_seen, [shooter], "{name}: no other unit");
            let mut next = world.clone();
            legatum_core::rules::play_tactical_turn(&mut next, &BTreeMap::new());
            assert_eq!(next.units[&shooter].pos, target, "{name}: it held");
            assert!(next.units.contains_key(&gun), "{name}: the gun is there");
            let lit = visibility::visible_tiles(&next, next.team_of(p0));
            assert!(!lit.get(next.map.index(target).unwrap()), "{name}: dark");
            assert!(
                !validate_orders(&next, p0, &shot).is_empty(),
                "{name}: the sight lasts one turn"
            );
        }
    }

    #[test]
    fn arena_imports_own_land_supply_shortages_matching_core_damage() {
        use legatum_core::resources::{self, Resource};
        use legatum_core::rules::battle;
        use legatum_core::{GameSetup, player_view};

        let build_case = |supplied: bool| {
            let mut setup = GameSetup::all_ai(88);
            setup.players.truncate(2);
            setup.width = 16;
            setup.height = 12;
            setup.legacy_all_war = true;
            setup.barbarians = false;
            let mut map = Map::new(16, 12, Terrain::Plains);
            if supplied {
                for (pos, res) in [
                    (off(2, 6), Resource::Iron),
                    (off(2, 7), Resource::Niter),
                    (off(3, 7), Resource::Oil),
                ] {
                    let tile = map.get_mut(pos).unwrap();
                    tile.owner = Some(PlayerId(0));
                    tile.resource = Some(res);
                }
            }
            let mut st = blank_game(&setup, map);
            st.turn = 80;
            if supplied {
                let p0 = st.player_mut(PlayerId(0));
                p0.techs.insert(TechId::IronWorking);
                p0.techs.insert(TechId::Gunpowder);
                p0.techs.insert(TechId::Combustion);
            }
            let _my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
            let _foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));

            let my_tank = place_test_unit(&mut st, PlayerId(0), UnitKind::Tank, off(6, 5));
            let my_knight = place_test_unit(&mut st, PlayerId(0), UnitKind::Knight, off(6, 6));
            let my_musket = place_test_unit(&mut st, PlayerId(0), UnitKind::Musketman, off(6, 7));
            let foe_top = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 5));
            let foe_mid = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 6));
            let foe_bot = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 7));

            resources::update_supply(&mut st, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Field,
                center: off(7, 6),
                city: None,
                enemy: PlayerId(1),
                units: vec![my_tank, my_knight, my_musket],
            };
            let arena = Arena::from_view(&view, &theater, 1, 6);
            (
                st,
                arena,
                [
                    (my_tank, foe_top, Resource::Oil),
                    (my_knight, foe_mid, Resource::Iron),
                    (my_musket, foe_bot, Resource::Niter),
                ],
            )
        };

        let (st_unsup, arena_unsup, pairs_unsup) = build_case(false);
        let (st_sup, arena_sup, pairs_sup) = build_case(true);

        assert!(arena_sup.state.player(PlayerId(0)).supply.is_empty());
        assert_eq!(arena_unsup.state.player(PlayerId(0)).supply.len(), 3);

        for (i, (&(uid, foe, expected_res), &(sup_uid, sup_foe, _))) in
            pairs_unsup.iter().zip(pairs_sup.iter()).enumerate()
        {
            assert_eq!(
                resources::unit_unsupplied(&st_unsup, &st_unsup.units[&uid]),
                Some(expected_res),
                "core unit {i} should be unsupplied for {expected_res:?}"
            );
            assert_eq!(
                resources::unit_unsupplied(&arena_unsup.state, &arena_unsup.state.units[&uid]),
                Some(expected_res),
                "arena unit {i} should mirror {expected_res:?} shortage"
            );
            assert_eq!(
                resources::unit_unsupplied(&st_sup, &st_sup.units[&sup_uid]),
                None
            );
            assert_eq!(
                resources::unit_unsupplied(&arena_sup.state, &arena_sup.state.units[&sup_uid]),
                None
            );

            let real_unsup = battle::plan_fight(
                &st_unsup,
                uid,
                battle::Target::Unit(foe),
                battle::FightKind::Melee,
            );
            let arena_unsup_plan = battle::plan_fight(
                &arena_unsup.state,
                uid,
                battle::Target::Unit(foe),
                battle::FightKind::Melee,
            );
            assert_eq!(
                arena_unsup_plan.attacker_strength.total, real_unsup.attacker_strength.total,
                "unsupplied unit {i} arena attacker strength must match core"
            );
            assert_eq!(
                arena_unsup_plan.damage_to_defender, real_unsup.damage_to_defender,
                "unsupplied unit {i} arena damage_to_defender must match core to 0 HP"
            );
            assert_eq!(
                arena_unsup_plan.damage_to_attacker, real_unsup.damage_to_attacker,
                "unsupplied unit {i} arena damage_to_attacker must match core to 0 HP"
            );

            let real_sup = battle::plan_fight(
                &st_sup,
                sup_uid,
                battle::Target::Unit(sup_foe),
                battle::FightKind::Melee,
            );
            let arena_sup_plan = battle::plan_fight(
                &arena_sup.state,
                sup_uid,
                battle::Target::Unit(sup_foe),
                battle::FightKind::Melee,
            );
            assert_eq!(
                arena_sup_plan.attacker_strength.total,
                real_sup.attacker_strength.total
            );
            assert_eq!(
                arena_sup_plan.damage_to_defender,
                real_sup.damage_to_defender
            );
            assert_eq!(
                arena_sup_plan.damage_to_attacker,
                real_sup.damage_to_attacker
            );

            // Non-vacuous check: unsupplied unit must actually fight weaker than supplied control!
            assert!(
                arena_unsup_plan.attacker_strength.total < arena_sup_plan.attacker_strength.total,
                "unit {i} unsupplied strength must be strictly below supplied control"
            );
            assert!(
                arena_unsup_plan.damage_to_defender < arena_sup_plan.damage_to_defender,
                "unit {i} unsupplied damage must be strictly below supplied control"
            );
        }
    }

    #[test]
    fn arena_imports_own_air_supply_shortages_matching_core_air_strike() {
        use legatum_core::resources::{self, Resource};
        use legatum_core::rules::resolve_tactical_turn;
        use legatum_core::{GameSetup, player_view};

        for kind in [UnitKind::Bomber, UnitKind::JetBomber] {
            let run_case = |supplied: bool| {
                let mut setup = GameSetup::all_ai(89);
                setup.players.truncate(2);
                setup.width = 16;
                setup.height = 12;
                setup.legacy_all_war = true;
                setup.barbarians = false;
                let mut map = Map::new(16, 12, Terrain::Plains);
                // Give PlayerId(1) an Oil deposit so the enemy Infantry defender stays supplied in both
                // core and the Arena, isolating the viewer's own air-supply penalty in this test.
                {
                    let foe_oil = map.get_mut(off(12, 6)).unwrap();
                    foe_oil.owner = Some(PlayerId(1));
                    foe_oil.resource = Some(Resource::Oil);
                }
                if supplied {
                    let tile = map.get_mut(off(2, 6)).unwrap();
                    tile.owner = Some(PlayerId(0));
                    tile.resource = Some(Resource::Oil);
                }
                let mut st = blank_game(&setup, map);
                st.turn = 100;
                st.dice_seed = Some(54321);
                st.player_mut(PlayerId(1)).techs.insert(TechId::Combustion);
                if supplied {
                    st.player_mut(PlayerId(0)).techs.insert(TechId::Combustion);
                }
                let my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
                let _foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
                let my_spotter =
                    place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 5));
                let foe_target =
                    place_test_unit(&mut st, PlayerId(1), UnitKind::Infantry, off(7, 5));
                legatum_core::rules::air::base_new(&mut st, my_city, kind);
                let plane_id = st.aircraft[0].id;

                resources::update_supply(&mut st, &mut Vec::new());
                assert!(!resources::unit_is_unsupplied(&st, &st.units[&foe_target]));
                assert_eq!(
                    resources::aircraft_unsupplied(&st, &st.aircraft[0]),
                    (!supplied).then_some(Resource::Oil)
                );

                legatum_core::visibility::update_explored(&mut st);
                let view = player_view(&st, PlayerId(0));
                let theater = Theater {
                    kind: TheaterKind::Field,
                    center: off(7, 5),
                    city: None,
                    enemy: PlayerId(1),
                    units: vec![my_spotter],
                };
                let mut arena = Arena::from_view(&view, &theater, 1, 6);
                let own_planes = arena.enrich_for_air(
                    &view,
                    &theater,
                    &[],
                    &[],
                    &BTreeSet::new(),
                    (&BTreeSet::new(), &BTreeSet::new()),
                );
                assert_eq!(own_planes, vec![plane_id]);
                arena.state.dice_seed = st.dice_seed;

                let mut real_orders = BTreeMap::new();
                real_orders.insert(
                    PlayerId(0),
                    vec![Order::AirStrike {
                        plane: plane_id,
                        target: off(7, 5),
                    }],
                );
                let mut arena_orders = BTreeMap::new();
                arena_orders.insert(
                    PlayerId(0),
                    vec![Order::AirStrike {
                        plane: plane_id,
                        target: arena.to_arena(off(7, 5)).unwrap(),
                    }],
                );

                let (real_after, real_events) = resolve_tactical_turn(&st, &real_orders);
                let (arena_after, arena_events) =
                    resolve_tactical_turn(&arena.state, &arena_orders);
                let real_hp = real_after.units.get(&foe_target).map_or(0, |u| u.hp);
                let arena_hp = arena_after.units.get(&foe_target).map_or(0, |u| u.hp);
                assert_eq!(
                    arena_hp, real_hp,
                    "{kind:?} (supplied={supplied}) arena air-strike HP must match core to 0 HP"
                );
                let has_no_oil = |evts: &[legatum_core::Event]| {
                    evts.iter().any(|e| {
                        matches!(
                            e,
                            legatum_core::Event::Battle { attacker_strength, .. }
                                if attacker_strength
                                    .parts
                                    .iter()
                                    .any(|(label, loss)| label == "No Oil supply" && *loss < 0)
                        )
                    })
                };
                assert_eq!(
                    has_no_oil(&arena_events),
                    !supplied,
                    "{kind:?} arena battle breakdown 'No Oil supply' mismatch"
                );
                assert_eq!(has_no_oil(&real_events), !supplied);
                arena_hp
            };

            let hp_after_unsup = run_case(false);
            let hp_after_sup = run_case(true);
            assert!(
                hp_after_unsup > hp_after_sup,
                "{kind:?} unsupplied strike (rem HP {hp_after_unsup}) must deal strictly less damage than supplied control (rem HP {hp_after_sup})"
            );
        }
    }

    #[test]
    fn arena_imports_own_unsupplied_steel_deterministically_and_survives_reset() {
        use legatum_core::resources::{self, Resource};
        use legatum_core::rules::battle;
        use legatum_core::{GameSetup, player_view};

        let mut setup = GameSetup::all_ai(90);
        setup.players.truncate(2);
        setup.width = 16;
        setup.height = 12;
        setup.legacy_all_war = true;
        setup.barbarians = false;
        setup.rule_experiments.industry = true;
        let mut map = Map::new(16, 12, Terrain::Plains);
        // Supply plenty of Oil, but NO working Factory -> Tanks are short ONLY on Steel (`steel_idle`).
        for pos in [off(2, 6), off(2, 7)] {
            let tile = map.get_mut(pos).unwrap();
            tile.owner = Some(PlayerId(0));
            tile.resource = Some(Resource::Oil);
        }
        // Supply PlayerId(1)'s Munitions so the rival Infantry defender stays supplied in both
        // core and the Arena, isolating the viewer's own Machines shortage in this test.
        for (pos, res) in [(off(12, 6), Resource::Niter), (off(12, 7), Resource::Coal)] {
            let tile = map.get_mut(pos).unwrap();
            tile.owner = Some(PlayerId(1));
            tile.resource = Some(res);
        }
        let mut st = blank_game(&setup, map);
        st.turn = 90;
        st.player_mut(PlayerId(0)).techs.insert(TechId::Combustion);
        st.player_mut(PlayerId(1)).techs.insert(TechId::Gunpowder);
        st.player_mut(PlayerId(1)).techs.insert(TechId::Machinery);
        let _my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
        let foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
        st.cities
            .get_mut(&foe_city)
            .unwrap()
            .buildings
            .insert(legatum_core::BuildingKind::MunitionsWorks);
        let tank_a = place_test_unit(&mut st, PlayerId(0), UnitKind::Tank, off(6, 5));
        let tank_b = place_test_unit(&mut st, PlayerId(0), UnitKind::Tank, off(6, 6));
        let foe_inf = place_test_unit(&mut st, PlayerId(1), UnitKind::Infantry, off(7, 5));

        resources::update_supply(&mut st, &mut Vec::new());
        assert!(!resources::unit_is_unsupplied(&st, &st.units[&foe_inf]));
        assert_eq!(resources::unit_unsupplied(&st, &st.units[&tank_a]), None);
        assert_eq!(resources::unit_unsupplied(&st, &st.units[&tank_b]), None);
        assert!(resources::unit_unsupplied_steel(&st, &st.units[&tank_a]));
        assert!(resources::unit_unsupplied_steel(&st, &st.units[&tank_b]));

        legatum_core::visibility::update_explored(&mut st);
        let mut view = player_view(&st, PlayerId(0));
        // Reverse view.units order and duplicate tank_a's view entry to prove sorting + dedup.
        view.units.reverse();
        let dup_a = view.units.iter().find(|u| u.id == tank_a).unwrap().clone();
        view.units.push(dup_a);

        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(7, 5),
            city: None,
            enemy: PlayerId(1),
            units: vec![tank_a, tank_b],
        };
        let arena = Arena::from_view(&view, &theater, 1, 6);
        let expected_steel = vec![tank_a.min(tank_b), tank_a.max(tank_b)];
        let mut actual_idle: Vec<UnitId> = arena
            .state
            .player(PlayerId(0))
            .industry_supply
            .iter()
            .filter_map(|r| match r.user {
                resources::SupplyUser::Unit { unit: id } if r.idle => Some(id),
                _ => None,
            })
            .collect();
        actual_idle.sort();
        assert_eq!(actual_idle, expected_steel);
        assert!(arena.state.player(PlayerId(0)).supply.is_empty());
        assert!(resources::unit_unsupplied_steel(
            &arena.state,
            &arena.state.units[&tank_a]
        ));

        // Combat damage matches real core -25% Steel shortage to 0 HP!
        let real_plan = battle::plan_fight(
            &st,
            tank_a,
            battle::Target::Unit(foe_inf),
            battle::FightKind::Melee,
        );
        let arena_plan = battle::plan_fight(
            &arena.state,
            tank_a,
            battle::Target::Unit(foe_inf),
            battle::FightKind::Melee,
        );
        assert_eq!(
            arena_plan.attacker_strength.total,
            real_plan.attacker_strength.total
        );
        assert_eq!(arena_plan.damage_to_defender, real_plan.damage_to_defender);
        assert_eq!(arena_plan.damage_to_attacker, real_plan.damage_to_attacker);

        // Survives `reset_arena_state` across rollouts even if scratch state was mutated.
        let mut scratch = arena.state.clone();
        scratch.player_mut(PlayerId(0)).industry_supply.clear();
        reset_arena_state(&mut scratch, &arena.state, 777);
        let mut restored_idle: Vec<UnitId> = scratch
            .player(PlayerId(0))
            .industry_supply
            .iter()
            .filter_map(|r| match r.user {
                resources::SupplyUser::Unit { unit: id } if r.idle => Some(id),
                _ => None,
            })
            .collect();
        restored_idle.sort();
        assert_eq!(restored_idle, expected_steel);
        assert!(resources::unit_unsupplied_steel(
            &scratch,
            &scratch.units[&tank_a]
        ));
        assert!(resources::unit_unsupplied_steel(
            &scratch,
            &scratch.units[&tank_b]
        ));
    }

    #[test]
    fn arena_imports_visible_combatant_rival_land_shortages_only() {
        use legatum_core::industry::{IndustrySupplyRecord, ManufacturedGood};
        use legatum_core::resources::{self, SupplyUser};
        use legatum_core::rules::battle;
        use legatum_core::{GameSetup, player_view};

        let mut setup = GameSetup::all_ai(91);
        setup.players.truncate(3);
        setup.width = 16;
        setup.height = 12;
        setup.legacy_all_war = false;
        setup.barbarians = false;
        setup.rule_experiments.industry = true;
        let map = Map::new(16, 12, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 80;
        // Player 0 at war with Player 1 only; Player 2 is a peaceful non-combatant.
        let (t0, t1) = (st.team_of(PlayerId(0)), st.team_of(PlayerId(1)));
        set_test_war(&mut st, t0, t1);
        let _my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
        let foe_city = place_test_city(&mut st, PlayerId(1), off(9, 6));
        let neutral_city = place_test_city(&mut st, PlayerId(2), off(11, 2));
        let _ = neutral_city;
        let my_musket = place_test_unit(&mut st, PlayerId(0), UnitKind::Musketman, off(6, 6));
        let _scout = place_test_unit(&mut st, PlayerId(0), UnitKind::Scout, off(8, 6));
        let foe_musket = place_test_unit(&mut st, PlayerId(1), UnitKind::Musketman, off(7, 6));
        let foe_tank = place_test_unit(&mut st, PlayerId(1), UnitKind::Tank, off(7, 5));
        let foe_drone = place_test_unit(&mut st, PlayerId(1), UnitKind::CombatDrone, off(9, 5));
        // Adjacent to my_musket so neutral_knight is strictly visible in `view.units`.
        let neutral_knight = place_test_unit(&mut st, PlayerId(2), UnitKind::Knight, off(6, 5));
        legatum_core::rules::air::base_new(&mut st, foe_city, UnitKind::Bomber);

        resources::update_supply(&mut st, &mut Vec::new());
        legatum_core::visibility::update_explored(&mut st);
        let mut view = player_view(&st, PlayerId(0));

        // Explicitly verify public rival land shortages & manufactured shortages import ONLY for
        // visible combatant land units, while excluding non-combatants and rival aircraft.
        let mut marked_rivals = 0;
        let mut marked_neutral = 0;
        for u in &mut view.units {
            if u.owner == PlayerId(1) {
                u.unsupplied = None;
                u.unsupplied_manufactured = legatum_core::industry::unit_manufactured_need(u.kind);
                u.unsupplied_steel = u.unsupplied_manufactured.is_some();
                marked_rivals += 1;
            } else if u.id == neutral_knight {
                u.unsupplied = None;
                u.unsupplied_manufactured = Some(ManufacturedGood::Steel);
                u.unsupplied_steel = true;
                marked_neutral += 1;
            }
        }
        assert_eq!(marked_rivals, 3, "all rival land units must be marked");
        assert_eq!(
            marked_neutral, 1,
            "visible non-combatant unit must be marked so exclusion is non-vacuous"
        );
        if !view
            .air_sightings
            .iter()
            .any(|s| s.owner == PlayerId(1) && s.city == foe_city)
        {
            view.air_sightings.push(legatum_core::view::AirSighting {
                owner: PlayerId(1),
                kind: UnitKind::Bomber,
                city: foe_city,
            });
        }
        assert!(
            view.units.iter().any(|u| u.id == my_musket
                && u.unsupplied_manufactured == Some(ManufacturedGood::Munitions)),
            "own Musketman must be unsupplied so the import path is exercised non-vacuously"
        );

        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(7, 6),
            city: None,
            enemy: PlayerId(1),
            units: vec![my_musket],
        };
        let mut arena = Arena::from_view(&view, &theater, 1, 6);
        let _ = arena.enrich_for_air(
            &view,
            &theater,
            &[],
            &[],
            &BTreeSet::new(),
            (&BTreeSet::new(), &BTreeSet::new()),
        );

        // Own shortage stays strictly in player(0) — zero leaked rival IDs.
        assert!(arena.state.player(PlayerId(0)).supply.is_empty());
        assert_eq!(
            arena.state.player(PlayerId(0)).industry_supply,
            vec![IndustrySupplyRecord {
                user: SupplyUser::Unit { unit: my_musket },
                material: ManufacturedGood::Munitions,
                since: 0,
                idle: true,
                bottleneck: None,
            }]
        );

        // Visible combatant rival land shortages imported deterministically into player(1).
        assert_eq!(
            resources::unit_unsupplied_manufactured(&arena.state, &arena.state.units[&foe_drone])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Microchips)
        );
        assert_eq!(
            resources::unit_unsupplied_manufactured(&arena.state, &arena.state.units[&foe_musket])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Munitions)
        );
        assert_eq!(
            resources::unit_unsupplied_manufactured(&arena.state, &arena.state.units[&foe_tank])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Machines)
        );
        assert!(resources::unit_unsupplied_steel(
            &arena.state,
            &arena.state.units[&foe_tank]
        ));
        assert!(resources::unit_unsupplied_steel(
            &arena.state,
            &arena.state.units[&foe_musket]
        ));
        // Rival aircraft is non-vacuously present in arena, and its shortages remain private.
        let rival_planes: Vec<_> = arena
            .state
            .aircraft
            .iter()
            .filter(|a| a.city == foe_city && a.kind == UnitKind::Bomber)
            .collect();
        assert!(
            !rival_planes.is_empty(),
            "sighted rival Bomber must be inserted by enrich_for_air so the check is non-vacuous"
        );
        for a in rival_planes {
            assert_eq!(resources::aircraft_unsupplied(&arena.state, a), None);
            assert!(!resources::aircraft_unsupplied_steel(&arena.state, a));
        }
        // Non-combatant player(2) supply and industry_supply stay strictly empty.
        assert!(arena.state.player(PlayerId(2)).supply.is_empty());
        assert!(arena.state.player(PlayerId(2)).industry_supply.is_empty());

        // Rival shortages survive `reset_arena_state` across rollouts.
        let mut scratch = arena.state.clone();
        scratch.player_mut(PlayerId(1)).supply.clear();
        scratch.player_mut(PlayerId(1)).industry_supply.clear();
        reset_arena_state(&mut scratch, &arena.state, 7);
        assert_eq!(
            resources::unit_unsupplied_manufactured(&scratch, &scratch.units[&foe_drone])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Microchips)
        );
        assert_eq!(
            resources::unit_unsupplied_manufactured(&scratch, &scratch.units[&foe_musket])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Munitions)
        );
        assert!(resources::unit_unsupplied_steel(
            &scratch,
            &scratch.units[&foe_tank]
        ));

        // Combat parity: own supplied Musketman attacking unsupplied rival Musketman matches core to 0 HP.
        let mut st_core = st.clone();
        st_core.player_mut(PlayerId(0)).supply.clear();
        st_core.player_mut(PlayerId(0)).industry_supply.clear();
        let view_core = player_view(&st_core, PlayerId(0));
        // Ensure rival Musketman is genuinely unsupplied in core and view.
        assert_eq!(
            resources::unit_unsupplied_manufactured(&st_core, &st_core.units[&foe_musket])
                .map(|(g, _)| g),
            Some(ManufacturedGood::Munitions)
        );
        let arena_core = Arena::from_view(&view_core, &theater, 1, 6);
        let core_fight = battle::plan_fight(
            &st_core,
            my_musket,
            battle::Target::Unit(foe_musket),
            battle::FightKind::Melee,
        );
        let arena_fight = battle::plan_fight(
            &arena_core.state,
            my_musket,
            battle::Target::Unit(foe_musket),
            battle::FightKind::Melee,
        );
        assert_eq!(
            arena_fight.defender_strength.total, core_fight.defender_strength.total,
            "Arena rival unsupplied defender strength must match core exactly"
        );
        let mut real_sim = st_core.clone();
        real_sim.dice_seed = Some(42);
        let mut real_orders = BTreeMap::new();
        real_orders.insert(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: my_musket,
                to: off(7, 6),
            }],
        );
        play_tactical_turn(&mut real_sim, &real_orders);
        let mut arena_sim = arena_core.state.clone();
        arena_sim.dice_seed = Some(42);
        let mut arena_orders = BTreeMap::new();
        arena_orders.insert(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: my_musket,
                to: arena_core.to_arena(off(7, 6)).unwrap(),
            }],
        );
        play_tactical_turn(&mut arena_sim, &arena_orders);
        assert!(
            arena_sim.units.get(&foe_musket).is_none_or(|u| u.hp < 100),
            "combat must actually resolve damage non-vacuously"
        );
        assert_eq!(
            arena_sim.units.get(&my_musket).map(|u| u.hp),
            real_sim.units.get(&my_musket).map(|u| u.hp)
        );
        assert_eq!(
            arena_sim.units.get(&foe_musket).map(|u| u.hp),
            real_sim.units.get(&foe_musket).map(|u| u.hp)
        );
    }

    #[test]
    fn arena_imports_own_siege_machines_and_air_steel_shortages() {
        use legatum_core::resources::{self, Resource, SupplyRecord, SupplyUser};
        use legatum_core::rules::{battle, resolve_tactical_turn};
        use legatum_core::{GameSetup, player_view};

        // 1. Non-Iron unit (Spearman) with Siege attachment short ONLY of Iron -> SupplyUser::Siege.
        {
            let mut setup = GameSetup::all_ai(92);
            setup.players.truncate(2);
            setup.width = 16;
            setup.height = 12;
            setup.legacy_all_war = true;
            setup.barbarians = false;
            let map = Map::new(16, 12, Terrain::Plains);
            let mut st = blank_game(&setup, map);
            st.turn = 80;
            let _my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
            let _foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
            let my_spear = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 6));
            st.units.get_mut(&my_spear).unwrap().siege = true;
            let foe_spear = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 6));

            resources::update_supply(&mut st, &mut Vec::new());
            assert_eq!(
                resources::unit_unsupplied(&st, &st.units[&my_spear]),
                Some(Resource::Iron)
            );
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Field,
                center: off(7, 6),
                city: None,
                enemy: PlayerId(1),
                units: vec![my_spear],
            };
            let arena = Arena::from_view(&view, &theater, 1, 6);
            assert_eq!(
                arena.state.player(PlayerId(0)).supply,
                vec![SupplyRecord {
                    user: SupplyUser::Siege { unit: my_spear },
                    resource: Resource::Iron,
                    since: 0,
                    idle: true,
                }]
            );
            let real_plan = battle::plan_fight(
                &st,
                my_spear,
                battle::Target::Unit(foe_spear),
                battle::FightKind::Melee,
            );
            let arena_plan = battle::plan_fight(
                &arena.state,
                my_spear,
                battle::Target::Unit(foe_spear),
                battle::FightKind::Melee,
            );
            assert_eq!(
                arena_plan.attacker_strength.total,
                real_plan.attacker_strength.total
            );
            assert_eq!(arena_plan.damage_to_defender, real_plan.damage_to_defender);
            assert_eq!(arena_plan.damage_to_attacker, real_plan.damage_to_attacker);
        }

        // 2. Autonomous Armour with Silicon but no Chip Fab lacks Microchips.
        {
            let mut setup = GameSetup::all_ai(93);
            setup.players.truncate(2);
            setup.width = 16;
            setup.height = 12;
            setup.legacy_all_war = true;
            setup.barbarians = false;
            setup.rule_experiments.industry = true;
            let mut map = Map::new(16, 12, Terrain::Plains);
            for pos in [off(2, 6), off(2, 7)] {
                let tile = map.get_mut(pos).unwrap();
                tile.owner = Some(PlayerId(0));
                tile.resource = Some(Resource::Silicon);
            }
            let mut st = blank_game(&setup, map);
            st.turn = 140;
            st.player_mut(PlayerId(0))
                .techs
                .insert(TechId::Semiconductors);
            let my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
            st.cities
                .get_mut(&my_city)
                .unwrap()
                .buildings
                .insert(legatum_core::BuildingKind::Factory);
            let _foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
            let my_armour =
                place_test_unit(&mut st, PlayerId(0), UnitKind::AutonomousArmour, off(6, 6));
            let foe_spear = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(7, 6));

            resources::update_supply(&mut st, &mut Vec::new());
            assert_eq!(resources::unit_unsupplied(&st, &st.units[&my_armour]), None);
            assert_eq!(
                resources::unit_unsupplied_manufactured(&st, &st.units[&my_armour]).map(|(g, _)| g),
                Some(legatum_core::ManufacturedGood::Microchips)
            );
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Field,
                center: off(7, 6),
                city: None,
                enemy: PlayerId(1),
                units: vec![my_armour],
            };
            let arena = Arena::from_view(&view, &theater, 1, 6);
            assert_eq!(arena.state.player(PlayerId(0)).industry_supply.len(), 1);
            assert_eq!(
                arena.state.player(PlayerId(0)).industry_supply[0].user,
                SupplyUser::Unit { unit: my_armour }
            );
            assert_eq!(
                arena.state.player(PlayerId(0)).industry_supply[0].material,
                legatum_core::ManufacturedGood::Microchips
            );
            assert!(arena.state.player(PlayerId(0)).industry_supply[0].idle);
            let real_plan = battle::plan_fight(
                &st,
                my_armour,
                battle::Target::Unit(foe_spear),
                battle::FightKind::Melee,
            );
            let arena_plan = battle::plan_fight(
                &arena.state,
                my_armour,
                battle::Target::Unit(foe_spear),
                battle::FightKind::Melee,
            );
            assert_eq!(
                arena_plan.attacker_strength.total,
                real_plan.attacker_strength.total
            );
            assert_eq!(arena_plan.damage_to_defender, real_plan.damage_to_defender);
            assert_eq!(arena_plan.damage_to_attacker, real_plan.damage_to_attacker);
        }

        // 3. Bomber under `rules.industry = true` with Oil but NO Steel -> aircraft `steel_idle`
        //    imported via `enrich_for_air` and matches core air-strike damage to 0 HP (and deals
        //    strictly less damage than a Factory-supplied control).
        {
            let run_air_steel = |with_factory: bool| {
                let mut setup = GameSetup::all_ai(94);
                setup.players.truncate(2);
                setup.width = 16;
                setup.height = 12;
                setup.legacy_all_war = true;
                setup.barbarians = false;
                setup.rule_experiments.industry = true;
                let mut map = Map::new(16, 12, Terrain::Plains);
                for pos in [off(2, 6), off(2, 7)] {
                    let tile = map.get_mut(pos).unwrap();
                    tile.owner = Some(PlayerId(0));
                    tile.resource = Some(Resource::Oil);
                }
                // Keep Munitions supplied on both sides of the comparison. Only Machines vary.
                for (pos, res) in [
                    (off(3, 5), Resource::Iron),
                    (off(3, 7), Resource::Coal),
                    (off(4, 6), Resource::Niter),
                ] {
                    let tile = map.get_mut(pos).unwrap();
                    tile.owner = Some(PlayerId(0));
                    tile.resource = Some(res);
                }
                for (pos, res) in [(off(12, 6), Resource::Niter), (off(12, 7), Resource::Coal)] {
                    let tile = map.get_mut(pos).unwrap();
                    tile.owner = Some(PlayerId(1));
                    tile.resource = Some(res);
                }
                let mut st = blank_game(&setup, map);
                st.turn = 140;
                st.dice_seed = Some(54321);
                st.player_mut(PlayerId(0)).techs.insert(TechId::Combustion);
                st.player_mut(PlayerId(0)).techs.insert(TechId::Flight);
                if with_factory {
                    st.player_mut(PlayerId(0)).techs.insert(TechId::IronWorking);
                    st.player_mut(PlayerId(0))
                        .techs
                        .insert(TechId::Industrialization);
                }
                st.player_mut(PlayerId(1)).techs.insert(TechId::Gunpowder);
                st.player_mut(PlayerId(1)).techs.insert(TechId::Machinery);
                let my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
                st.player_mut(PlayerId(0))
                    .techs
                    .extend([TechId::Gunpowder, TechId::Machinery]);
                st.cities
                    .get_mut(&my_city)
                    .unwrap()
                    .buildings
                    .insert(legatum_core::BuildingKind::MunitionsWorks);
                if with_factory {
                    st.cities
                        .get_mut(&my_city)
                        .unwrap()
                        .buildings
                        .insert(legatum_core::BuildingKind::Forge);
                    st.cities
                        .get_mut(&my_city)
                        .unwrap()
                        .buildings
                        .insert(legatum_core::BuildingKind::Factory);
                }
                let foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
                st.cities
                    .get_mut(&foe_city)
                    .unwrap()
                    .buildings
                    .insert(legatum_core::BuildingKind::MunitionsWorks);
                let my_spotter =
                    place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 5));
                let foe_target =
                    place_test_unit(&mut st, PlayerId(1), UnitKind::Infantry, off(7, 5));
                legatum_core::rules::air::base_new(&mut st, my_city, UnitKind::Bomber);
                let aid = st.aircraft[0].id;

                resources::update_supply(&mut st, &mut Vec::new());
                assert_eq!(resources::aircraft_unsupplied(&st, &st.aircraft[0]), None);
                assert_eq!(
                    resources::aircraft_unsupplied_steel(&st, &st.aircraft[0]),
                    !with_factory
                );

                legatum_core::visibility::update_explored(&mut st);
                let view = player_view(&st, PlayerId(0));
                let theater = Theater {
                    kind: TheaterKind::Field,
                    center: off(7, 5),
                    city: None,
                    enemy: PlayerId(1),
                    units: vec![my_spotter],
                };
                let mut arena = Arena::from_view(&view, &theater, 1, 6);
                let own_planes = arena.enrich_for_air(
                    &view,
                    &theater,
                    &[],
                    &[],
                    &BTreeSet::new(),
                    (&BTreeSet::new(), &BTreeSet::new()),
                );
                assert_eq!(own_planes, vec![aid]);
                if with_factory {
                    assert!(
                        arena
                            .state
                            .player(PlayerId(0))
                            .industry_supply
                            .iter()
                            .all(|r| !r.idle)
                    );
                } else {
                    assert!(
                        arena
                            .state
                            .player(PlayerId(0))
                            .industry_supply
                            .iter()
                            .any(|r| r.user == resources::SupplyUser::Unit { unit: aid } && r.idle)
                    );
                }
                assert!(arena.state.player(PlayerId(0)).supply.is_empty());
                arena.state.dice_seed = st.dice_seed;

                let mut arena_orders = BTreeMap::new();
                arena_orders.insert(
                    PlayerId(0),
                    vec![Order::AirStrike {
                        plane: aid,
                        target: arena.to_arena(off(7, 5)).unwrap(),
                    }],
                );
                let mut real_orders = BTreeMap::new();
                real_orders.insert(
                    PlayerId(0),
                    vec![Order::AirStrike {
                        plane: aid,
                        target: off(7, 5),
                    }],
                );
                let (arena_after, _) = resolve_tactical_turn(&arena.state, &arena_orders);
                let (real_after, _) = resolve_tactical_turn(&st, &real_orders);
                let arena_hp = arena_after.units.get(&foe_target).map_or(0, |u| u.hp);
                let real_hp = real_after.units.get(&foe_target).map_or(0, |u| u.hp);
                assert_eq!(arena_hp, real_hp);
                arena_hp
            };
            let hp_unsup_steel = run_air_steel(false);
            let hp_sup_steel = run_air_steel(true);
            assert!(
                hp_unsup_steel > hp_sup_steel,
                "Steel-unsupplied Bomber (rem HP {hp_unsup_steel}) must deal strictly less damage than supplied control (rem HP {hp_sup_steel})"
            );
        }
    }

    #[test]
    fn cont_table_validates_state_and_propagates_dice_seed_dependency() {
        let mut setup = legatum_core::GameSetup::all_ai(77);
        setup.width = 6;
        setup.height = 6;
        setup.players.truncate(2);
        let map = Map::new(6, 6, Terrain::Plains);
        let mut state = blank_game(&setup, map);
        state.turn = 10;
        state.dice_seed = Some(1001);

        let mut tt = ContTable::new(true);
        let fp = cont_fingerprint(&state, 1, 0);

        // 1. Seed-independent suffix hits for any seed and restores state.dice_seed.
        let mut snap = state.clone();
        snap.dice_seed = None;
        tt.insert(ContEntry {
            fp,
            after_turn: 1,
            cont_policy: 0,
            seed: None,
            score: 420,
            state: snap.clone(),
        });
        state.dice_seed = Some(9999);
        assert_eq!(tt.lookup(fp, 1, 0, 9999, &mut state), Some((420, false)));
        assert_eq!(state.dice_seed, Some(9999));
        // Different continuation policy or turn misses.
        assert_eq!(tt.lookup(fp, 1, 1, 9999, &mut state), None);
        assert_eq!(tt.lookup(fp, 2, 0, 9999, &mut state), None);

        // 2. Seed-dependent suffix only hits for matching seed and propagates used_dice = true.
        let fp2 = cont_fingerprint(&state, 2, 1);
        tt.insert(ContEntry {
            fp: fp2,
            after_turn: 2,
            cont_policy: 1,
            seed: Some(5555),
            score: -77,
            state: snap,
        });
        assert_eq!(tt.lookup(fp2, 2, 1, 4444, &mut state), None);
        assert_eq!(tt.lookup(fp2, 2, 1, 5555, &mut state), Some((-77, true)));

        // 3. Any mutation to GameState misses exact equality even if fingerprint were forced equal.
        state.turn = 11;
        assert_eq!(tt.lookup(fp, 1, 0, 9999, &mut state), None);
    }

    #[test]
    fn rollouts_score_propagates_dice_dependency_from_cached_continuation_suffix() {
        use legatum_core::game::spawn_unit;

        let mut setup = legatum_core::GameSetup::all_ai(79);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (8, 8, true, false);
        setup.players.truncate(2);
        let map = Map::new(8, 8, Terrain::Plains);
        let mut arena = blank_game(&setup, map);
        arena.turn = 12;
        let u_me = spawn_unit(&mut arena, PlayerId(0), UnitKind::Spearman, off(2, 3));
        let _u_foe = spawn_unit(&mut arena, PlayerId(1), UnitKind::Spearman, off(5, 3));

        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(3, 3),
            city: None,
            enemy: PlayerId(1),
            units: vec![u_me],
        };
        let foes = PrecomputedFoes {
            hard: BTreeMap::new(),
            sortie: BTreeMap::new(),
            counter_focus: BTreeMap::new(),
            siege_rush: BTreeMap::new(),
        };
        let peace_teams = BTreeSet::new();
        let profile = TacticsProfile::from_depth(3); // horizon = 4, v2 = true
        let cand = vec![Order::SkipUnit { unit: u_me }];

        let make_rollouts = || Rollouts {
            arena: &arena,
            scratch: None,
            my_orders: Vec::new(),
            me: PlayerId(0),
            theater: &theater,
            center_arena: off(3, 3),
            base_other: &[],
            foes: &foes,
            active_modes: vec![0],
            value_ctx: None,
            preservation: PreservationWeights::from_decisions(&crate::DecisionParams::default()),
            profile,
            peace_teams: &peace_teams,
            air_policies: &[],
            known: Vec::new(),
            cont_tt: ContTable::new(true),
        };

        // Compute the exact post-Turn-1 arena state and true score without any dice reads.
        let mut baseline = make_rollouts();
        let real_score = baseline.score(&cand, 0, 1111);
        assert_eq!(
            baseline.known[0].1[0].seed, None,
            "deterministic rollout without dice should record seed=None"
        );
        let mut t1_state = arena.clone();
        t1_state.dice_seed = Some(1111);
        let mut t1_orders = BTreeMap::new();
        t1_orders.insert(PlayerId(0), cand.clone());
        play_tactical_turn(&mut t1_state, &t1_orders);
        heal_arena_cities(&mut t1_state);
        t1_state.dice_seed = None;
        let cont_policy = v2_foe_cont_mode(theater.kind, 0) as u8;
        let fp = cont_fingerprint(&t1_state, 1, cont_policy);

        // Pre-seed a dice-dependent cached suffix for seed 1111. In release builds use a distinct
        // sentinel score to prove the early-return hit fires without running the suffix or
        // bumping dice_reads(), and still prevents seed 2222 from reusing the outer score.
        let cached_score = if cfg!(debug_assertions) {
            real_score
        } else {
            real_score + 12_345
        };
        let mut rollouts = make_rollouts();
        rollouts.cont_tt.insert(ContEntry {
            fp,
            after_turn: 1,
            cont_policy,
            seed: Some(1111),
            score: cached_score,
            state: t1_state,
        });

        let s1 = rollouts.score(&cand, 0, 1111);
        assert_eq!(s1, cached_score);
        assert_eq!(rollouts.known.len(), 1);
        assert_eq!(rollouts.known[0].1.len(), 1);
        assert_eq!(
            rollouts.known[0].1[0].seed,
            Some(1111),
            "cached dice-dependent suffix must propagate seed dependency into Rollouts::known"
        );

        let s2 = rollouts.score(&cand, 0, 2222);
        assert_eq!(
            s2, real_score,
            "second seed must not reuse the dice-dependent outer score from seed 1111"
        );
        assert_eq!(
            rollouts.known[0].1.len(),
            2,
            "second seed must evaluate independently and store its own KnownScore entry"
        );
    }

    #[test]
    fn arena_rivers_crossing_vs_same_bank_control_matches_core_movement_and_melee() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, view::player_view};

        let (a, b, beyond, city_pos) = (off(6, 6), off(7, 6), off(8, 6), off(9, 6));
        let dir_ab = a.direction_to(b).expect("adjacent");

        let make_state = |with_river: bool| {
            let mut setup = GameSetup::all_ai(71);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Plains);
            if with_river {
                map.set_river_edge(a, dir_ab);
            }
            let mut st = blank_game(&setup, map);
            st.turn = 20;
            let cid = place_test_city(&mut st, PlayerId(1), city_pos);
            st.cities.get_mut(&cid).unwrap().hp = 80;
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, a);
            for i in 0..st.map.len() {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut st);
            (st, cid, uid)
        };

        // 1. Movement cost parity: +1 unbridged river crossing vs same-bank control.
        let (st_riv, cid_riv, uid_riv) = make_state(true);
        let (st_dry, cid_dry, uid_dry) = make_state(false);
        let view_riv = player_view(&st_riv, PlayerId(0));
        let view_dry = player_view(&st_dry, PlayerId(0));
        let theater_riv = Theater {
            kind: TheaterKind::Attack,
            center: city_pos,
            city: Some(cid_riv),
            enemy: PlayerId(1),
            units: vec![uid_riv],
        };
        let theater_dry = Theater {
            kind: TheaterKind::Attack,
            center: city_pos,
            city: Some(cid_dry),
            enemy: PlayerId(1),
            units: vec![uid_dry],
        };
        let arena_riv = Arena::from_view(&view_riv, &theater_riv, st_riv.setup.seed, ARENA_WINDOW);
        let arena_dry = Arena::from_view(&view_dry, &theater_dry, st_dry.setup.seed, ARENA_WINDOW);
        let (a_r, b_r, bey_r) = (
            arena_riv.to_arena(a).unwrap(),
            arena_riv.to_arena(b).unwrap(),
            arena_riv.to_arena(beyond).unwrap(),
        );
        let (a_d, b_d, bey_d) = (
            arena_dry.to_arena(a).unwrap(),
            arena_dry.to_arena(b).unwrap(),
            arena_dry.to_arena(beyond).unwrap(),
        );

        assert_eq!(
            arena_riv
                .state
                .unit_step_cost_from(&arena_riv.state.units[&uid_riv], a_r, b_r),
            st_riv.unit_step_cost_from(&st_riv.units[&uid_riv], a, b)
        );
        assert_eq!(
            arena_riv
                .state
                .unit_step_cost_from(&arena_riv.state.units[&uid_riv], a_r, b_r),
            Some(2)
        );
        assert_eq!(
            arena_dry
                .state
                .unit_step_cost_from(&arena_dry.state.units[&uid_dry], a_d, b_d),
            Some(1)
        );

        let av_riv = player_view(&arena_riv.state, PlayerId(0));
        let av_dry = player_view(&arena_dry.state, PlayerId(0));
        let u_riv = av_riv.units.iter().find(|u| u.id == uid_riv).unwrap();
        let u_dry = av_dry.units.iter().find(|u| u.id == uid_dry).unwrap();
        let dist_riv = reachable_empty_hexes(&arena_riv, &av_riv, &view_riv, u_riv, 2);
        let dist_dry = reachable_empty_hexes(&arena_dry, &av_dry, &view_dry, u_dry, 2);
        assert_eq!(dist_riv.get(&b_r), Some(&2));
        assert!(
            !dist_riv.contains_key(&bey_r),
            "unbridged river consumes 2 moves so Spearman cannot continue to beyond"
        );
        assert_eq!(dist_dry.get(&b_d), Some(&1));
        assert_eq!(dist_dry.get(&bey_d), Some(&2));

        // 2. Melee combat parity (unit vs unit): Arena matches real core to 0 HP; river penalty
        //    strictly weakens the crossing attacker compared to same-bank control.
        let run_melee = |with_river: bool| {
            let (mut st, cid, uid) = make_state(with_river);
            let foe = spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, b);
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, st.setup.seed, ARENA_WINDOW);
            let mut real_sim = st.clone();
            let mut real_orders = BTreeMap::new();
            real_orders.insert(PlayerId(0), vec![Order::MoveUnit { unit: uid, to: b }]);
            play_tactical_turn(&mut real_sim, &real_orders);

            let mut arena_sim = arena.state.clone();
            let mut arena_orders = BTreeMap::new();
            arena_orders.insert(
                PlayerId(0),
                vec![Order::MoveUnit {
                    unit: uid,
                    to: arena.to_arena(b).unwrap(),
                }],
            );
            play_tactical_turn(&mut arena_sim, &arena_orders);

            let real_atk_hp = real_sim.units.get(&uid).map_or(0, |u| u.hp);
            let real_def_hp = real_sim.units.get(&foe).map_or(0, |u| u.hp);
            let arena_atk_hp = arena_sim.units.get(&uid).map_or(0, |u| u.hp);
            let arena_def_hp = arena_sim.units.get(&foe).map_or(0, |u| u.hp);
            assert_eq!(
                arena_atk_hp, real_atk_hp,
                "attacker HP mismatch (with_river={with_river})"
            );
            assert_eq!(
                arena_def_hp, real_def_hp,
                "defender HP mismatch (with_river={with_river})"
            );
            (arena_atk_hp, arena_def_hp)
        };
        let (atk_riv, def_riv) = run_melee(true);
        let (atk_dry, def_dry) = run_melee(false);
        assert!(
            def_riv > def_dry && atk_riv < atk_dry,
            "river melee penalty must reduce damage and increase retaliation: riv=({atk_riv},{def_riv}) dry=({atk_dry},{def_dry})"
        );

        // 3. `melee_city_trade` river penalty: adjacent across river applies -20%; same-bank and
        //    non-adjacent endpoints apply 0 penalty.
        let mut city_state = st_riv.clone();
        let adj_to_city = off(8, 6);
        let dir_city = adj_to_city.direction_to(city_pos).expect("adjacent");
        city_state.map.set_river_edge(adj_to_city, dir_city);
        let u_adj_riv = spawn_unit(
            &mut city_state,
            PlayerId(0),
            UnitKind::Spearman,
            adj_to_city,
        );
        let u_far = spawn_unit(&mut city_state, PlayerId(0), UnitKind::Spearman, a); // dist 3 from city, stands on river edge a->b
        let stats = data::unit_stats_for(Faction::Germany, UnitKind::Spearman);
        let city_def = 20;
        let (hit_riv, retal_riv) = melee_city_trade(
            &city_state,
            &city_state.units[&u_adj_riv],
            stats.strength,
            city_pos,
            city_def,
            0,
            0,
        );
        let (hit_dry, retal_dry) = melee_city_trade(
            &st_dry,
            &st_dry.units[&uid_dry],
            stats.strength,
            city_pos,
            city_def,
            0,
            0,
        );
        let (hit_far, retal_far) = melee_city_trade(
            &city_state,
            &city_state.units[&u_far],
            stats.strength,
            city_pos,
            city_def,
            0,
            0,
        );
        let expected_pen =
            stats.strength * legatum_core::combat::RIVER_CROSSING_PENALTY_PERCENT / 100;
        assert_eq!(
            hit_riv,
            legatum_core::combat::damage(stats.strength - expected_pen, city_def, 100)
        );
        assert_eq!(
            retal_riv,
            legatum_core::combat::damage(city_def, stats.strength - expected_pen, 100)
        );
        assert!(hit_riv < hit_dry && retal_riv > retal_dry);
        assert_eq!(
            (hit_far, retal_far),
            (hit_dry, retal_dry),
            "non-adjacent unit must never suffer river penalty in melee_city_trade"
        );
    }

    #[test]
    fn arena_rivers_road_on_one_side_only_keeps_move_penalty() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, view::player_view};

        let (a, b, beyond, city_pos) = (off(6, 6), off(7, 6), off(8, 6), off(9, 6));
        let dir_ab = a.direction_to(b).expect("adjacent");

        for (road_a, road_b) in [(1u8, 0u8), (0u8, 1u8)] {
            let mut setup = GameSetup::all_ai(72);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Plains);
            map.set_river_edge(a, dir_ab);
            map.get_mut(a).unwrap().road = road_a;
            map.get_mut(b).unwrap().road = road_b;
            map.roaded = true;
            let mut st = blank_game(&setup, map);
            st.turn = 20;
            let cid = place_test_city(&mut st, PlayerId(1), city_pos);
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, a);
            for i in 0..st.map.len() {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, st.setup.seed, ARENA_WINDOW);
            let (a_a, b_a, bey_a) = (
                arena.to_arena(a).unwrap(),
                arena.to_arena(b).unwrap(),
                arena.to_arena(beyond).unwrap(),
            );
            assert!(
                arena.state.map.has_unbridged_river(a_a, b_a),
                "road on one side only ({road_a},{road_b}) must NOT bridge river"
            );
            let real_cost = st.unit_step_cost_from(&st.units[&uid], a, b);
            let arena_cost = arena
                .state
                .unit_step_cost_from(&arena.state.units[&uid], a_a, b_a);
            assert_eq!(arena_cost, real_cost);
            assert_eq!(arena_cost, Some(2));
            let av = player_view(&arena.state, PlayerId(0));
            let u = av.units.iter().find(|u| u.id == uid).unwrap();
            let dist = reachable_empty_hexes(&arena, &av, &view, u, 2);
            assert_eq!(dist.get(&b_a), Some(&2));
            assert!(
                !dist.contains_key(&bey_a),
                "single-side road ({road_a},{road_b}) must still pay +1 river crossing cost"
            );
        }
    }

    #[test]
    fn arena_rivers_roads_on_both_sides_waive_move_cost_but_keep_melee_penalty() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, view::player_view};

        let (a, b, beyond, city_pos) = (off(6, 6), off(7, 6), off(8, 6), off(9, 6));
        let dir_ab = a.direction_to(b).expect("adjacent");

        let build = |with_river: bool, with_foe: bool| {
            let mut setup = GameSetup::all_ai(73);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Plains);
            if with_river {
                map.set_river_edge(a, dir_ab);
            }
            map.get_mut(a).unwrap().road = 1;
            map.get_mut(b).unwrap().road = 1;
            map.roaded = true;
            let mut st = blank_game(&setup, map);
            st.turn = 20;
            let cid = place_test_city(&mut st, PlayerId(1), city_pos);
            let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, a);
            let foe = with_foe.then(|| spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, b));
            for i in 0..st.map.len() {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![uid],
            };
            let arena = Arena::from_view(&view, &theater, st.setup.seed, ARENA_WINDOW);
            (st, view, arena, uid, foe)
        };

        // 1. Movement penalty waived by bridge (roads on both sides).
        let (st_mv, view_mv, arena_mv, uid_mv, _) = build(true, false);
        let (a_a, b_a, bey_a) = (
            arena_mv.to_arena(a).unwrap(),
            arena_mv.to_arena(b).unwrap(),
            arena_mv.to_arena(beyond).unwrap(),
        );
        assert!(arena_mv.state.map.has_river_between(a_a, b_a));
        assert!(!arena_mv.state.map.has_unbridged_river(a_a, b_a));
        assert_eq!(
            arena_mv
                .state
                .unit_step_cost_from(&arena_mv.state.units[&uid_mv], a_a, b_a),
            st_mv.unit_step_cost_from(&st_mv.units[&uid_mv], a, b)
        );
        assert_eq!(
            arena_mv
                .state
                .unit_step_cost_from(&arena_mv.state.units[&uid_mv], a_a, b_a),
            Some(1)
        );
        let av = player_view(&arena_mv.state, PlayerId(0));
        let u = av.units.iter().find(|u| u.id == uid_mv).unwrap();
        let dist = reachable_empty_hexes(&arena_mv, &av, &view_mv, u, 2);
        assert_eq!(dist.get(&b_a), Some(&1));
        assert_eq!(
            dist.get(&bey_a),
            Some(&2),
            "roads on both sides bridge the river so Spearman reaches beyond"
        );

        // 2. Melee -20% river combat penalty STILL applies across a bridged river.
        let run_fight = |with_river: bool| {
            let (st, _, arena, uid, foe) = build(with_river, true);
            let foe = foe.unwrap();
            let mut real_sim = st.clone();
            let mut real_orders = BTreeMap::new();
            real_orders.insert(PlayerId(0), vec![Order::MoveUnit { unit: uid, to: b }]);
            play_tactical_turn(&mut real_sim, &real_orders);

            let mut arena_sim = arena.state.clone();
            let mut arena_orders = BTreeMap::new();
            arena_orders.insert(
                PlayerId(0),
                vec![Order::MoveUnit {
                    unit: uid,
                    to: arena.to_arena(b).unwrap(),
                }],
            );
            play_tactical_turn(&mut arena_sim, &arena_orders);

            assert_eq!(
                arena_sim.units.get(&uid).map_or(0, |u| u.hp),
                real_sim.units.get(&uid).map_or(0, |u| u.hp)
            );
            assert_eq!(
                arena_sim.units.get(&foe).map_or(0, |u| u.hp),
                real_sim.units.get(&foe).map_or(0, |u| u.hp)
            );
            (
                arena_sim.units.get(&uid).map_or(0, |u| u.hp),
                arena_sim.units.get(&foe).map_or(0, |u| u.hp),
            )
        };
        let (atk_bridged, def_bridged) = run_fight(true);
        let (atk_dry, def_dry) = run_fight(false);
        assert!(
            def_bridged > def_dry && atk_bridged < atk_dry,
            "bridge must NOT waive -20% melee river penalty: bridged=({atk_bridged},{def_bridged}) dry=({atk_dry},{def_dry})"
        );
    }

    #[test]
    fn arena_rivers_ranged_attack_has_no_river_penalty() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, view::player_view};

        let (a, b, city_pos) = (off(6, 6), off(7, 6), off(9, 6));
        let dir_ab = a.direction_to(b).expect("adjacent");

        let run_shot = |with_river: bool| {
            let mut setup = GameSetup::all_ai(74);
            (
                setup.width,
                setup.height,
                setup.legacy_all_war,
                setup.barbarians,
            ) = (20, 14, true, false);
            setup.players.truncate(2);
            setup.players[0].faction = Faction::Germany;
            setup.players[1].faction = Faction::India;
            let mut map = Map::new(20, 14, Terrain::Plains);
            if with_river {
                map.set_river_edge(a, dir_ab);
            }
            let mut st = blank_game(&setup, map);
            st.turn = 20;
            let cid = place_test_city(&mut st, PlayerId(1), city_pos);
            let archer = spawn_unit(&mut st, PlayerId(0), UnitKind::Archer, a);
            let foe = spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, b);
            for i in 0..st.map.len() {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
            legatum_core::visibility::update_explored(&mut st);
            let view = player_view(&st, PlayerId(0));
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: city_pos,
                city: Some(cid),
                enemy: PlayerId(1),
                units: vec![archer],
            };
            let arena = Arena::from_view(&view, &theater, st.setup.seed, ARENA_WINDOW);

            let mut real_sim = st.clone();
            let mut real_orders = BTreeMap::new();
            real_orders.insert(
                PlayerId(0),
                vec![Order::RangedAttack {
                    unit: archer,
                    target: b,
                }],
            );
            play_tactical_turn(&mut real_sim, &real_orders);

            let mut arena_sim = arena.state.clone();
            let mut arena_orders = BTreeMap::new();
            arena_orders.insert(
                PlayerId(0),
                vec![Order::RangedAttack {
                    unit: archer,
                    target: arena.to_arena(b).unwrap(),
                }],
            );
            play_tactical_turn(&mut arena_sim, &arena_orders);

            let real_hp = real_sim.units[&foe].hp;
            let arena_hp = arena_sim.units[&foe].hp;
            assert_eq!(arena_hp, real_hp);
            assert!(arena_hp < 100, "ranged shot must actually deal damage");
            arena_hp
        };

        let hp_river = run_shot(true);
        let hp_dry = run_shot(false);
        assert_eq!(
            hp_river, hp_dry,
            "ranged attacks across a river must take zero river penalty"
        );
    }

    #[test]
    fn arena_rivers_at_fog_closed_neutral_and_window_edge_are_safe() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, TeamId, rules::validate_orders, view::player_view};

        let center = off(10, 8);
        let win = Window::around(center, ARENA_WINDOW, 24, 20);
        // Rightmost tile inside the window so its East neighbor (dir 0) is strictly outside the window.
        let edge_tile = off(win.c0 + win.w - 1, 8);
        assert!(win.holds(edge_tile));
        assert!(!win.holds(edge_tile.neighbor(0)));

        // Interior playable pair inside the window.
        let in_a = off(8, 8);
        let in_b = off(9, 8);
        // Closed-neutral boundary pair inside the window.
        let neut_a = off(10, 6);
        let neut_b = off(11, 6);
        // Fog boundary pair inside the window (fog_b stays unexplored).
        let fog_a = off(6, 10);
        let fog_b = off(5, 10);

        let mut setup = GameSetup::all_ai(75);
        (
            setup.width,
            setup.height,
            setup.legacy_all_war,
            setup.barbarians,
        ) = (24, 20, false, false);
        setup.players.truncate(3);
        setup.players[0].faction = Faction::Germany;
        setup.players[1].faction = Faction::India;
        setup.players[2].faction = Faction::Rome;

        let mut map = Map::new(24, 20, Terrain::Plains);
        map.get_mut(neut_b).unwrap().owner = Some(PlayerId(2));
        map.set_river_edge(edge_tile, 0); // points outside arena window
        map.set_river_edge(in_a, in_a.direction_to(in_b).unwrap());
        map.set_river_edge(neut_a, neut_a.direction_to(neut_b).unwrap());
        map.set_river_edge(fog_a, fog_a.direction_to(fog_b).unwrap());

        let mut st = blank_game(&setup, map);
        st.turn = 25;
        set_test_war(&mut st, TeamId(0), TeamId(1));
        let cid = place_test_city(&mut st, PlayerId(1), center);
        st.cities.get_mut(&cid).unwrap().hp = 45;
        let u1 = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, in_a);
        let u2 = spawn_unit(&mut st, PlayerId(0), UnitKind::Archer, off(7, 8));
        spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, in_b);

        // Explore every tile EXCEPT fog_b (which is distance >= 3 from all Player 0 units).
        let fog_b_idx = st.map.index(fog_b).unwrap();
        for i in 0..st.map.len() {
            if i != fog_b_idx {
                st.player_mut(PlayerId(0)).explored.set(i);
            }
        }
        legatum_core::visibility::update_explored(&mut st);
        let view = player_view(&st, PlayerId(0));
        assert!(view.tile(fog_b).unwrap().terrain.is_none());

        let theater = Theater {
            kind: TheaterKind::Attack,
            center,
            city: Some(cid),
            enemy: PlayerId(1),
            units: vec![u1, u2],
        };
        let arena = Arena::from_view(&view, &theater, st.setup.seed, ARENA_WINDOW);

        // Unlocking the real ocean must not open fog or neutral borders in the cutout.
        let mut beta = view.clone();
        beta.rule_experiments.colonies = true;
        beta.research.known.extend([
            legatum_core::TechId::Sailing,
            legatum_core::colonies::OCEAN_TECH,
        ]);
        let sea = off(9, 7);
        let sea_index = beta.index(sea).unwrap();
        beta.tiles[sea_index].terrain = Some(Terrain::Ocean);
        let local = Arena::from_view(&beta, &theater, st.setup.seed, ARENA_WINDOW);
        for pos in [neut_b, fog_b] {
            let at = local.to_arena(pos).unwrap();
            assert!(!local.state.overseas(at));
            assert_eq!(local.state.tile_move_cost_for(beta.me, at), None);
        }
        let water = local.to_arena(sea).unwrap();
        assert_eq!(local.state.tile_move_cost_for(beta.me, water), Some(1));
        assert_eq!(local.state.map.get(water).unwrap().terrain, Terrain::Coast);

        // 1. Interior river edge preserved symmetrically.
        let (ia, ib) = (arena.to_arena(in_a).unwrap(), arena.to_arena(in_b).unwrap());
        assert!(arena.state.map.has_river_between(ia, ib));
        assert!(arena.state.map.has_river_between(ib, ia));

        // 2. Off-window, closed-neutral, and fog dangling edges cleanly stripped.
        let edge_a = arena.to_arena(edge_tile).unwrap();
        assert!(!arena.state.map.get(edge_a).unwrap().has_river_edge(0));
        let na = arena.to_arena(neut_a).unwrap();
        assert!(
            !arena
                .state
                .map
                .get(na)
                .unwrap()
                .has_river_edge(neut_a.direction_to(neut_b).unwrap())
        );
        let fa = arena.to_arena(fog_a).unwrap();
        assert!(
            !arena
                .state
                .map
                .get(fa)
                .unwrap()
                .has_river_edge(fog_a.direction_to(fog_b).unwrap())
        );

        // 3. Every remaining river edge in arena lies strictly between two in-window land tiles.
        for i in 0..arena.state.map.len() {
            let h = arena.state.map.hex_at(i);
            let mask = arena.state.map.tiles[i].river;
            for dir in 0..6 {
                if (mask & (1 << dir)) != 0 {
                    let nb = arena.state.map.get(h.neighbor(dir)).expect("in-window");
                    assert!(nb.terrain.is_land());
                    assert!(nb.has_river_edge((dir + 3) % 6));
                }
            }
        }

        // 4. End-to-end choose() stays panic-free and legal at both jtd=0 and jtd=3.
        let brain =
            ScriptedBrain::with_difficulty(Faction::Germany, 75, PlayerId(0), AiDifficulty::Hard);
        let scripted = vec![Order::SkipUnit { unit: u1 }, Order::SkipUnit { unit: u2 }];
        for depth in [0u8, 3u8] {
            let mut cfg = SearchConfig::experimental_tactics();
            cfg.joint_tactics_depth = depth;
            let alloc = crate::OperationAllocation::default();
            let (orders, _) = choose(&brain, &cfg, &view, scripted.clone(), &alloc);
            let errs = validate_orders(&st, PlayerId(0), &orders);
            assert!(errs.is_empty(), "depth {depth} invalid orders: {errs:?}");
        }
    }

    #[test]
    fn arena_rivers_window_odd_starting_row_preserves_odd_r_directions() {
        use legatum_core::game::spawn_unit;
        use legatum_core::{GameSetup, view::player_view};

        // Test centers where (cr - reach) is odd so Window::around must clamp r0 to even,
        // verifying all 6 odd-r directions (especially diagonals 1,2,4,5) on both odd & even rows.
        for (center, reach) in [(off(10, 8), 5), (off(10, 9), 6), (off(10, 11), 6)] {
            let (_, cr) = center.to_offset();
            assert_eq!(
                (cr - reach) & 1,
                1,
                "test case must exercise odd cr - reach clamping"
            );

            for pivot in [center, off(10, cr - 1)] {
                let mut setup = GameSetup::all_ai(76);
                (
                    setup.width,
                    setup.height,
                    setup.legacy_all_war,
                    setup.barbarians,
                ) = (24, 24, true, false);
                setup.players.truncate(2);
                setup.players[0].faction = Faction::Germany;
                setup.players[1].faction = Faction::India;
                let mut map = Map::new(24, 24, Terrain::Plains);
                // Place river edges on diagonal NE (dir 1) and SW (dir 4) plus East (dir 0)
                // around `pivot`, leaving NW (2), West (3), SE (5) dry.
                for dir in [0usize, 1, 4] {
                    map.set_river_edge(pivot, dir);
                }
                let mut st = blank_game(&setup, map);
                st.turn = 20;
                let cid = place_test_city(&mut st, PlayerId(1), off(center.to_offset().0 + 3, cr));
                let uid = spawn_unit(&mut st, PlayerId(0), UnitKind::Spearman, pivot);
                let diag_target = pivot.neighbor(1); // NE diagonal — breaks if odd-r parity shifts!
                let foe = spawn_unit(&mut st, PlayerId(1), UnitKind::Spearman, diag_target);
                for i in 0..st.map.len() {
                    st.player_mut(PlayerId(0)).explored.set(i);
                }
                legatum_core::visibility::update_explored(&mut st);
                let view = player_view(&st, PlayerId(0));
                let theater = Theater {
                    kind: TheaterKind::Attack,
                    center,
                    city: Some(cid),
                    enemy: PlayerId(1),
                    units: vec![uid],
                };
                let arena = Arena::from_view(&view, &theater, st.setup.seed, reach);
                assert_eq!(
                    arena.window.r0 & 1,
                    0,
                    "Window::around must produce an even r0"
                );
                let p_a = arena.to_arena(pivot).unwrap();
                for dir in 0..6 {
                    let nb_real = pivot.neighbor(dir);
                    let nb_a = arena.to_arena(nb_real).unwrap();
                    assert_eq!(
                        p_a.direction_to(nb_a),
                        Some(dir),
                        "odd-r direction {dir} shifted for center={center:?} pivot={pivot:?}"
                    );
                    assert_eq!(
                        arena.state.map.has_river_between(p_a, nb_a),
                        st.map.has_river_between(pivot, nb_real),
                        "river bit mismatch dir={dir} center={center:?} pivot={pivot:?}"
                    );
                    assert_eq!(
                        arena.state.map.has_river_between(nb_a, p_a),
                        st.map.has_river_between(nb_real, pivot),
                        "reverse river bit mismatch dir={dir} center={center:?} pivot={pivot:?}"
                    );
                }

                // Combat across diagonal NE river edge matches real core to 0 HP.
                let mut real_sim = st.clone();
                let mut real_orders = BTreeMap::new();
                real_orders.insert(
                    PlayerId(0),
                    vec![Order::MoveUnit {
                        unit: uid,
                        to: diag_target,
                    }],
                );
                play_tactical_turn(&mut real_sim, &real_orders);

                let mut arena_sim = arena.state.clone();
                let mut arena_orders = BTreeMap::new();
                arena_orders.insert(
                    PlayerId(0),
                    vec![Order::MoveUnit {
                        unit: uid,
                        to: arena.to_arena(diag_target).unwrap(),
                    }],
                );
                play_tactical_turn(&mut arena_sim, &arena_orders);

                assert_eq!(arena_sim.units[&uid].hp, real_sim.units[&uid].hp);
                assert_eq!(arena_sim.units[&foe].hp, real_sim.units[&foe].hp);
            }
        }
    }

    #[test]
    fn arena_a2_projects_pending_promotions_and_honors_vanguard_moves() {
        use legatum_core::rules::promotion;
        use legatum_core::{GameSetup, VeteranPerk, player_view};

        // Part 1 (A2b — non-vacuous end-to-end projection through `choose`):
        // Low-HP ungarrisoned enemy city at (8,6); friendly Archer at (7,6) triggers a real
        // Attack theater, while our tier-3-eligible Spearman at (5,6) is 3 hexes away (base
        // moves = 2, so it can ONLY storm (8,6) this turn if `choose_with_air` projects its
        // pending `Order::PromoteUnit { perk: Vanguard }` [+1 move -> 3] onto `view`!).
        let mut setup = GameSetup::all_ai(112);
        setup.players.truncate(2);
        setup.players[0].faction = legatum_core::Faction::India;
        setup.players[1].faction = legatum_core::Faction::Germany;
        setup.width = 16;
        setup.height = 12;
        setup.legacy_all_war = true;
        setup.barbarians = false;
        let map = Map::new(16, 12, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 40;
        let _my_city = place_test_city(&mut st, PlayerId(0), off(2, 6));
        let foe_city = place_test_city(&mut st, PlayerId(1), off(8, 6));
        st.cities.get_mut(&foe_city).unwrap().hp = 15;
        let my_spear = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(5, 6));
        let my_helper = place_test_unit(&mut st, PlayerId(0), UnitKind::Archer, off(7, 6));
        assert_eq!(st.unit_moves_of(&st.units[&my_spear]), 2);
        // Grant tier-3 XP with 2 prior perks so Spearman has Melee tier-3 `[Stalwart, Vanguard]`.
        let thresh = promotion::threshold_for(st.player(PlayerId(0)).faction, 3).unwrap();
        {
            let u = st.units.get_mut(&my_spear).unwrap();
            u.xp = thresh;
            u.promotions = vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];
        }
        let n_tiles = st.map.len();
        for i in 0..n_tiles {
            st.player_mut(PlayerId(0)).explored.set(i);
        }
        legatum_core::visibility::update_explored(&mut st);
        let view = player_view(&st, PlayerId(0));
        let sv = view.units.iter().find(|u| u.id == my_spear).unwrap();
        let choices = sv
            .promotion_choices
            .expect("tier-3 Spearman has promotion choices");
        assert!(
            choices.contains(&VeteranPerk::Vanguard),
            "Melee tier-3 choices must include Vanguard (+1 move)"
        );

        let brain = ScriptedBrain::new(st.player(PlayerId(0)).faction, 112, PlayerId(0));
        let cfg = SearchConfig::parse("k=0,jt,jtd=1").unwrap();
        // Control (no PromoteUnit): Spearman has only 2 moves and CANNOT capture (8,6) 3 hexes away.
        let scripted_no_promo = vec![
            Order::SkipUnit { unit: my_spear },
            Order::SkipUnit { unit: my_helper },
        ];
        let (out_no_promo, ev_no_promo) = choose(
            &brain,
            &cfg,
            &view,
            scripted_no_promo,
            &crate::OperationAllocation::default(),
        );
        assert!(
            ev_no_promo.is_some(),
            "Attack theater must actually run joint_tactics search"
        );
        assert!(
            !out_no_promo.contains(&Order::MoveUnit {
                unit: my_spear,
                to: off(8, 6),
            }),
            "without Vanguard projection, 2-move Spearman cannot storm enemy city 3 hexes away"
        );

        // Treatment (pending `PromoteUnit(Vanguard)`): `choose_with_air` projects Vanguard
        // (+1 move -> 3), preserves `Order::PromoteUnit` untouched, and storms (8,6) 3 hexes away!
        let scripted_with_promo = vec![
            Order::PromoteUnit {
                unit: my_spear,
                perk: VeteranPerk::Vanguard,
            },
            Order::SkipUnit { unit: my_spear },
            Order::SkipUnit { unit: my_helper },
        ];
        let (out_with_promo, ev_with_promo) = choose(
            &brain,
            &cfg,
            &view,
            scripted_with_promo,
            &crate::OperationAllocation::default(),
        );
        assert!(
            ev_with_promo.is_some(),
            "Attack theater must actually run joint_tactics search with pending promotion"
        );
        assert!(
            out_with_promo.contains(&Order::PromoteUnit {
                unit: my_spear,
                perk: VeteranPerk::Vanguard,
            }),
            "Order::PromoteUnit must survive joint_tactics::choose untouched"
        );
        assert!(
            out_with_promo.contains(&Order::MoveUnit {
                unit: my_spear,
                to: off(8, 6),
            }),
            "pending Vanguard (+1 move) projection must let Spearman storm enemy city 3 hexes away"
        );

        // Part 2 (A2a — `unit_portfolio`, `squad_restarts`, `fast_tactical_orders_inner`,
        // `fast_tactical_orders_state_v2`): verify Vanguard (+1 move, 2 -> 3) expands reachability
        // across all tactical selectors.
        let mut st2 = blank_game(&setup, Map::new(16, 12, Terrain::Plains));
        st2.turn = 40;
        let _my_city2 = place_test_city(&mut st2, PlayerId(0), off(2, 6));
        let _foe_city2 = place_test_city(&mut st2, PlayerId(1), off(12, 6));
        let my_u = place_test_unit(&mut st2, PlayerId(0), UnitKind::Spearman, off(5, 6));
        let _scout = place_test_unit(&mut st2, PlayerId(0), UnitKind::Scout, off(7, 5));
        let foe_u = place_test_unit(&mut st2, PlayerId(1), UnitKind::Spearman, off(8, 6));
        st2.units.get_mut(&foe_u).unwrap().hp = 20;
        st2.units
            .get_mut(&my_u)
            .unwrap()
            .promotions
            .push(VeteranPerk::Vanguard);
        let max_moves = st2.unit_moves_of(&st2.units[&my_u]);
        assert_eq!(max_moves, 3, "Vanguard must grant +1 move (2 -> 3)");
        st2.units.get_mut(&my_u).unwrap().moves_left = max_moves;
        legatum_core::visibility::update_explored(&mut st2);
        let view_v = player_view(&st2, PlayerId(0));
        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(8, 6),
            city: None,
            enemy: PlayerId(1),
            units: vec![my_u],
        };
        let arena = Arena::from_view(&view_v, &theater, 1, 6);
        let arena_view = player_view(&arena.state, PlayerId(0));
        let target_a = arena.to_arena(off(8, 6)).unwrap();
        let charge_order = Order::MoveUnit {
            unit: my_u,
            to: target_a,
        };
        let port = unit_portfolio(
            &arena,
            &arena_view,
            &view_v,
            my_u,
            &theater,
            &Order::SkipUnit { unit: my_u },
            false,
            PreservationWeights::from_decisions(&brain.planner_decisions()),
            TacticsProfile::from_config(&cfg),
            &BTreeSet::new(),
        );
        assert!(
            port.contains(&charge_order),
            "Vanguard Spearman 3 hexes away must get a melee attack option in unit_portfolio"
        );
        let restarts = squad_restarts(
            &arena,
            &arena_view,
            &view_v,
            &theater,
            &[Order::SkipUnit { unit: my_u }],
            &BTreeSet::new(),
            &BTreeSet::new(),
            TacticsProfile::from_config(&cfg),
            &BTreeSet::new(),
        );
        assert!(
            restarts
                .iter()
                .any(|(_, orders)| orders.contains(&charge_order)),
            "squad_restarts must honor u.max_moves for Vanguard +1 move"
        );
        let cont_v1 = fast_tactical_orders_inner(&arena.state, PlayerId(0), None, false, false);
        assert!(
            cont_v1.contains(&charge_order),
            "fast_tactical_orders_inner must honor state.unit_moves_of(u) for Vanguard +1 move"
        );
        let cont_v2 = fast_tactical_orders_state_v2(
            &arena.state,
            PlayerId(0),
            None,
            ContinuationMode::Standard,
        );
        assert!(
            cont_v2.contains(&charge_order),
            "fast_tactical_orders_state_v2 must honor state.unit_moves_of(u) for Vanguard +1 move"
        );
    }

    #[test]
    fn arena_a3_imports_visible_enemy_garrison_occupation_lock_for_active_combatants() {
        use legatum_core::rules::occupation;
        use legatum_core::{GameSetup, player_view};

        let mut setup = GameSetup::all_ai(113);
        setup.players.truncate(3);
        setup.width = 16;
        setup.height = 12;
        setup.legacy_all_war = false;
        setup.barbarians = false;
        let map = Map::new(16, 12, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 50;
        // Player 0 at war with Player 1; Player 1 also at war with Player 2 (non-combatant in P0 vs P1 theater).
        let (t0, t1, t2) = (
            st.team_of(PlayerId(0)),
            st.team_of(PlayerId(1)),
            st.team_of(PlayerId(2)),
        );
        set_test_war(&mut st, t0, t1);
        set_test_war(&mut st, t1, t2);
        let _my_city = place_test_city(&mut st, PlayerId(0), off(2, 6));
        let foe_city_vs_me = place_test_city(&mut st, PlayerId(1), off(7, 6));
        let foe_city_vs_p2 = place_test_city(&mut st, PlayerId(1), off(11, 4));
        let _p2_city = place_test_city(&mut st, PlayerId(2), off(14, 1));
        st.cities.get_mut(&foe_city_vs_me).unwrap().occupied_from = Some(PlayerId(0));
        st.cities.get_mut(&foe_city_vs_p2).unwrap().occupied_from = Some(PlayerId(2));

        let my_u = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 6));
        let foe_gar_me = place_test_unit(&mut st, PlayerId(1), UnitKind::Archer, off(7, 6));
        let foe_gar_p2 = place_test_unit(&mut st, PlayerId(1), UnitKind::Archer, off(11, 4));
        // Add an extra friendly scout near (11,4) so foe_gar_p2 is visible to Player 0.
        let _scout = place_test_unit(&mut st, PlayerId(0), UnitKind::Scout, off(10, 4));
        let archer = place_test_unit(&mut st, PlayerId(0), UnitKind::Archer, off(9, 4));
        st.cities.get_mut(&foe_city_vs_p2).unwrap().hp = 0;
        st.units.get_mut(&foe_gar_p2).unwrap().hp = 1;

        legatum_core::visibility::update_explored(&mut st);
        let view = player_view(&st, PlayerId(0));
        assert_eq!(
            view.units
                .iter()
                .find(|u| u.id == foe_gar_me)
                .unwrap()
                .occupation_lock,
            Some(PlayerId(0))
        );
        assert_eq!(
            view.units
                .iter()
                .find(|u| u.id == foe_gar_p2)
                .unwrap()
                .occupation_lock,
            Some(PlayerId(2))
        );

        let theater = Theater {
            kind: TheaterKind::Attack,
            center: off(7, 6),
            city: Some(foe_city_vs_me),
            enemy: PlayerId(1),
            units: vec![my_u],
        };
        let arena = Arena::from_view(&view, &theater, 1, 6);

        // Active-combatant lock (from Player 0) is imported and enforced by `occupation::lock`.
        assert_eq!(
            arena.state.cities[&foe_city_vs_me].occupied_from,
            Some(PlayerId(0))
        );
        assert!(
            occupation::lock(&arena.state, &arena.state.units[&foe_gar_me]).is_some(),
            "enemy garrison locked against me must be locked in Arena"
        );
        assert!(
            legatum_core::limited_wars::is_occupied(
                &arena.state,
                &arena.state.cities[&foe_city_vs_me]
            ),
            "the Arena plays the game's occupation rule"
        );
        assert!(
            occupation::ranged_refusal(&arena.state, &arena.state.units[&foe_gar_me]).is_some(),
            "locked enemy archer garrison cannot shoot out in Arena"
        );

        // So is the lock of a third empire, whose army stays out of the arena.
        assert_eq!(
            arena.state.cities[&foe_city_vs_p2].occupied_from,
            Some(PlayerId(2))
        );
        assert!(occupation::lock(&arena.state, &arena.state.units[&foe_gar_p2]).is_some());
        assert!(
            occupation::ranged_refusal(&arena.state, &arena.state.units[&foe_gar_p2]).is_some()
        );
        assert!(arena.state.units.values().all(|u| u.owner != PlayerId(2)));
        // When that garrison falls the city goes home to its owner, as in the game.
        let target = arena.state.cities[&foe_city_vs_p2].pos;
        for (state, target) in [(&st, off(11, 4)), (&arena.state, target)] {
            let shot = Order::RangedAttack {
                unit: archer,
                target,
            };
            let orders = BTreeMap::from([(PlayerId(0), vec![shot])]);
            let (after, _) = legatum_core::rules::resolve_tactical_turn(state, &orders);
            assert_eq!(after.cities[&foe_city_vs_p2].owner, PlayerId(2));
        }
    }

    #[test]
    fn arena_a5c_opens_mutually_passable_non_combatant_tiles_and_respects_all_guards() {
        use legatum_core::rules::units::{pillage_blocker, resting_heal};
        use legatum_core::{GameSetup, player_view};

        let mut setup = GameSetup::all_ai(115);
        setup.players.truncate(5);
        setup.width = 18;
        setup.height = 14;
        setup.legacy_all_war = false;
        setup.barbarians = true;
        let map = Map::new(18, 14, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 60;
        let t = |p: u8| st.team_of(PlayerId(p));
        // P0 at war with P1.
        let (t0, t1, t2, t3) = (t(0), t(1), t(2), t(3));
        set_test_war(&mut st, t0, t1);
        let dip = st.diplomacy.as_mut().unwrap();
        // P2: mutual Open Borders with BOTH P0 and P1.
        dip.open_borders
            .insert(legatum_core::diplomacy::pair(t0, t2));
        dip.open_borders
            .insert(legatum_core::diplomacy::pair(t1, t2));
        // P3: one-sided Open Borders (P0 only, NOT P1).
        dip.open_borders
            .insert(legatum_core::diplomacy::pair(t0, t3));

        let _my_city = place_test_city(&mut st, PlayerId(0), off(4, 6));
        let _foe_city = place_test_city(&mut st, PlayerId(1), off(11, 6));
        let p2_city = place_test_city(&mut st, PlayerId(2), off(8, 3));
        let _ = p2_city;

        let my_u = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 6));
        let _foe_u = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(9, 6));

        // Paint test tiles inside window around center (8,6):
        // (7,5): P2 mutual-OB empty improved tile -> OPEN (Plains, owner=None, road preserved).
        let open_hex = off(7, 5);
        st.map.get_mut(open_hex).unwrap().owner = Some(PlayerId(2));
        st.map.get_mut(open_hex).unwrap().road = 1;
        st.map.get_mut(open_hex).unwrap().improved = true;
        // (7,7): P2 mutual-OB tile holding a P2 ground unit -> CLOSED (Ocean).
        let p2_unit_hex = off(7, 7);
        st.map.get_mut(p2_unit_hex).unwrap().owner = Some(PlayerId(2));
        let _p2_u = place_test_unit(&mut st, PlayerId(2), UnitKind::Spearman, p2_unit_hex);
        // (8,5): P3 one-sided OB -> CLOSED (Ocean).
        let onesided_hex = off(8, 5);
        st.map.get_mut(onesided_hex).unwrap().owner = Some(PlayerId(3));
        // (6,5): Unowned Plains tile holding a Barbarian -> UNTOUCHED (remains Plains!).
        let barb_unowned_hex = off(6, 5);
        st.map.get_mut(barb_unowned_hex).unwrap().owner = None;
        let _barb = place_test_unit(
            &mut st,
            PlayerId::BARBARIAN,
            UnitKind::Spearman,
            barb_unowned_hex,
        );

        // Ensure all tiles are visible to P0.
        let n = st.map.len();
        for i in 0..n {
            st.player_mut(PlayerId(0)).explored.set(i);
        }
        legatum_core::visibility::update_explored(&mut st);
        let view = player_view(&st, PlayerId(0));

        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(8, 6),
            city: None,
            enemy: PlayerId(1),
            units: vec![my_u],
        };
        let arena = Arena::from_view(&view, &theater, 1, 6);

        let tile_at = |h: Hex| arena.state.map.get(arena.to_arena(h).unwrap()).unwrap();
        assert_eq!(tile_at(open_hex).terrain, Terrain::Plains);
        assert_eq!(tile_at(open_hex).owner, None);
        assert_eq!(tile_at(open_hex).road, 1);
        assert_eq!(tile_at(p2_unit_hex).terrain, Terrain::Ocean);
        assert_eq!(tile_at(off(8, 3)).terrain, Terrain::Ocean); // P2 non-combatant city
        assert_eq!(tile_at(onesided_hex).terrain, Terrain::Ocean);
        assert_eq!(
            tile_at(barb_unowned_hex).terrain,
            Terrain::Plains,
            "unowned tile holding a Barbarian must NEVER be turned into Ocean"
        );

        // Verify core pillage_blocker refusal and exact resting_heal parity on opened improved tile.
        let mut st_heal = st.clone();
        st_heal.units.get_mut(&my_u).unwrap().pos = open_hex;
        st_heal.units.get_mut(&my_u).unwrap().hp = 50;
        let mut arena_heal = arena.state.clone();
        let open_a = arena.to_arena(open_hex).unwrap();
        arena_heal.units.get_mut(&my_u).unwrap().pos = open_a;
        arena_heal.units.get_mut(&my_u).unwrap().hp = 50;
        assert!(
            pillage_blocker(&arena_heal, PlayerId(0), &arena_heal.units[&my_u]).is_some(),
            "opened non-combatant tile with owner=None must never be pillageable"
        );
        assert_eq!(
            resting_heal(&arena_heal, &arena_heal.units[&my_u]),
            resting_heal(&st_heal, &st_heal.units[&my_u]),
            "resting_heal on opened non-combatant tile must match core exactly"
        );
    }

    #[test]
    fn arena_a5c_covers_alliance_cobelligerent_courier_hall_and_rivers() {
        use legatum_core::diplomacy::RelationState;
        use legatum_core::{BuildingKind, GameSetup, player_view};

        let mut setup = GameSetup::all_ai(116);
        setup.players.truncate(5);
        setup.players[4].faction = legatum_core::Faction::Mongols;
        setup.width = 18;
        setup.height = 14;
        setup.legacy_all_war = false;
        setup.barbarians = false;
        let map = Map::new(18, 14, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 60;
        let t = |p: u8| st.team_of(PlayerId(p));
        let (t0, t1, t2, t3) = (t(0), t(1), t(2), t(3));

        // P0 at War with P1.
        set_test_war(&mut st, t0, t1);
        // P2: co-belligerent ally (allied with P0, at War with P1 -> mutually passable!).
        set_test_war(&mut st, t2, t1);
        {
            let dip = st.diplomacy.as_mut().unwrap();
            dip.meet(t0, t2);
            if let Some(r) = dip.relations.iter_mut().find(|r| r.between(t0, t2)) {
                r.state = RelationState::Alliance;
            } else {
                dip.relations.push(legatum_core::diplomacy::Relation {
                    a: t0,
                    b: t2,
                    state: RelationState::Alliance,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 0,
                    security: None,
                    war_id: None,
                    declarers: vec![],
                });
            }
            // P3: mutual Alliance with BOTH P0 and P1.
            for other in [t0, t1] {
                dip.meet(other, t3);
                if let Some(r) = dip.relations.iter_mut().find(|r| r.between(other, t3)) {
                    r.state = RelationState::Alliance;
                } else {
                    dip.relations.push(legatum_core::diplomacy::Relation {
                        a: other,
                        b: t3,
                        state: RelationState::Alliance,
                        effective_turn: 1,
                        guarantee_until: 0,
                        version: 0,
                        security: None,
                        war_id: None,
                        declarers: vec![],
                    });
                }
            }
        }
        let _my_city = place_test_city(&mut st, PlayerId(0), off(3, 6));
        let _foe_city = place_test_city(&mut st, PlayerId(1), off(12, 6));
        // P4 holds a Yam Relay Station (CourierHall) -> open to every empire.
        let p4_city = place_test_city(&mut st, PlayerId(4), off(14, 2));
        st.cities
            .get_mut(&p4_city)
            .unwrap()
            .buildings
            .insert(BuildingKind::YamRelayStation);
        st.player_mut(PlayerId(4)).hall_city = Some(p4_city);

        let my_u = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(6, 6));
        let _foe_u = place_test_unit(&mut st, PlayerId(1), UnitKind::Spearman, off(9, 6));

        let cobell_hex = off(7, 5);
        let cobell_nb = cobell_hex.neighbor(0); // East neighbor (8,5), unowned Plains
        let alliance_hex = off(7, 7);
        let courier_hex = off(8, 7);
        st.map.get_mut(cobell_hex).unwrap().owner = Some(PlayerId(2));
        st.map.get_mut(alliance_hex).unwrap().owner = Some(PlayerId(3));
        st.map.get_mut(courier_hex).unwrap().owner = Some(PlayerId(4));
        // Paint river between opened `cobell_hex` and playable `cobell_nb`.
        st.map.set_river_edge(cobell_hex, 0);

        let n = st.map.len();
        for i in 0..n {
            st.player_mut(PlayerId(0)).explored.set(i);
        }
        legatum_core::visibility::update_explored(&mut st);
        let view_open = player_view(&st, PlayerId(0));
        let theater = Theater {
            kind: TheaterKind::Field,
            center: off(8, 6),
            city: None,
            enemy: PlayerId(1),
            units: vec![my_u],
        };
        let arena_open = Arena::from_view(&view_open, &theater, 1, 6);
        let tile_open = |h: Hex| {
            arena_open
                .state
                .map
                .get(arena_open.to_arena(h).unwrap())
                .unwrap()
        };
        assert_eq!(tile_open(cobell_hex).terrain, Terrain::Plains);
        assert_eq!(tile_open(cobell_hex).owner, None);
        assert_eq!(tile_open(alliance_hex).terrain, Terrain::Plains);
        assert_eq!(tile_open(courier_hex).terrain, Terrain::Plains);
        assert!(
            arena_open.state.map.has_river_between(
                arena_open.to_arena(cobell_hex).unwrap(),
                arena_open.to_arena(cobell_nb).unwrap()
            ),
            "river edge between opened co-belligerent tile and playable land neighbor must be preserved"
        );
    }

    #[test]
    fn melee_city_trade_v2_matches_core_plan_fight() {
        use legatum_core::rules::battle::{self, FightKind, Target};
        use legatum_core::{BuildingKind, GameSetup, TechId, resources};

        let me = PlayerId(0);
        let foe = PlayerId(1);
        // (Walls HP left, None = unwalled) x river x supply shortage x every melee kind, HP and Siege.
        for walls_left in [None, Some(5), Some(100)] {
            for (river, short) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut setup = GameSetup::all_ai(99);
                setup.players.truncate(2);
                setup.width = 16;
                setup.height = 12;
                setup.legacy_all_war = true;
                setup.barbarians = false;
                setup.rule_experiments.industry = true;
                let mut st = blank_game(&setup, Map::new(16, 12, Terrain::Plains));
                st.player_mut(me).techs.insert(TechId::Mathematics);
                place_test_city(&mut st, me, off(3, 6));
                let cid = place_test_city(&mut st, foe, off(8, 6));
                let c = st.cities.get_mut(&cid).unwrap();
                c.population = 4;
                if let Some(left) = walls_left {
                    c.buildings.insert(BuildingKind::Walls);
                    c.walls_damage = c.walls_max_hp() - left;
                }
                let from = off(7, 6);
                if river {
                    let dir = from.direction_to(off(8, 6)).unwrap();
                    st.map.set_river_edge(from, dir);
                }
                let mut ids = Vec::new();
                for kind in UnitKind::ALL {
                    if !is_combat_unit(kind) || !data::attacks_in_melee(kind) {
                        continue;
                    }
                    for (hp, siege) in [(100, false), (55, false), (100, true)] {
                        let id = place_test_unit(&mut st, me, kind, from);
                        let u = st.units.get_mut(&id).unwrap();
                        (u.hp, u.siege) = (hp, siege);
                        ids.push(id);
                    }
                }
                if short {
                    resources::update_supply(&mut st, &mut Vec::new());
                }
                let c = &st.cities[&cid];
                let city_defs = [0, 1].map(|covered| {
                    legatum_core::combat::city_defense_vs_total(
                        st.setup.rule_experiments,
                        st.player(foe).faction,
                        c.population,
                        c.wall_tier(),
                        covered,
                        c.hp,
                        st.era_of(foe),
                    )
                });
                for id in ids {
                    let u = &st.units[&id];
                    let got = melee_city_trade_v2(
                        &st,
                        u,
                        st.unit_stats_of(u).strength,
                        c.pos,
                        city_defs,
                        c.wall_tier(),
                        c.hp,
                        c.walls_hp(),
                    );
                    let f = battle::plan_fight(&st, id, Target::City(cid), FightKind::Melee);
                    let hit = legatum_core::combat::city_hit(
                        c.walls_hp(),
                        c.hp,
                        f.damage_to_defender,
                        f.wall_percent,
                    );
                    assert_eq!(
                        got,
                        (hit.walls + hit.hp, f.damage_to_attacker),
                        "{:?} hp={} siege={} walls={walls_left:?} river={river} short={short}",
                        u.kind,
                        u.hp,
                        u.siege
                    );
                }
            }
        }
    }

    #[test]
    fn fast_tactical_orders_state_v2_order_guards_cover_spillover_and_shortages() {
        use legatum_core::resources::{self, Resource};
        use legatum_core::{BuildingKind, GameSetup, TechId};

        let me = PlayerId(0);
        let foe = PlayerId(1);
        let base_state = |supply_me: Option<Resource>, supply_foe: Option<Resource>| {
            let mut setup = GameSetup::all_ai(101);
            setup.players.truncate(2);
            setup.width = 16;
            setup.height = 12;
            setup.legacy_all_war = true;
            setup.barbarians = false;
            let mut map = Map::new(16, 12, Terrain::Plains);
            if let Some(res) = supply_me {
                let t = map.get_mut(off(2, 6)).unwrap();
                t.owner = Some(me);
                t.resource = Some(res);
            }
            if let Some(res) = supply_foe {
                let t = map.get_mut(off(12, 6)).unwrap();
                t.owner = Some(foe);
                t.resource = Some(res);
            }
            let mut st = blank_game(&setup, map);
            st.turn = 80;
            st.player_mut(me).techs.insert(TechId::Mathematics);
            st.player_mut(me).techs.insert(TechId::IronWorking);
            st.player_mut(me).techs.insert(TechId::Chivalry);
            st.player_mut(me).techs.insert(TechId::Gunpowder);
            st.player_mut(me).techs.insert(TechId::Steel);
            st.player_mut(foe).techs.insert(TechId::Masonry);
            st.player_mut(foe).techs.insert(TechId::IronWorking);
            st.player_mut(foe).techs.insert(TechId::Chivalry);
            place_test_city(&mut st, me, off(3, 6));
            let cid = place_test_city(&mut st, foe, off(9, 6));
            (st, cid)
        };

        // 1. `fire_city` siege cover: siege-equipped Archer lowers city_def from city_defs[0] to
        //    city_defs[1] so its `est_city_dmg` clears `eff_hp`, unlocking a low-HP Spearman storm.
        {
            let (mut st, cid) = base_state(None, None);
            {
                let c = st.cities.get_mut(&cid).unwrap();
                c.buildings.insert(BuildingKind::Walls);
                c.population = 4;
                c.walls_damage = c.walls_max_hp(); // 0 wall HP left: isolates covered city_def!
            }
            let arch = place_test_unit(&mut st, me, UnitKind::Archer, off(7, 6));
            st.units.get_mut(&arch).unwrap().siege = true;
            assert!(legatum_core::rules::battle::siege_cover(&st, &st.units[&arch]) > 0);
            let spear = place_test_unit(&mut st, me, UnitKind::Spearman, off(8, 6));
            // hp < 25 so Spearman ONLY storms in CityRush when `eff_hp <= est_city_dmg`.
            st.units.get_mut(&spear).unwrap().hp = 20;
            let arch_atk = st.unit_stats_of(&st.units[&arch]).ranged
                + data::siege_city_bonus(UnitKind::Archer);
            let dmg_at = |chp: i32, cov: u8| {
                let c = &st.cities[&cid];
                let def = legatum_core::combat::city_defense_vs_total(
                    st.setup.rule_experiments,
                    st.player(foe).faction,
                    c.population,
                    c.wall_tier(),
                    cov,
                    chp,
                    st.era_of(foe),
                );
                legatum_core::combat::damage(arch_atk, def, 100)
            };
            let target_hp = (1..=data::CITY_HP)
                .find(|&h| dmg_at(h, 0) < h && h <= dmg_at(h, 1))
                .expect(
                    "must exist a city HP strictly between uncovered and covered Archer damage",
                );
            st.cities.get_mut(&cid).unwrap().hp = target_hp;
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::CityRush);
            assert!(
                orders.contains(&Order::MoveUnit {
                    unit: spear,
                    to: off(9, 6),
                }),
                "covered Archer `fire_city` must clear eff_hp={target_hp} and unlock Spearman storm (got {orders:?})"
            );
        }

        // 2. `fire_city` `city_hit` spillover: uncovered Archer breaking last 2 wall HP spills
        //    remaining damage into city HP at full rate, clearing `eff_hp` where `raw*50/100` fails.
        {
            let (mut st, cid) = base_state(None, None);
            {
                let c = st.cities.get_mut(&cid).unwrap();
                c.buildings.insert(BuildingKind::Walls);
                c.population = 3;
                c.walls_damage = c.walls_max_hp() - 2; // 2 wall HP left
            }
            let arch = place_test_unit(&mut st, me, UnitKind::Archer, off(7, 6));
            let spear = place_test_unit(&mut st, me, UnitKind::Spearman, off(8, 6));
            st.units.get_mut(&spear).unwrap().hp = 26;
            let c = &st.cities[&cid];
            let def0 = legatum_core::combat::city_defense_vs_total(
                st.setup.rule_experiments,
                st.player(foe).faction,
                c.population,
                c.wall_tier(),
                0,
                c.hp,
                st.era_of(foe),
            );
            let arch_atk = st.unit_stats_of(&st.units[&arch]).ranged;
            let raw = legatum_core::combat::damage(arch_atk, def0, 100);
            let old_est = raw * 50 / 100;
            let spill = legatum_core::combat::city_hit(2, 100, raw, 50);
            let new_est = spill.walls + spill.hp;
            assert!(
                new_est > old_est + 1,
                "raw={raw} old={old_est} new={new_est}"
            );
            // Set city.hp so eff_hp = 2 + city.hp lies strictly between old_est and new_est.
            let target_hp = new_est - 2;
            assert!(old_est < 2 + target_hp && 2 + target_hp <= new_est);
            st.cities.get_mut(&cid).unwrap().hp = target_hp;
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::CityRush);
            assert!(
                orders.contains(&Order::MoveUnit {
                    unit: spear,
                    to: off(9, 6),
                }),
                "fire_city spillover must clear eff_hp={} (old_est={old_est}, new_est={new_est}; got {orders:?})",
                2 + target_hp
            );
        }

        // 3. `foes` shortage penalty: unsupplied enemy Knight drops defense by 25%, tipping
        //    DefensiveHold melee threshold from skip to attack.
        {
            let (mut st, cid) = base_state(None, None);
            let spear = place_test_unit(&mut st, me, UnitKind::Spearman, off(6, 6));
            let foe_knight = place_test_unit(&mut st, foe, UnitKind::Knight, off(7, 6));
            resources::update_supply(&mut st, &mut Vec::new());
            assert!(resources::unit_is_unsupplied(&st, &st.units[&foe_knight]));
            let my_s = st.unit_stats_of(&st.units[&spear]).strength;
            let fk_base = st.unit_stats_of(&st.units[&foe_knight]).strength;
            let fk_short = fk_base - resources::unsupplied_penalty(fk_base);
            // Pick foe HP strictly between supplied and unsupplied DefensiveHold cutoffs (115%).
            let fhp = (my_s * 100 * 100 / (fk_base * 115)) + 4;
            assert!(my_s * 100 * 100 < fk_base * fhp * 115);
            assert!(my_s * 100 * 100 >= fk_short * fhp * 115);
            st.units.get_mut(&foe_knight).unwrap().hp = fhp;
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::DefensiveHold);
            assert!(
                orders.contains(&Order::MoveUnit {
                    unit: spear,
                    to: off(7, 6),
                }),
                "foes shortage must lower foe Knight strength ({fk_base}->{fk_short}) and trigger attack (got {orders:?})"
            );
        }

        // 4. Ranged shortage in `est_ranged_dmg` AND `fire_city`:
        //    (a) Unsupplied Artillery in CityRush no longer estimates a kill on a >25 HP unit -> shoots city.
        {
            let (mut st, cid) = base_state(None, None);
            let art = place_test_unit(&mut st, me, UnitKind::Artillery, off(7, 6));
            let foe_spear = place_test_unit(&mut st, foe, UnitKind::Spearman, off(6, 6));
            resources::update_supply(&mut st, &mut Vec::new());
            assert!(resources::unit_is_unsupplied(&st, &st.units[&art]));
            let r_base = st.unit_stats_of(&st.units[&art]).ranged;
            let r_short = r_base - resources::unsupplied_penalty(r_base);
            let f_str = st.unit_stats_of(&st.units[&foe_spear]).strength;
            let dmg_sup = legatum_core::combat::damage(r_base, f_str, 100);
            let dmg_unsup = legatum_core::combat::damage(r_short, f_str, 100);
            assert!(dmg_sup > dmg_unsup + 2 && dmg_unsup >= 25);
            let foe_hp = dmg_unsup + 2;
            assert!(foe_hp > 25 && foe_hp > dmg_unsup && foe_hp <= dmg_sup);
            st.units.get_mut(&foe_spear).unwrap().hp = foe_hp;
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::CityRush);
            assert!(
                orders.contains(&Order::RangedAttack {
                    unit: art,
                    target: off(9, 6),
                }),
                "unsupplied Artillery must not falsely estimate a kill at hp={foe_hp} (dmg_unsup={dmg_unsup}, dmg_sup={dmg_sup}; got {orders:?})"
            );
        }
        //    (b) Unsupplied Artillery `fire_city` estimate is lower -> low-HP Spearman does NOT suicide-storm.
        {
            let (mut st, cid) = base_state(None, None);
            {
                let c = st.cities.get_mut(&cid).unwrap();
                c.buildings.insert(BuildingKind::Walls);
                c.population = 4;
                c.hp = data::CITY_HP;
            }
            let art = place_test_unit(&mut st, me, UnitKind::Artillery, off(7, 6));
            let spear = place_test_unit(&mut st, me, UnitKind::Spearman, off(8, 6));
            st.units.get_mut(&spear).unwrap().hp = 20;
            resources::update_supply(&mut st, &mut Vec::new());
            assert!(resources::unit_is_unsupplied(&st, &st.units[&art]));
            let c = &st.cities[&cid];
            let covered = legatum_core::rules::battle::siege_cover(&st, &st.units[&art]);
            let def1 = legatum_core::combat::city_defense_vs_total(
                st.setup.rule_experiments,
                st.player(foe).faction,
                c.population,
                c.wall_tier(),
                usize::from(covered > 0) as u8,
                c.hp,
                st.era_of(foe),
            );
            let r_base = st.unit_stats_of(&st.units[&art]).ranged;
            let r_unsup = r_base - resources::unsupplied_penalty(r_base);
            let bonus = data::siege_city_bonus(UnitKind::Artillery);
            let raw_sup = legatum_core::combat::damage(r_base + bonus, def1, 100);
            let raw_unsup = legatum_core::combat::damage(r_unsup + bonus, def1, 100);
            assert!(
                raw_sup > raw_unsup + 15,
                "raw_sup={raw_sup} raw_unsup={raw_unsup}"
            );
            // Keep city.hp == CITY_HP so city_def stays exact; adjust only remaining wall HP so
            // eff_hp = walls_hp + CITY_HP lies strictly between raw_unsup and raw_sup.
            let walls_max = st.cities[&cid].walls_max_hp();
            let target_eff = (raw_unsup + 10).max(data::CITY_HP + 1);
            let walls_hp = (target_eff - data::CITY_HP).clamp(1, walls_max);
            st.cities.get_mut(&cid).unwrap().walls_damage = walls_max - walls_hp;
            let wall_pct = legatum_core::combat::wall_damage_percent(
                st.cities[&cid].wall_tier(),
                covered,
                false,
            );
            let hit_sup =
                legatum_core::combat::city_hit(walls_hp, data::CITY_HP, raw_sup, wall_pct);
            let hit_unsup =
                legatum_core::combat::city_hit(walls_hp, data::CITY_HP, raw_unsup, wall_pct);
            let est_sup = hit_sup.walls + hit_sup.hp;
            let est_unsup = hit_unsup.walls + hit_unsup.hp;
            let eff_hp = walls_hp + data::CITY_HP;
            assert!(
                est_unsup < eff_hp && eff_hp <= est_sup,
                "est_unsup={est_unsup} eff={eff_hp} est_sup={est_sup}"
            );
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::CityRush);
            assert!(
                !orders.contains(&Order::MoveUnit {
                    unit: spear,
                    to: off(9, 6),
                }),
                "unsupplied Artillery fire_city must not overestimate city dmg ({est_unsup} vs {est_sup}) and trigger Spearman storm (got {orders:?})"
            );
        }

        // 5. Melee Pass 2 shortage (`my_str`): unsupplied own Knight drops `my_str` by 25%,
        //    tipping Standard melee trade check (`70%`) from attack to skip.
        {
            let (mut st, cid) = base_state(None, Some(Resource::Iron));
            let my_knight = place_test_unit(&mut st, me, UnitKind::Knight, off(6, 6));
            let foe_knight = place_test_unit(&mut st, foe, UnitKind::Knight, off(7, 6));
            resources::update_supply(&mut st, &mut Vec::new());
            assert!(resources::unit_is_unsupplied(&st, &st.units[&my_knight]));
            assert!(!resources::unit_is_unsupplied(&st, &st.units[&foe_knight]));
            let k_base = st.unit_stats_of(&st.units[&my_knight]).strength;
            let k_short = k_base - resources::unsupplied_penalty(k_base);
            st.units.get_mut(&my_knight).unwrap().hp = 60;
            st.units.get_mut(&foe_knight).unwrap().hp = 75;
            assert!(k_base * 60 * 100 >= k_base * 75 * 70);
            assert!(k_short * 60 * 100 < k_base * 75 * 70);
            let orders =
                fast_tactical_orders_state_v2(&st, me, Some(cid), ContinuationMode::Standard);
            assert!(
                !orders.contains(&Order::MoveUnit {
                    unit: my_knight,
                    to: off(7, 6),
                }),
                "unsupplied own Knight must drop my_str ({k_base}->{k_short}) and decline unfavorable trade (got {orders:?})"
            );
        }
    }

    #[test]
    fn arena_cities_keep_their_legal_owner_with_garrison_locks_and_fog_controls() {
        use legatum_core::{GameSetup, TeamId, player_view};

        let mut setup = GameSetup::all_ai(98);
        setup.players.truncate(4);
        // P0 & P1 share Team 0 (teammates); P2 is Team 2 (at War with Team 0); P3 is Team 3 (Peace).
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(0);
        setup.players[2].team = TeamId(2);
        setup.players[3].team = TeamId(3);
        setup.width = 24;
        setup.height = 14;
        setup.legacy_all_war = false;
        setup.barbarians = false;
        let map = Map::new(24, 14, Terrain::Plains);
        let mut st = blank_game(&setup, map);
        st.turn = 45;
        set_test_war(&mut st, TeamId(0), TeamId(2));
        if let Some(dip) = st.diplomacy.as_mut() {
            dip.meet(TeamId(0), TeamId(3));
        }

        let p0_home = place_test_city(&mut st, PlayerId(0), off(3, 6));
        let _p1_home = place_test_city(&mut st, PlayerId(1), off(3, 2));
        let p3_home = place_test_city(&mut st, PlayerId(3), off(11, 2));

        // 1. Visible ungarrisoned P2 city formerly P0's -> should import `Some(PlayerId(0))`.
        let lib_own = place_test_city(&mut st, PlayerId(2), off(8, 6));
        st.cities.get_mut(&lib_own).unwrap().occupied_from = Some(PlayerId(0));
        st.cities.get_mut(&lib_own).unwrap().hp = 0;

        // 2. Visible ungarrisoned P2 city formerly teammate P1's -> stays P1's, to go home when freed.
        let lib_ally = place_test_city(&mut st, PlayerId(2), off(8, 9));
        st.cities.get_mut(&lib_ally).unwrap().occupied_from = Some(PlayerId(1));

        // 3. Ordinary visible P2 city (never ours) -> `CityView.occupation_lock == Some(P2)` -> stays `None`.
        let ordinary_enemy = place_test_city(&mut st, PlayerId(2), off(11, 6));

        // 4. Visible P2 city formerly teammate P1's WITH a visible garrison carrying lock `Some(P1)`:
        //    P1's army stays out of the arena, but its claim and the garrison's lock hold.
        let a3_city = place_test_city(&mut st, PlayerId(2), off(11, 9));
        st.cities.get_mut(&a3_city).unwrap().occupied_from = Some(PlayerId(1));
        let _a3_gar = place_test_unit(&mut st, PlayerId(2), UnitKind::Spearman, off(11, 9));

        // 5. Visible P2 city formerly neutral P3's WITH a visible garrison carrying lock `Some(P3)`:
        //    we are at Peace with P3, so taking it sends it home: no lock for us, and P3 stays its owner.
        let third_party_city = place_test_city(&mut st, PlayerId(2), off(14, 9));
        st.cities.get_mut(&third_party_city).unwrap().occupied_from = Some(PlayerId(3));
        let _tp_gar = place_test_unit(&mut st, PlayerId(2), UnitKind::Spearman, off(14, 9));

        // 6. Fogged P2 city formerly P0's -> `!c.visible`, but who owns a known city is public.
        let fogged_lib = place_test_city(&mut st, PlayerId(2), off(20, 6));
        st.cities.get_mut(&fogged_lib).unwrap().occupied_from = Some(PlayerId(0));

        // 7. Visible peaceful P3 city formerly P0's -> non-combatant, never enters the arena.
        st.cities.get_mut(&p3_home).unwrap().occupied_from = Some(PlayerId(0));

        // Spotters give visibility on cities 1..5 and 7 (NOT city 6 at (20,6)).
        let my_capturer = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(7, 6));
        let _spotter_a = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(7, 9));
        let _spotter_b = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(10, 7));
        let _spotter_c = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(12, 9));
        let _spotter_d = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(11, 4));

        legatum_core::visibility::update_explored(&mut st);
        // Reveal fogged_lib tile in explored history so it appears in `view.cities` as `!visible`.
        {
            let idx = (6 * st.map.width + 20) as usize;
            st.player_mut(PlayerId(0)).explored.set(idx);
        }

        let view = player_view(&st, PlayerId(0));
        let vc = |cid: CityId| view.cities.iter().find(|c| c.id == cid).unwrap();
        assert!(vc(lib_own).visible && vc(lib_own).occupation_lock.is_none());
        assert!(vc(lib_ally).visible && vc(lib_ally).occupation_lock.is_none());
        assert!(
            vc(ordinary_enemy).visible && vc(ordinary_enemy).occupation_lock == Some(PlayerId(2))
        );
        assert!(vc(a3_city).visible && vc(a3_city).occupation_lock.is_none());
        assert!(vc(third_party_city).visible && vc(third_party_city).occupation_lock.is_none());
        assert!(!vc(fogged_lib).visible && vc(fogged_lib).occupation_lock.is_none());

        let theater = Theater {
            kind: TheaterKind::Attack,
            center: off(10, 7),
            city: Some(lib_own),
            enemy: PlayerId(2),
            units: vec![my_capturer],
        };
        let arena = Arena::from_view(&view, &theater, 1, 12);
        assert_eq!(
            arena.state.cities[&lib_own].occupied_from,
            Some(PlayerId(0))
        );
        assert_eq!(
            arena.state.cities[&lib_ally].occupied_from,
            Some(PlayerId(1))
        );
        assert_eq!(arena.state.cities[&ordinary_enemy].occupied_from, None);
        assert_eq!(
            arena.state.cities[&a3_city].occupied_from,
            Some(PlayerId(1)),
            "a teammate's city keeps its legal owner"
        );
        assert_eq!(
            arena.state.cities[&third_party_city].occupied_from,
            Some(PlayerId(3)),
            "a third party's city keeps its legal owner"
        );
        assert_eq!(
            arena.state.cities[&fogged_lib].occupied_from,
            Some(PlayerId(0)),
            "who owns a known city is public, in fog too"
        );

        assert!(vc(p3_home).visible && vc(p3_home).occupation_lock.is_none());
        assert!(!arena.state.cities.contains_key(&p3_home));
        assert!(vc(p0_home).visible && vc(p0_home).occupation_lock.is_none());
        assert_eq!(
            arena.state.cities[&p0_home].occupied_from, None,
            "is_hostile guard must prevent marking own cities"
        );

        // Dead former owner: the turn boundary drops the record, so nothing is imported.
        let mut dead = st.clone();
        dead.player_mut(PlayerId(1)).alive = false;
        legatum_core::rules::occupation::clear_released(&mut dead);
        let dead_view = player_view(&dead, PlayerId(0));
        let dead_arena = Arena::from_view(&dead_view, &theater, 1, 12);
        assert_eq!(dead_arena.state.cities[&lib_ally].occupied_from, None);
        assert_eq!(
            dead_arena.state.cities[&lib_own].occupied_from,
            Some(PlayerId(0))
        );

        // Verify Arena reset preserves `occupied_from`.
        let mut scratch = arena.state.clone();
        scratch.cities.get_mut(&lib_own).unwrap().occupied_from = None;
        reset_arena_state(&mut scratch, &arena.state, 1);
        assert_eq!(scratch.cities[&lib_own].occupied_from, Some(PlayerId(0)));

        // End-to-end recapture parity: P0 recaptures ungarrisoned `lib_own` (0 HP) -> neither
        // core nor Arena locks `my_capturer`, so it remains free to move on the following turn.
        let mut real_orders = BTreeMap::new();
        real_orders.insert(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: my_capturer,
                to: off(8, 6),
            }],
        );
        let mut arena_orders = BTreeMap::new();
        arena_orders.insert(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: my_capturer,
                to: arena.to_arena(off(8, 6)).unwrap(),
            }],
        );
        let mut real_after = st.clone();
        legatum_core::rules::play_tactical_turn(&mut real_after, &real_orders);
        let mut arena_after = arena.state.clone();
        legatum_core::rules::play_tactical_turn(&mut arena_after, &arena_orders);
        assert_eq!(real_after.cities[&lib_own].owner, PlayerId(0));
        assert_eq!(arena_after.cities[&lib_own].owner, PlayerId(0));
        assert_eq!(real_after.cities[&lib_own].occupied_from, None);
        assert_eq!(arena_after.cities[&lib_own].occupied_from, None);
    }

    /// A friend's city goes home whole, so Sparta gets no conquest healing, and the search counts
    /// it as a success whether the friend is a teammate or an ally.
    #[test]
    fn a_city_freed_for_a_friend_plays_and_scores_alike_in_the_arena_and_the_game() {
        use legatum_core::diplomacy::RelationState;
        use legatum_core::{Faction, GameSetup, TeamId, player_view};
        let gained = [TeamId(0), TeamId(1)].map(|friend| {
            let mut setup = GameSetup::all_ai(98);
            setup.players.truncate(3);
            for (p, t) in setup.players.iter_mut().zip([TeamId(0), friend, TeamId(2)]) {
                p.team = t;
            }
            setup.players[0].faction = Faction::Sparta;
            (setup.width, setup.height) = (24, 14);
            setup.legacy_all_war = false;
            setup.barbarians = false;
            let mut st = blank_game(&setup, Map::new(24, 14, Terrain::Plains));
            st.turn = 45;
            set_test_war(&mut st, TeamId(0), TeamId(2));
            if friend != TeamId(0) {
                set_test_war(&mut st, friend, TeamId(2));
                set_test_war(&mut st, TeamId(0), friend);
                let d = st.diplomacy.as_mut().unwrap();
                let ours =
                    |r: &&mut legatum_core::diplomacy::Relation| r.between(TeamId(0), friend);
                d.relations.iter_mut().find(ours).unwrap().state = RelationState::Alliance;
            }
            place_test_city(&mut st, PlayerId(0), off(3, 6));
            place_test_city(&mut st, PlayerId(1), off(3, 2));
            place_test_city(&mut st, PlayerId(2), off(14, 9));
            let lost = place_test_city(&mut st, PlayerId(2), off(8, 6));
            let c = st.cities.get_mut(&lost).unwrap();
            (c.occupied_from, c.hp) = (Some(PlayerId(1)), 0);
            let captor = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(7, 6));
            let hurt = place_test_unit(&mut st, PlayerId(0), UnitKind::Spearman, off(7, 7));
            st.units.get_mut(&hurt).unwrap().hp = 40;
            legatum_core::visibility::update_explored(&mut st);
            let theater = Theater {
                kind: TheaterKind::Attack,
                center: off(8, 6),
                city: Some(lost),
                enemy: PlayerId(2),
                units: vec![captor, hurt],
            };
            let arena = Arena::from_view(&player_view(&st, PlayerId(0)), &theater, 1, 12);
            let play = |s: &GameState, to: Hex| {
                let step = Order::MoveUnit { unit: captor, to };
                let mut after = s.clone();
                let orders = BTreeMap::from([(PlayerId(0), vec![step])]);
                legatum_core::rules::play_tactical_turn(&mut after, &orders);
                after
            };
            let there = arena.to_arena(off(8, 6)).unwrap();
            let (real, copy) = (play(&st, off(8, 6)), play(&arena.state, there));
            let seen = |s: &GameState| {
                let c = &s.cities[&lost];
                (c.owner, c.occupied_from, c.resistance, s.units[&hurt].hp)
            };
            assert_eq!(seen(&copy), seen(&real), "{friend:?}");
            assert_eq!(seen(&real), (PlayerId(1), None, 0, 50), "{friend:?}");
            score_arena(
                &arena.state,
                &copy,
                PlayerId(0),
                &theater,
                there,
                Some(1),
                None,
                PreservationWeights::from_decisions(&crate::DecisionParams::default()),
                TacticsProfile::from_depth(1),
                &BTreeSet::new(),
            )
        });
        assert!(gained[0] >= 600, "{gained:?}");
        assert_eq!(gained[0], gained[1]);
    }

    /// Another empire's soldier guards an ally's city: it fights an attacker at War with it and
    /// steps aside for one at Peace, in both battle searches as in the game.
    #[test]
    fn an_allys_guard_holds_or_leaves_a_city_alike_in_both_arenas_and_the_game() {
        use legatum_core::diplomacy::RelationState;
        use legatum_core::{GameSetup, TeamId, player_view};
        let (attacker, owner, ally) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let mut taken = Vec::new();
        for third in [RelationState::War, RelationState::Peace] {
            for shot in [false, true] {
                let mut setup = GameSetup::all_ai(98);
                setup.players.truncate(3);
                for (i, p) in setup.players.iter_mut().enumerate() {
                    (p.team, p.faction) = (TeamId(i as u8), Faction::Switzerland);
                }
                (setup.width, setup.height) = (24, 14);
                (setup.legacy_all_war, setup.barbarians) = (false, false);
                let mut st = blank_game(&setup, Map::new(24, 14, Terrain::Plains));
                st.turn = 45;
                for (a, b, r) in [
                    (0, 1, RelationState::War),
                    (0, 2, third),
                    (1, 2, RelationState::Alliance),
                ] {
                    set_test_war(&mut st, TeamId(a), TeamId(b));
                    let d = st.diplomacy.as_mut().unwrap();
                    let pair = |x: &&mut legatum_core::diplomacy::Relation| {
                        x.between(TeamId(a), TeamId(b))
                    };
                    d.relations.iter_mut().find(pair).unwrap().state = r;
                }
                place_test_city(&mut st, attacker, off(3, 6));
                place_test_city(&mut st, ally, off(20, 3));
                place_test_city(&mut st, owner, off(20, 10));
                let target = place_test_city(&mut st, owner, off(8, 6));
                let c = st.cities.get_mut(&target).unwrap();
                (c.hp, c.population) = (0, 4);
                let guard = place_test_unit(&mut st, ally, UnitKind::Spearman, off(8, 6));
                let spear = place_test_unit(&mut st, attacker, UnitKind::Spearman, off(7, 6));
                let archer = place_test_unit(&mut st, attacker, UnitKind::Archer, off(6, 6));
                let home = place_test_unit(&mut st, owner, UnitKind::Spearman, off(9, 8));
                legatum_core::visibility::update_explored(&mut st);
                let play = |s: &GameState, to: Hex| {
                    let order = if shot {
                        Order::RangedAttack {
                            unit: archer,
                            target: to,
                        }
                    } else {
                        Order::MoveUnit { unit: spear, to }
                    };
                    let mut after = s.clone();
                    let orders = BTreeMap::from([(attacker, vec![order])]);
                    legatum_core::rules::play_tactical_turn(&mut after, &orders);
                    after
                };
                let seen = |s: &GameState, centre: Hex| {
                    let hp = |id| s.units.get(&id).map(|u| u.hp);
                    let c = &s.cities[&target];
                    let stays = s.units.get(&guard).map(|u| u.pos == centre);
                    (c.owner, c.hp, stays, hp(guard), hp(spear))
                };
                let real = seen(&play(&st, off(8, 6)), off(8, 6));
                taken.push((real.0 == attacker, real.2));
                for (me, enemy, units) in [
                    (attacker, owner, vec![spear, archer]),
                    (owner, attacker, vec![home]),
                ] {
                    let kind = if me == attacker {
                        TheaterKind::Attack
                    } else {
                        TheaterKind::Defend
                    };
                    let theater = Theater {
                        kind,
                        center: off(8, 6),
                        city: Some(target),
                        enemy,
                        units,
                    };
                    let arena = Arena::from_view(&player_view(&st, me), &theater, 1, 12);
                    let there = arena.to_arena(off(8, 6)).unwrap();
                    let after = play(&arena.state, there);
                    assert_eq!(seen(&after, there), real, "{me:?} {third:?} {shot}");
                    // Its owner's ally gains nothing when the guard falls.
                    if me == owner {
                        let score = |end: &GameState| {
                            score_arena(
                                &arena.state,
                                end,
                                me,
                                &theater,
                                there,
                                None,
                                None,
                                PreservationWeights::from_decisions(
                                    &crate::DecisionParams::default(),
                                ),
                                TacticsProfile::from_depth(1),
                                &BTreeSet::new(),
                            )
                        };
                        let mut dead = arena.state.clone();
                        dead.units.remove(&guard);
                        assert_eq!(score(&dead), score(&arena.state));
                    }
                    let battle = crate::training::find_battles(&st, me, 3).remove(0);
                    assert_eq!(battle.city, Some(target));
                    let cut = Arena::cut(&st, &battle);
                    let there = cut.to_arena(off(8, 6)).unwrap();
                    let after = play(&cut.state, there);
                    assert_eq!(
                        seen(&after, there),
                        real,
                        "{me:?} {third:?} {shot} training"
                    );
                }
            }
        }
        // At War the guard holds the fallen city; at Peace it is gone before the assault.
        assert_eq!(
            taken,
            [
                (false, Some(true)),
                (false, Some(true)),
                (true, Some(false)),
                (false, Some(false))
            ]
        );
    }
}
