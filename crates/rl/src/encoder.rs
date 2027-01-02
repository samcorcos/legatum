//! Zero-copy, strictly fog-filtered observation encoder directly from `&GameState`.
//!
//! Never constructs a `PlayerView`. Every fogged or unexplored feature is either
//! omitted or read exclusively from `Player::tile_memory` / met-rival public facts,
//! strictly respecting Pillar 6 (no hidden-state leaks).
//!
//! Spatial layout is a fixed `[MAX_HEIGHT=32, MAX_WIDTH=48, SPATIAL_CHANNELS=32]`
//! (`48 * 32 * 32` `f32`s) grid indexed by `(y * MAX_WIDTH + x) * SPATIAL_CHANNELS + ch`,
//! zero-padded on the right/bottom for maps smaller than `48x32`.

use legatum_core::combat;
use legatum_core::data::{self, CITY_HP, UNIT_HP};
use legatum_core::economy;
use legatum_core::eras;
use legatum_core::industry::SupplyKind;
use legatum_core::resources::{self, Resource};
use legatum_core::scoring;
use legatum_core::state::{CityMemory, GameState};
use legatum_core::stockpile;
use legatum_core::types::{Faction, PlayerId, Terrain};
use legatum_core::visibility;

/// Maximum supported map width for the fixed spatial tensor layout.
pub const MAX_WIDTH: usize = 48;
/// Maximum supported map height for the fixed spatial tensor layout.
pub const MAX_HEIGHT: usize = 32;
/// Maximum supported tiles (`48 * 32 = 1536`).
pub const MAX_TILES: usize = MAX_WIDTH * MAX_HEIGHT;
/// Number of spatial channels per tile.
pub const SPATIAL_CHANNELS: usize = 32;
/// Total `f32` elements in one spatial observation (`[32, 48, 32]`, stride `(y * 48 + x) * 32 + ch`).
pub const SPATIAL_LEN: usize = MAX_TILES * SPATIAL_CHANNELS;
/// Total `f32` elements in one global empire observation (`[194]`).
pub const GLOBAL_LEN: usize = 194;
/// Maximum rival summary slots encoded in the global vector.
pub const MAX_RIVAL_SLOTS: usize = 7;

#[inline]
fn grid_base(state: &GameState, tile_idx: usize) -> Option<usize> {
    let Ok(w) = usize::try_from(state.map.width) else {
        return None;
    };
    if w == 0 {
        return None;
    }
    let x = tile_idx % w;
    let y = tile_idx / w;
    if x >= MAX_WIDTH || y >= MAX_HEIGHT {
        return None;
    }
    Some((y * MAX_WIDTH + x) * SPATIAL_CHANNELS)
}

#[inline]
fn terrain_channel(t: Terrain) -> usize {
    match t {
        Terrain::Ocean => 0,
        Terrain::Coast => 1,
        Terrain::Grassland => 2,
        Terrain::Plains => 3,
        Terrain::Forest => 4,
        Terrain::Hills => 5,
        Terrain::Desert => 6,
        Terrain::Tundra => 7,
        Terrain::Mountains => 8,
    }
}

#[inline]
fn faction_index(f: Faction) -> Option<usize> {
    match f {
        Faction::Switzerland => Some(0),
        Faction::India => Some(1),
        Faction::Byzantium => Some(2),
        Faction::Germany => Some(3),
        Faction::Celts => Some(4),
        Faction::Mongols => Some(5),
        Faction::Sparta => Some(6),
        Faction::Athens => Some(7),
        Faction::Aztecs => Some(8),
        Faction::Egypt => Some(9),
        Faction::Rome => Some(10),
        Faction::Russia => Some(11),
        Faction::Inca => Some(12),
        Faction::Mali => None,
    }
}

/// Seat-relative owner channel offset in `13..19`:
/// 13=None, 14=Self, 15=Ally, 16=Neutral, 17=Enemy, 18=Barbarian.
#[inline]
fn owner_channel(state: &GameState, me: PlayerId, owner: Option<PlayerId>) -> usize {
    match owner {
        None => 13,
        Some(o) if o == me => 14,
        Some(o) if o.is_barbarian() => 18,
        Some(o) if (o.0 as usize) >= state.players.len() => 16,
        Some(o) if state.same_team(me, o) || state.allied(me, o) => 15,
        Some(o) if state.at_war(me, o) => 17,
        Some(_) => 16,
    }
}

/// Seat-relative owner scalar for city/unit summary channels.
#[inline]
fn owner_scalar(state: &GameState, me: PlayerId, owner: PlayerId) -> f32 {
    if owner == me {
        1.0
    } else if owner.is_barbarian() {
        -1.0
    } else if (owner.0 as usize) >= state.players.len() {
        0.0
    } else if state.same_team(me, owner) || state.allied(me, owner) {
        0.5
    } else if state.at_war(me, owner) {
        -0.75
    } else {
        0.0
    }
}

#[inline]
fn city_walls_hp_feature(hp: i32, walls_hp: i32) -> f32 {
    (hp.max(0).saturating_add(walls_hp.max(0)) as f32 / (CITY_HP as f32)).clamp(0.0, 5.0)
}

#[inline]
fn write_city_memory(
    spatial: &mut [f32],
    base: usize,
    state: &GameState,
    me: PlayerId,
    cm: &CityMemory,
) {
    let walls_hp = combat::walls_hp_upgraded(
        cm.walls_level,
        cm.walls_upgrades,
        cm.walls_damage,
        cm.constantinople_walls,
    );
    spatial[base + 24] = 1.0;
    spatial[base + 25] = owner_scalar(state, me, cm.owner);
    spatial[base + 26] = (cm.population as f32 / 20.0).clamp(0.0, 2.0);
    spatial[base + 27] = city_walls_hp_feature(cm.hp, walls_hp);
}

/// Encode fog-filtered spatial (`SPATIAL_LEN`) and global (`GLOBAL_LEN`) tensors directly
/// into caller-provided flat `f32` slices without allocating a `PlayerView`.
///
/// Fog-isolation invariants (Pillar 6):
/// - Unexplored tiles emit all `0.0`.
/// - Explored-but-fogged tiles read only static terrain/river/revealed-resource plus
///   `Player::tile_memory` (owner, improved, pillaged, ruin, remembered city); mutable
///   live fields (`road`, `wonder`/`landmark`, live `City`, hidden `Unit`) are NEVER read
///   outside current `visible_tiles`.
/// - Unmet rivals emit all `0.0` in their global summary slots (never exposing live
///   `alive`, city count, power, or VP before diplomatic contact).
///
/// # Panics
/// Panics if `spatial.len() < SPATIAL_LEN` or `global.len() < GLOBAL_LEN`.
pub fn encode_observation(
    state: &GameState,
    me: PlayerId,
    spatial: &mut [f32],
    global: &mut [f32],
) {
    assert!(
        spatial.len() >= SPATIAL_LEN,
        "spatial buffer too small: {} < {}",
        spatial.len(),
        SPATIAL_LEN
    );
    assert!(
        global.len() >= GLOBAL_LEN,
        "global buffer too small: {} < {}",
        global.len(),
        GLOBAL_LEN
    );

    spatial[..SPATIAL_LEN].fill(0.0);
    global[..GLOBAL_LEN].fill(0.0);

    if (me.0 as usize) >= state.players.len() || state.map.width <= 0 || state.map.height <= 0 {
        return;
    }

    let player = state.player(me);
    let team = player.team;
    let visible = visibility::visible_tiles(state, team);

    // --- 1. Spatial tiles pass: fixed [MAX_HEIGHT, MAX_WIDTH, 32] grid ---
    for (tile_idx, tile) in state.map.tiles.iter().enumerate() {
        let Some(base) = grid_base(state, tile_idx) else {
            continue;
        };
        let vis = visible.get(tile_idx);
        let memory = player.tile_memory.get(tile_idx).and_then(Option::as_ref);
        let explored = vis || player.explored.get(tile_idx) || memory.is_some();
        if !explored {
            continue;
        }

        // Ch 0..9: static terrain one-hot (explored only)
        spatial[base + terrain_channel(tile.terrain)] = 1.0;

        // Ch 9: static river mask normalized (explored only)
        spatial[base + 9] = (tile.river.count_ones() as f32) / 6.0;

        // Ch 10: road (visible only — roads can be built in fog and are not in TileMemory)
        spatial[base + 10] = if vis && tile.is_road() { 1.0 } else { 0.0 };

        // Ch 11: explored, Ch 12: visible
        spatial[base + 11] = 1.0;
        spatial[base + 12] = if vis { 1.0 } else { 0.0 };

        // Ch 13..19: seat-relative tile owner (live if visible, tile_memory if fogged)
        let observed_owner = if vis {
            tile.owner
        } else {
            memory.and_then(|m| m.owner)
        };
        spatial[base + owner_channel(state, me, observed_owner)] = 1.0;

        // Ch 19..24: resource / improvement / pillaged / ruin / wonder-or-landmark (fog-safe)
        let has_visible_resource = resources::visible_resource(
            state.setup.rule_experiments,
            tile,
            explored,
            &player.techs,
        )
        .is_some();
        let (improved, pillaged, ruin) = if vis {
            (tile.improved, tile.pillaged, tile.ruin)
        } else {
            match memory {
                Some(m) => (m.improved, m.pillaged, m.ruin),
                None => (false, false, false),
            }
        };
        spatial[base + 19] = if has_visible_resource { 1.0 } else { 0.0 };
        spatial[base + 20] = if improved { 1.0 } else { 0.0 };
        spatial[base + 21] = if pillaged { 1.0 } else { 0.0 };
        spatial[base + 22] = if ruin { 1.0 } else { 0.0 };
        // Landmarks can be constructed mid-game; read wonder/landmark only on visible tiles
        // so fogged tiles never leak live mutations.
        spatial[base + 23] = if vis && (tile.wonder.is_some() || tile.landmark.is_some()) {
            1.0
        } else {
            0.0
        };

        // Ch 24..28: fogged city features strictly from tile_memory.city
        if !vis && let Some(cm) = memory.and_then(|m| m.city.as_ref()) {
            write_city_memory(spatial, base, state, me, cm);
        }
    }

    // --- 2. Live visible cities pass (Ch 24..28) ---
    for city in state.cities.values() {
        let Some(tile_idx) = state.map.index(city.pos) else {
            continue;
        };
        if !visible.get(tile_idx) {
            continue;
        }
        let Some(base) = grid_base(state, tile_idx) else {
            continue;
        };
        spatial[base + 24] = 1.0;
        spatial[base + 25] = owner_scalar(state, me, city.owner);
        spatial[base + 26] = (city.population as f32 / 20.0).clamp(0.0, 2.0);
        spatial[base + 27] = city_walls_hp_feature(city.hp, city.walls_hp());
    }

    // --- 3. Visible / attack-revealed units pass (Ch 28..32) ---
    for unit in state.units.values() {
        let Some(tile_idx) = state.map.index(unit.pos) else {
            continue;
        };
        let Some(base) = grid_base(state, tile_idx) else {
            continue;
        };
        let valid_owner =
            !unit.owner.is_barbarian() && (unit.owner.0 as usize) < state.players.len();
        let seen = (valid_owner && state.team_of(unit.owner) == team) || visible.get(tile_idx);
        if !seen {
            continue;
        }

        let stats = if !valid_owner {
            data::unit_stats(unit.kind)
        } else {
            data::unit_stats_for_rules(
                state.setup.rule_experiments.faction_rules_off,
                state.player(unit.owner).faction,
                unit.kind,
            )
        };
        let strength = stats.strength.max(stats.ranged) as f32;
        let strength_norm = (strength / 100.0).clamp(0.0, 3.0);

        // Deterministically prefer stronger unit if two units ever share a tile.
        if spatial[base + 28] == 0.0 || strength_norm > spatial[base + 31] {
            spatial[base + 28] = 1.0;
            spatial[base + 29] = owner_scalar(state, me, unit.owner);
            spatial[base + 30] = (unit.hp as f32 / UNIT_HP as f32).clamp(0.0, 1.0);
            spatial[base + 31] = strength_norm;
        }
    }

    // --- 4. Global empire vector [194] ---
    // [0..13]: Faction one-hot
    if let Some(i) = faction_index(player.faction) {
        global[i] = 1.0;
    }

    // [13..23]: era, turn, gold, net-gold, science, science_stored, vp, vp-hold, own cities, own units
    let (net_gold, net_science) = if player.alive {
        let income = economy::player_income(state, me);
        (income.gold.total, income.science.total)
    } else {
        (0, 0)
    };
    let vp_target = scoring::team_target(state, team).max(1);
    let my_vp = scoring::team_vp(state, team);
    let vp_hold = state.vp_holds.get(&team).copied().unwrap_or(0);
    let own_cities = state.cities_of(me).count();
    let own_units = state.units_of(me).count();

    global[13] = (eras::era_of(state, me) as f32 / 8.0).clamp(0.0, 1.0);
    global[14] = (state.turn as f32 / 200.0).clamp(0.0, 2.0);
    global[15] = (player.gold as f32 / 1000.0).clamp(-1.0, 10.0);
    global[16] = (net_gold as f32 / 100.0).clamp(-5.0, 10.0);
    global[17] = (net_science as f32 / 100.0).clamp(0.0, 10.0);
    global[18] = (player.science_stored as f32 / 500.0).clamp(0.0, 5.0);
    global[19] = (my_vp as f32 / vp_target as f32).clamp(0.0, 2.0);
    global[20] = (vp_hold as f32 / 10.0).clamp(0.0, 1.0);
    global[21] = (own_cities as f32 / 15.0).clamp(0.0, 2.0);
    global[22] = (own_units as f32 / 30.0).clamp(0.0, 2.0);

    // [23..33]: Stockpiles (5 strategic resources x [income a turn, free], gated on revealing tech)
    let income = stockpile::income(state, me);
    for (k, &res) in Resource::STRATEGIC.iter().enumerate() {
        if let Some(kind) = SupplyKind::from_resource(res)
            && resources::known_to(state.setup.rule_experiments, res, &player.techs)
        {
            let gain = income.get(&kind).map_or(0, |row| row.total);
            let free = stockpile::free(state, me, kind, None);
            global[23 + k * 2] = (gain as f32 / 10.0).clamp(-1.0, 3.0);
            global[23 + k * 2 + 1] = (free as f32 / 100.0).clamp(0.0, 3.0);
        }
    }

    // [33..84]: Known tech mask (51)
    // [84..135]: Researchable tech mask (51)
    for (idx, tech) in eras::standard_techs().enumerate() {
        if player.techs.contains(&tech) {
            global[33 + idx] = 1.0;
        }
        if player.alive && economy::tech_available(state, me, tech) {
            global[84 + idx] = 1.0;
        }
    }

    // [135..191]: 7 rival summaries (7 x 8 = 56).
    // Strictly gated on diplomatic contact (`met`): unmet rivals leave all 8 slots at 0.0
    // so live alive/cities/power/VP are never leaked before contact.
    let mut rival_slot = 0usize;
    for other in &state.players {
        if other.id == me {
            continue;
        }
        if rival_slot >= MAX_RIVAL_SLOTS {
            break;
        }
        let base = 135 + rival_slot * 8;
        let met = state
            .diplomacy
            .as_ref()
            .is_none_or(|d| d.met(team, other.team));
        if met {
            let at_war = state.at_war(me, other.id);
            let allied = state.same_team(me, other.id) || state.allied(me, other.id);
            let rival_vp = scoring::team_vp(state, other.team);
            let rival_power = scoring::power(state, other.id);
            let rival_cities = state.cities_of(other.id).count();
            let has_pending_proposal = state.diplomacy.as_ref().is_some_and(|d| {
                d.proposals
                    .iter()
                    .any(|p| p.from == other.team && p.to == team)
            });

            global[base] = if other.alive { 1.0 } else { 0.0 };
            global[base + 1] = 1.0;
            global[base + 2] = if at_war { 1.0 } else { 0.0 };
            global[base + 3] = if allied { 1.0 } else { 0.0 };
            global[base + 4] = (rival_vp as f32 / vp_target as f32).clamp(0.0, 2.0);
            global[base + 5] = (rival_power as f32 / 200.0).clamp(0.0, 5.0);
            global[base + 6] = (rival_cities as f32 / 15.0).clamp(0.0, 2.0);
            global[base + 7] = if has_pending_proposal { 1.0 } else { 0.0 };
        }
        rival_slot += 1;
    }

    // [191..194]: meta (3)
    global[191] = if player.alive { 1.0 } else { 0.0 };
    global[192] = state.map.width.max(0) as f32 / MAX_WIDTH as f32;
    global[193] = state.map.height.max(0) as f32 / MAX_HEIGHT as f32;
}
