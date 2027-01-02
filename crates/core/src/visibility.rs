//! What each team can currently see. Shared by resolution (explored tiles) and views (fog).

use crate::bitset::BitSet;
use crate::data::CITY_SIGHT;
use crate::hex::Hex;
use crate::los;
use crate::state::{CityMemory, GameState, ThreatObservation, TileMemory, Unit};
use crate::types::{PlayerId, TeamId};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// Observation retention, not extra sight or an assertion that a unit stayed put.
pub const THREAT_MEMORY_TURNS: u32 = 12;
pub const MAX_THREAT_OBSERVATIONS: usize = 128;

/// The tiles this turn's planning shows because an enemy on them attacked last turn, with the teams it attacked.
fn attack_sights(state: &GameState) -> impl Iterator<Item = (usize, &Unit)> {
    state
        .units
        .values()
        .filter(|u| {
            u.attack_revealed_turn
                .is_some_and(|t| t.checked_add(1) == Some(state.turn))
        })
        .filter_map(|u| Some((state.map.index(u.attack_revealed_at?)?, u)))
}

/// A team that was attacked sees the attacker's own tile, whatever hides it, for the next planning turn.
fn add_attack_sight(state: &GameState, team: TeamId, visible: &mut BitSet) {
    for (index, unit) in attack_sights(state) {
        if unit.attack_revealed_to.contains(&team) {
            visible.set(index);
        }
    }
}

/// End of a turn's resolution: fix where this turn's attackers stand, and drop reveals that have run out.
/// `remember` also explores each tile for the attacked team; a playout that records nothing skips it.
pub fn settle_attack_reveals(state: &mut GameState, remember: bool) {
    let mut unexplored = Vec::new();
    for u in state.units.values_mut() {
        if u.attack_revealed_turn != Some(state.turn) {
            continue;
        }
        u.attack_revealed_at = Some(u.pos);
        if !remember {
            continue;
        }
        for p in &state.players {
            if u.attack_revealed_to.contains(&p.team)
                && state.map.index(u.pos).is_some_and(|i| !p.explored.get(i))
            {
                unexplored.push((p.id, u.pos));
            }
        }
    }
    for (player, at) in unexplored {
        reveal_map(state, player, at, 0);
    }
    let stale_attack_reveals: Vec<_> = state
        .units
        .values()
        .filter(|u| {
            u.attack_revealed_turn
                .is_some_and(|turn| turn.saturating_add(1) < state.turn)
        })
        .map(|u| u.id)
        .collect();
    for id in stale_attack_reveals {
        let unit = state.units.get_mut(&id).expect("attack reveal");
        unit.attack_revealed_turn = None;
        unit.attack_revealed_at = None;
        unit.attack_revealed_to.clear();
    }
}

/// Refresh exclusively from visible evidence. In particular, an unseen death or move
/// cannot invalidate a sighting. Seeing the old tile empty, or the unit elsewhere, can.
pub(crate) fn threat_observations(
    state: &GameState,
    me: PlayerId,
    seen: &BitSet,
) -> Vec<ThreatObservation> {
    let player = state.player(me);
    let visible = |pos| state.map.index(pos).is_some_and(|i| seen.get(i));
    let mut observations: BTreeMap<_, _> = player
        .observed_threats
        .iter()
        .filter(|o| {
            ((o.owner.0 as usize) < state.players.len() || o.owner.is_barbarian())
                && state.map.index(o.pos).is_some()
                && crate::data::unit_stats(o.kind).military
                && o.seen_turn <= state.turn
                && state.turn - o.seen_turn < THREAT_MEMORY_TURNS
                && !visible(o.pos)
        })
        .map(|o| (o.unit, o.clone()))
        .collect();
    for unit in state.units.values().filter(|u| visible(u.pos)) {
        // Forget a unit observed in a new location even if it is now friendly/civilian.
        observations.remove(&unit.id);
        if state.team_of(unit.owner) != player.team && crate::data::unit_stats(unit.kind).military {
            observations.insert(
                unit.id,
                ThreatObservation {
                    unit: unit.id,
                    owner: unit.owner,
                    kind: unit.kind,
                    pos: unit.pos,
                    seen_turn: state.turn,
                },
            );
        }
    }
    let mut observations: Vec<_> = observations.into_values().collect();
    if observations.len() > MAX_THREAT_OBSERVATIONS {
        observations.sort_by_key(|o| (Reverse(o.seen_turn), o.unit));
        observations.truncate(MAX_THREAT_OBSERVATIONS);
        observations.sort_by_key(|o| o.unit);
    }
    observations
}

/// Capture the decision-time view before movement can hide a just-observed threat.
pub(crate) fn remember_threats(state: &mut GameState) {
    // Observations don't change anyone's sight: native sight once per team.
    let teams = state.teams();
    let natives = native_sight_by_team(state, &teams);
    for team in teams {
        let seen = visible_from_natives(state, team, &natives);
        let observations: Vec<_> = state
            .players
            .iter()
            .filter(|p| p.team == team)
            .map(|p| (p.id, threat_observations(state, p.id, seen.as_ref())))
            .collect();
        for (id, observations) in observations {
            state.player_mut(id).observed_threats = observations;
        }
    }
}

/// Cartography explores terrain and ruins without creating contact. Once a tile is explored,
/// public ownership and city identity are available in views; units and private facts are not.
/// (Printing Press passive map expansion uses its own [`apply_printing_press_expansion`] step,
/// which touches only newly explored tiles and establishes contact on owned/city tiles in reach;
/// `reveal_map`, fog elsewhere, and Recursive AI still create no contact.)
pub fn reveal_map(state: &mut GameState, owner: crate::PlayerId, at: Hex, radius: i32) -> u32 {
    let indices: Vec<_> = at
        .within_iter(radius)
        .filter_map(|h| state.map.index(h))
        .collect();
    let visible = native_visible_tiles(state, state.team_of(owner));
    let newly_explored = indices
        .iter()
        .filter(|&&i| !state.player(owner).explored.get(i) && !visible.get(i))
        .count() as u32;
    let team = state.team_of(owner);
    for player in state.players.iter_mut().filter(|p| p.team == team) {
        player.tile_memory.resize(state.map.len(), None);
        for &i in &indices {
            player.explored.set(i);
            let memory = player.tile_memory[i].get_or_insert(TileMemory {
                owner: None,
                ruin: false,
                improved: false,
                terrain_improvement: None,
                pillaged: false,
                city: None,
            });
            memory.ruin = state.map.tiles[i].ruin;
        }
    }
    newly_explored
}

/// Recursive AI gives the researcher's team a current public map snapshot. This does not add
/// unit sight or contact: unseen units remain hidden and attacks still require visible targets.
pub fn reveal_all_to_team(state: &mut GameState, owner: PlayerId) {
    let team = state.team_of(owner);
    let cities: BTreeMap<_, _> = state
        .cities
        .values()
        .filter_map(|city| {
            state
                .map
                .index(city.pos)
                .map(|i| (i, CityMemory::from(city)))
        })
        .collect();
    for player in state.players.iter_mut().filter(|p| p.team == team) {
        player.tile_memory.resize(state.map.len(), None);
        for (i, tile) in state.map.tiles.iter().enumerate() {
            player.explored.set(i);
            player.tile_memory[i] = Some(TileMemory {
                owner: tile.owner,
                ruin: tile.ruin,
                improved: tile.improved,
                terrain_improvement: tile.terrain_improvement,
                pillaged: tile.pillaged,
                city: cities.get(&i).cloned(),
            });
        }
    }
}

/// Fast O(1) sufficient check for `visible_tiles(state, team).get(target)`: returns `true` when
/// `target` is directly seen by `unit_pos` (within `UNIT_SIGHT` plus its terrain's bonus, with clear LOS) or sits
/// inside or adjacent to territory owned by `team`. A `false` result means callers must fall back
/// to `visible_tiles` (other units, cities, allies, aircraft, recon).
pub(crate) fn quick_unit_sees(
    state: &GameState,
    unit_pos: Option<Hex>,
    team: TeamId,
    target: Hex,
) -> bool {
    let Some(idx) = state.map.index(target) else {
        return false;
    };
    if let Some(up) = unit_pos {
        let d = up.distance(target);
        if d <= 1 {
            return true;
        }
        let bonus = crate::data::sight_bonus(state.map.get(up).map(|t| t.terrain));
        if d <= crate::data::UNIT_SIGHT + bonus
            && los::sees(up, target, |h| state.map.get(h).map(|t| t.terrain))
        {
            return true;
        }
    }
    if state.map.tiles[idx]
        .owner
        .is_some_and(|o| state.team_of(o) == team)
    {
        return true;
    }
    target.neighbors().into_iter().any(|nb| {
        state
            .map
            .get(nb)
            .is_some_and(|t| t.owner.is_some_and(|o| state.team_of(o) == team))
    })
}

/// Current terrain-blocked sight of `team`, including active allies' native sight.
/// Bits use `state.map.index(hex)`; this is current sight, not remembered exploration.
pub fn visible_tiles(state: &GameState, team: TeamId) -> BitSet {
    visible_with(state, team, native_visible_tiles(state, team), |ally| {
        native_visible_tiles(state, ally)
    })
}

/// `visible_tiles(state, team)` for several teams in one batched native-sight pass.
pub(crate) fn visible_tiles_by_team(
    state: &GameState,
    teams: &[TeamId],
) -> BTreeMap<TeamId, BitSet> {
    if teams.is_empty() {
        return BTreeMap::new();
    }
    let mut needed: Vec<TeamId> = teams.to_vec();
    if let Some(d) = &state.diplomacy {
        for r in d
            .relations
            .iter()
            .filter(|r| crate::diplomacy::shares_sight(r))
        {
            if teams.contains(&r.a) && !needed.contains(&r.b) {
                needed.push(r.b);
            }
            if teams.contains(&r.b) && !needed.contains(&r.a) {
                needed.push(r.a);
            }
        }
    }
    let natives = native_sight_by_team(state, &needed);
    teams
        .iter()
        .map(|&team| {
            (
                team,
                visible_from_natives(state, team, &natives).into_owned(),
            )
        })
        .collect()
}

/// `visible_tiles(state, team)` when the team's own `native_visible_tiles` is at hand.
pub(crate) fn visible_tiles_from_native(state: &GameState, team: TeamId, native: BitSet) -> BitSet {
    visible_with(state, team, native, |ally| {
        native_visible_tiles(state, ally)
    })
}

/// `native_visible_tiles` of each team, computed in single passes over units, cities, and tiles.
fn native_sight_by_team(state: &GameState, teams: &[TeamId]) -> BTreeMap<TeamId, BitSet> {
    if teams.is_empty() {
        return BTreeMap::new();
    }
    let player_to_slot: Vec<Option<usize>> = state
        .players
        .iter()
        .map(|p| teams.iter().position(|&t| t == p.team))
        .collect();
    let slot_of = |owner: PlayerId| -> Option<usize> {
        let idx = owner.0 as usize;
        if idx < player_to_slot.len() {
            player_to_slot[idx]
        } else {
            let t = state.team_of(owner);
            teams.iter().position(|&x| x == t)
        }
    };
    let city_sight_by_player: Vec<i32> = state
        .players
        .iter()
        .map(|p| city_sight(state, p.id))
        .collect();
    let mut sources: Vec<(TeamId, Vec<(Hex, i32)>)> =
        teams.iter().map(|&t| (t, Vec::new())).collect();
    for u in state.units.values() {
        if let Some(slot) = slot_of(u.owner) {
            let bonus = crate::data::sight_bonus(state.map.get(u.pos).map(|t| t.terrain));
            sources[slot]
                .1
                .push((u.pos, crate::data::UNIT_SIGHT + bonus));
        }
    }
    for c in state.cities.values() {
        if let Some(slot) = slot_of(c.owner) {
            let bonus = crate::data::sight_bonus(state.map.get(c.pos).map(|t| t.terrain));
            let base = if (c.owner.0 as usize) < city_sight_by_player.len() {
                city_sight_by_player[c.owner.0 as usize]
            } else {
                city_sight(state, c.owner)
            };
            sources[slot].1.push((c.pos, base + bonus));
        }
    }
    let mut sights = state
        .map
        .sight
        .natives_with_territory(&state.map, sources, &slot_of);
    if !state.aircraft.is_empty() {
        for plane in state
            .aircraft
            .iter()
            .filter(|a| crate::data::is_aircraft(a.kind))
        {
            let Some(city) = state.cities.get(&plane.city) else {
                continue;
            };
            let Some(slot) = slot_of(city.owner) else {
                continue;
            };
            for hex in city.pos.within_iter(crate::data::AIRCRAFT_SIGHT) {
                if let Some(index) = state.map.index(hex) {
                    sights[slot].set(index);
                }
            }
        }
    }
    if !state.air_recons.is_empty() {
        for recon in state
            .air_recons
            .iter()
            .filter(|r| r.turn.checked_add(1) == Some(state.turn))
        {
            let Some(slot) = slot_of(recon.owner) else {
                continue;
            };
            for hex in recon.target.within_iter(crate::data::RECON_RADIUS) {
                if let Some(index) = state.map.index(hex) {
                    sights[slot].set(index);
                }
            }
        }
    }
    for (index, unit) in attack_sights(state) {
        for team in &unit.attack_revealed_to {
            if let Some(slot) = teams.iter().position(|t| t == team) {
                sights[slot].set(index);
            }
        }
    }
    teams.iter().copied().zip(sights).collect()
}

/// Odd-r offset neighbor deltas `(dc, dr)` matching `Hex::from_offset(c, r).neighbors()`.
const EVEN_ROW_OFFSETS: [(i32, i32); 6] = [(1, 0), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)];
const ODD_ROW_OFFSETS: [(i32, i32); 6] = [(1, 0), (1, -1), (0, -1), (-1, 0), (0, 1), (1, 1)];

/// Single-pass per-owner territory sight (owned tile plus its 6 neighbours).
fn build_territory_sights(map: &crate::state::Map) -> Vec<(PlayerId, BitSet)> {
    let mut by_owner: Vec<(PlayerId, BitSet)> = Vec::new();
    let width = map.width;
    let height = map.height;
    let map_len = map.len();
    let slot_for = |by_owner: &mut Vec<(PlayerId, BitSet)>, owner: PlayerId| -> usize {
        if let Some(pos) = by_owner.iter().position(|(o, _)| *o == owner) {
            pos
        } else {
            by_owner.push((owner, BitSet::new(map_len)));
            by_owner.len() - 1
        }
    };
    if width > 0 && height > 0 && map.tiles.len() == (width as usize) * (height as usize) {
        let mut i = 0usize;
        for row in 0..height {
            let offsets = if (row & 1) == 0 {
                &EVEN_ROW_OFFSETS
            } else {
                &ODD_ROW_OFFSETS
            };
            for col in 0..width {
                if let Some(owner) = map.tiles[i].owner {
                    let slot = slot_for(&mut by_owner, owner);
                    let sight = &mut by_owner[slot].1;
                    sight.set(i);
                    for &(dc, dr) in offsets {
                        let nc = col + dc;
                        let nr = row + dr;
                        if nc >= 0 && nc < width && nr >= 0 && nr < height {
                            sight.set((nr * width + nc) as usize);
                        }
                    }
                }
                i += 1;
            }
        }
    } else {
        for (i, tile) in map.tiles.iter().enumerate() {
            if let Some(owner) = tile.owner {
                let slot = slot_for(&mut by_owner, owner);
                let sight = &mut by_owner[slot].1;
                sight.set(i);
                for neighbor in map.hex_at(i).neighbors() {
                    if let Some(index) = map.index(neighbor) {
                        sight.set(index);
                    }
                }
            }
        }
    }
    by_owner
}

/// `visible_tiles(state, team)` from precomputed native sight (`native_sight_by_team`).
/// Borrows `natives[&team]` directly when the team has no sight-sharing allies.
fn visible_from_natives<'a>(
    state: &GameState,
    team: TeamId,
    natives: &'a BTreeMap<TeamId, BitSet>,
) -> std::borrow::Cow<'a, BitSet> {
    let has_ally = state.diplomacy.as_ref().is_some_and(|d| {
        d.relations
            .iter()
            .any(|r| (r.a == team || r.b == team) && crate::diplomacy::shares_sight(r))
    });
    if !has_ally && let Some(native) = natives.get(&team) {
        return std::borrow::Cow::Borrowed(native);
    }
    let mut seen = natives
        .get(&team)
        .cloned()
        .unwrap_or_else(|| native_visible_tiles(state, team));
    if let Some(d) = &state.diplomacy {
        for r in d
            .relations
            .iter()
            .filter(|r| (r.a == team || r.b == team) && crate::diplomacy::shares_sight(r))
        {
            let ally = if r.a == team { r.b } else { r.a };
            if let Some(ally_sight) = natives.get(&ally) {
                seen.union_with(ally_sight);
            } else {
                seen.union_with(&native_visible_tiles(state, ally));
            }
        }
    }
    std::borrow::Cow::Owned(seen)
}

/// `visible_tiles` from this team's native sight and a source of its allies' native sight.
fn visible_with(
    state: &GameState,
    team: TeamId,
    native: BitSet,
    mut native_of: impl FnMut(TeamId) -> BitSet,
) -> BitSet {
    let mut seen = native;
    if let Some(d) = &state.diplomacy {
        for r in d
            .relations
            .iter()
            .filter(|r| (r.a == team || r.b == team) && crate::diplomacy::shares_sight(r))
        {
            let ally = if r.a == team { r.b } else { r.a };
            seen.union_with(&native_of(ally));
        }
    }
    seen
}

/// Native sight worked out on one map, shared by its clones (`Map::sight`): each team's sight
/// for the sources it was computed from, and each source's line-of-sight footprint by
/// (tile, radius). Terrain is the only map input to line of sight, so the memo holds a copy of
/// the terrain and starts over whenever any tile's terrain differs; a team's sight is reused
/// only for exactly the same sources. Units that haven't moved cost a lookup, and a turn's
/// repeated sight queries between movement rounds cost nothing. Debug builds recompute every
/// reused result and assert equality.
#[derive(Clone, Default)]
pub struct SightMemo(std::sync::Arc<std::sync::Mutex<SightState>>);

#[derive(Default)]
struct SightState {
    width: i32,
    terrain: Vec<crate::Terrain>,
    /// Tile owners when `territory_by_owner` was built; checked in the same single map scan as
    /// `terrain` so unchanged borders reuse precomputed per-owner territory sight bitsets.
    owners: Vec<Option<PlayerId>>,
    territory_by_owner: Vec<(PlayerId, BitSet)>,
    // gate-allow: memo cache, get/insert only, never iterated
    footprints: std::collections::HashMap<(Hex, i32), Vec<u32>>,
    // gate-allow: memo cache, get/insert only, never iterated
    teams: std::collections::HashMap<TeamId, (Vec<(Hex, i32)>, BitSet)>,
}

impl std::fmt::Debug for SightMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SightMemo")
    }
}

impl PartialEq for SightMemo {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for SightMemo {}

impl SightMemo {
    /// The union of the footprints of `sources` (tile, radius with its terrain's bonus) on `map`.
    fn native(&self, map: &crate::state::Map, team: TeamId, sources: Vec<(Hex, i32)>) -> BitSet {
        self.natives(map, vec![(team, sources)])
            .pop()
            .expect("one team")
    }

    /// `native` for several teams, checking the terrain once.
    fn natives(
        &self,
        map: &crate::state::Map,
        teams: Vec<(TeamId, Vec<(Hex, i32)>)>,
    ) -> Vec<BitSet> {
        let mut memo = self.0.lock().expect("sight memo");
        if memo.width != map.width
            || memo.terrain.len() != map.tiles.len()
            || memo
                .terrain
                .iter()
                .zip(&map.tiles)
                .any(|(a, t)| *a != t.terrain)
        {
            *memo = SightState {
                width: map.width,
                terrain: map.tiles.iter().map(|t| t.terrain).collect(),
                ..Default::default()
            };
        }
        Self::resolve_teams(&mut memo, map, teams)
    }

    /// `natives` plus each team's territory sight, verifying terrain and tile owners in one scan.
    fn natives_with_territory(
        &self,
        map: &crate::state::Map,
        teams: Vec<(TeamId, Vec<(Hex, i32)>)>,
        slot_of: &impl Fn(PlayerId) -> Option<usize>,
    ) -> Vec<BitSet> {
        let mut memo = self.0.lock().expect("sight memo");
        let size_changed = memo.width != map.width || memo.terrain.len() != map.tiles.len();
        let mut terrain_changed = size_changed;
        let mut owners_changed = size_changed || memo.owners.len() != map.tiles.len();
        if !terrain_changed && !owners_changed {
            for ((&a, &o), t) in memo.terrain.iter().zip(&memo.owners).zip(&map.tiles) {
                if a != t.terrain {
                    terrain_changed = true;
                    owners_changed = true;
                    break;
                }
                if o != t.owner {
                    owners_changed = true;
                }
            }
        } else if !terrain_changed {
            terrain_changed = memo
                .terrain
                .iter()
                .zip(&map.tiles)
                .any(|(a, t)| *a != t.terrain);
        }
        if terrain_changed {
            *memo = SightState {
                width: map.width,
                terrain: map.tiles.iter().map(|t| t.terrain).collect(),
                owners: map.tiles.iter().map(|t| t.owner).collect(),
                territory_by_owner: build_territory_sights(map),
                ..Default::default()
            };
        } else if owners_changed {
            memo.owners.clear();
            memo.owners.extend(map.tiles.iter().map(|t| t.owner));
            memo.territory_by_owner = build_territory_sights(map);
        }
        let mut sights = Self::resolve_teams(&mut memo, map, teams);
        for (owner, terr) in &memo.territory_by_owner {
            if let Some(slot) = slot_of(*owner) {
                sights[slot].union_with(terr);
            }
        }
        sights
    }

    fn resolve_teams(
        memo: &mut SightState,
        map: &crate::state::Map,
        teams: Vec<(TeamId, Vec<(Hex, i32)>)>,
    ) -> Vec<BitSet> {
        teams
            .into_iter()
            .map(|(team, sources)| {
                if let Some((known, seen)) = memo.teams.get(&team)
                    && *known == sources
                {
                    debug_assert_eq!(*seen, Self::union(map, &sources), "reused team sight");
                    return seen.clone();
                }
                let mut seen = BitSet::new(map.len());
                for &(pos, radius) in &sources {
                    let tiles = memo
                        .footprints
                        .entry((pos, radius))
                        .or_insert_with(|| Self::footprint(map, pos, radius));
                    debug_assert_eq!(*tiles, Self::footprint(map, pos, radius), "sight footprint");
                    for &i in tiles.iter() {
                        seen.set(i as usize);
                    }
                }
                memo.teams.insert(team, (sources, seen.clone()));
                seen
            })
            .collect()
    }

    fn union(map: &crate::state::Map, sources: &[(Hex, i32)]) -> BitSet {
        let mut seen = BitSet::new(map.len());
        for &(pos, radius) in sources {
            for i in Self::footprint(map, pos, radius) {
                seen.set(i as usize);
            }
        }
        seen
    }

    /// The tiles `pos` sees within `radius` (terrain-blocked line of sight), in axial order.
    fn footprint(map: &crate::state::Map, pos: Hex, radius: i32) -> Vec<u32> {
        let mut tiles = Vec::new();
        for target in pos.within_iter(radius) {
            if let Some(i) = map.index(target)
                && los::sees(pos, target, |h| map.get(h).map(|t| t.terrain))
            {
                tiles.push(i as u32);
            }
        }
        tiles
    }
}

/// Current native team sight: terrain-blocked unit/city footprints, plus unconditional sight of
/// owned territory and its adjacent ring. Borrowed allied sight is never forwarded.
pub fn native_visible_tiles(state: &GameState, team: TeamId) -> BitSet {
    let mut visible = state
        .map
        .sight
        .native(&state.map, team, sight_sources(state, team));
    add_territory_sight(state, team, &mut visible);
    add_air_sight(state, team, &mut visible);
    add_recon_sight(state, team, &mut visible);
    add_attack_sight(state, team, &mut visible);
    visible
}

/// An aircraft in a team's hangar (Biplane, Fighter, Bomber, the jets and the Stealth pair) lifts
/// the fog `data::AIRCRAFT_SIGHT` tiles around its city, from the air: terrain does not block it
/// (the spotting job of the Machine Age, 2026-11-14; every aircraft, 2026-11-15).
fn add_air_sight(state: &GameState, team: TeamId, visible: &mut BitSet) {
    for plane in state
        .aircraft
        .iter()
        .filter(|a| crate::data::is_aircraft(a.kind))
    {
        let Some(city) = state
            .cities
            .get(&plane.city)
            .filter(|c| state.team_of(c.owner) == team)
        else {
            continue;
        };
        for hex in city.pos.within_iter(crate::data::AIRCRAFT_SIGHT) {
            if let Some(index) = state.map.index(hex) {
                visible.set(index);
            }
        }
    }
}

/// An air reconnaissance ordered last turn (`Order::AirRecon`) lifts the fog `data::RECON_RADIUS`
/// tiles around its target for this turn only, from the air: terrain does not block it.
fn add_recon_sight(state: &GameState, team: TeamId, visible: &mut BitSet) {
    for recon in state
        .air_recons
        .iter()
        .filter(|r| r.turn.checked_add(1) == Some(state.turn) && state.team_of(r.owner) == team)
    {
        for hex in recon.target.within_iter(crate::data::RECON_RADIUS) {
            if let Some(index) = state.map.index(hex) {
                visible.set(index);
            }
        }
    }
}

/// Territory grants unconditional visibility through terrain and at any distance: every tile
/// the team owns, plus one adjacent ring. Applies to every team, AI teams included.
fn add_territory_sight(state: &GameState, team: TeamId, visible: &mut BitSet) {
    let mut member = [false; 256];
    for p in &state.players {
        if p.team == team {
            member[p.id.0 as usize] = true;
        }
    }
    let w = state.map.width as usize;
    let h = state.map.height as usize;
    for (i, tile) in state.map.tiles.iter().enumerate() {
        if let Some(owner) = tile.owner
            && member[owner.0 as usize]
        {
            visible.set(i);
            let row = i / w;
            let col = i - row * w;
            let parity = row & 1;
            if col > 0 {
                visible.set(i - 1);
            }
            if col + 1 < w {
                visible.set(i + 1);
            }
            if row > 0 {
                let up = i - w;
                let left_col = col + parity;
                if left_col > 0 {
                    visible.set(up + parity - 1);
                }
                if left_col < w {
                    visible.set(up + parity);
                }
            }
            if row + 1 < h {
                let down = i + w;
                let left_col = col + parity;
                if left_col > 0 {
                    visible.set(down + parity - 1);
                }
                if left_col < w {
                    visible.set(down + parity);
                }
            }
        }
    }
}

/// How far a city of `owner` sees before any bonus for Hills: `CITY_SIGHT`, one more with Flight.
pub fn city_sight(state: &GameState, owner: crate::types::PlayerId) -> i32 {
    let flight = !owner.is_barbarian()
        && state
            .player(owner)
            .techs
            .contains(&crate::types::TechId::Flight);
    CITY_SIGHT
        + if flight {
            crate::data::FLIGHT_CITY_SIGHT
        } else {
            0
        }
}

/// A team's sight sources: (tile, sight radius including its terrain's bonus), units then cities.
fn sight_sources(state: &GameState, team: TeamId) -> Vec<(Hex, i32)> {
    let sources = state
        .units
        .values()
        .filter(|u| state.team_of(u.owner) == team)
        .map(|u| (u.pos, crate::data::UNIT_SIGHT))
        .chain(
            state
                .cities
                .values()
                .filter(|c| state.team_of(c.owner) == team)
                .map(|c| (c.pos, city_sight(state, c.owner))),
        );
    sources
        .map(|(pos, base_radius)| {
            let bonus = crate::data::sight_bonus(state.map.get(pos).map(|t| t.terrain));
            (pos, base_radius + bonus)
        })
        .collect()
}

/// Team pairs (lower id first) in contact right now: one team's own units or cities see a unit,
/// city or owned tile of the other. Contact is mutual, as in Civ 6: seeing them means meeting
/// them. Only native sight counts (an ally's borrowed sight introduces nobody) and barbarians are
/// never met.
pub fn contact_pairs(state: &GameState) -> std::collections::BTreeSet<(TeamId, TeamId)> {
    let mut pairs = std::collections::BTreeSet::new();
    for team in state.teams() {
        let seen = native_visible_tiles(state, team);
        team_contacts(state, team, &seen, &mut pairs);
    }
    pairs
}

/// The pairs `team` is in contact with through its own sight `seen` (see `contact_pairs`).
fn team_contacts(
    state: &GameState,
    team: TeamId,
    seen: &BitSet,
    pairs: &mut std::collections::BTreeSet<(TeamId, TeamId)>,
) {
    team_contacts_filtered(state, team, seen, None, pairs);
}

/// Like [`team_contacts`], optionally restricting discovery to teams whose bit is set in
/// `unmet_mask` (avoiding `BTreeSet` inserts for already-met teams and exiting early once all
/// remaining unmet teams are found).
fn team_contacts_filtered(
    state: &GameState,
    team: TeamId,
    seen: &BitSet,
    mut unmet_mask: Option<u64>,
    pairs: &mut std::collections::BTreeSet<(TeamId, TeamId)>,
) {
    let visible = |pos: Hex| state.map.index(pos).is_some_and(|i| seen.get(i));
    let mut meet = |owner: crate::PlayerId| -> bool {
        if owner.is_barbarian() {
            return false;
        }
        let other = state.team_of(owner);
        if other == team {
            return false;
        }
        if let Some(mask) = unmet_mask.as_mut() {
            let bit = 1u64 << other.0;
            if (*mask & bit) == 0 {
                return false;
            }
            *mask &= !bit;
            pairs.insert((team.min(other), team.max(other)));
            return *mask == 0;
        }
        pairs.insert((team.min(other), team.max(other)));
        false
    };
    for unit in state.units.values() {
        if visible(unit.pos) && meet(unit.owner) {
            return;
        }
    }
    for city in state.cities.values() {
        if visible(city.pos) && meet(city.owner) {
            return;
        }
    }
    for i in seen.iter_ones() {
        if let Some(owner) = state.map.tiles[i].owner
            && meet(owner)
        {
            return;
        }
    }
}

/// Each team's `visible_tiles`, without recording them anywhere.
pub(crate) fn seen_by_team(state: &GameState) -> BTreeMap<TeamId, BitSet> {
    let teams = state.teams();
    let natives = native_sight_by_team(state, &teams);
    teams
        .into_iter()
        .map(|team| {
            (
                team,
                visible_from_natives(state, team, &natives).into_owned(),
            )
        })
        .collect()
}

/// Record only currently visible tiles in each player's exploration and memory (shared vision).
pub fn update_explored(state: &mut GameState) {
    let _ = update_explored_and_seen(state, false, true);
}

/// [`update_explored`], optionally returning each team's computed `visible_tiles` so an
/// immediately following sleeper check does not recompute sight for the same state.
/// When `public_map_dirty` is false (e.g. a movement round that neither captured/burned a city
/// nor explored a ruin), public ownership and city identity on unseen fogged tiles cannot have
/// changed since the previous pass, so the full-map fog scan is skipped.
pub(crate) fn update_explored_and_seen(
    state: &mut GameState,
    return_seen: bool,
    public_map_dirty: bool,
) -> Option<BTreeMap<TeamId, BitSet>> {
    update_explored_and_seen_incremental(state, return_seen, public_map_dirty, None)
}

/// [`update_explored_and_seen`], optionally reusing the previous movement round's `seen` map
/// (`prev_seen`) when `!public_map_dirty` so already-visible non-city tiles skip redundant
/// `tile_memory` rewrites.
pub(crate) fn update_explored_and_seen_incremental(
    state: &mut GameState,
    return_seen: bool,
    public_map_dirty: bool,
    prev_seen: Option<&BTreeMap<TeamId, BitSet>>,
) -> Option<BTreeMap<TeamId, BitSet>> {
    struct CityIdxScratch {
        idx: Vec<u32>,
        dirty: Vec<usize>,
    }
    thread_local! {
        static CITY_IDX: std::cell::RefCell<CityIdxScratch> = const {
            std::cell::RefCell::new(CityIdxScratch {
                idx: Vec::new(),
                dirty: Vec::new(),
            })
        };
    }
    let map_len = state.map.len();
    let mut city_ids: Vec<crate::types::CityId> = Vec::with_capacity(state.cities.len());
    CITY_IDX.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let CityIdxScratch {
            idx: city_idx,
            dirty: city_tiles,
        } = &mut *scratch;
        for i in city_tiles.drain(..) {
            if i < city_idx.len() {
                city_idx[i] = u32::MAX;
            }
        }
        if city_idx.len() < map_len {
            city_idx.resize(map_len, u32::MAX);
        }
        for city in state.cities.values() {
            if let Some(i) = state.map.index(city.pos) {
                city_idx[i] = city_ids.len() as u32;
                city_ids.push(city.id);
                city_tiles.push(i);
            }
        }
        let teams = state.teams();
        let alive_teams: Vec<bool> = teams.iter().map(|&t| state.team_alive(t)).collect();
        let all_small_teams = teams.iter().all(|t| t.0 < 64);
        let mut contacts = std::collections::BTreeSet::new();
        // Native sight depends on units, cities, terrain and techs, which this pass doesn't
        // change: compute it once per team, for the team itself and for its allies' shared sight.
        let natives = native_sight_by_team(state, &teams);
        let mut seen_out = return_seen.then(BTreeMap::new);
        for (team_slot, &team) in teams.iter().enumerate() {
            let native = &natives[&team];
            let seen = visible_from_natives(state, team, &natives);
            if !state.aircraft.is_empty() {
                let visible_aircraft: Vec<_> = state
                    .aircraft
                    .iter()
                    .filter_map(|a| {
                        let city = state.cities.get(&a.city)?;
                        (state.team_of(city.owner) != team
                            && state.map.index(city.pos).is_some_and(|i| seen.get(i)))
                        .then_some((city.owner, a.kind, a.city))
                    })
                    .collect();
                if !visible_aircraft.is_empty()
                    && let Some(observer) =
                        state.players.iter().find(|p| p.team == team).map(|p| p.id)
                {
                    let turn = state.turn;
                    for (owner, kind, city) in visible_aircraft {
                        crate::rules::remember_air_contact(
                            state,
                            observer,
                            owner,
                            Some(kind),
                            turn,
                            Some(city),
                        );
                    }
                }
            }
            if alive_teams[team_slot]
                && let Some(known) = state.diplomacy.as_ref().and_then(|d| d.contacts.as_ref())
            {
                if all_small_teams {
                    let mut unmet_mask = 0u64;
                    for (other_slot, &other) in teams.iter().enumerate() {
                        if other != team
                            && alive_teams[other_slot]
                            && !known.contains(&(team.min(other), team.max(other)))
                        {
                            unmet_mask |= 1u64 << other.0;
                        }
                    }
                    if unmet_mask != 0 {
                        team_contacts_filtered(
                            state,
                            team,
                            native,
                            Some(unmet_mask),
                            &mut contacts,
                        );
                    }
                } else if teams.iter().enumerate().any(|(other_slot, &other)| {
                    other != team
                        && alive_teams[other_slot]
                        && !known.contains(&(team.min(other), team.max(other)))
                }) {
                    team_contacts_filtered(state, team, native, None, &mut contacts);
                }
            }
            let mut observations: Vec<_> = state
                .players
                .iter()
                .filter(|p| p.team == team)
                .map(|p| (p.id, threat_observations(state, p.id, seen.as_ref())))
                .collect();
            let cities_map = &state.cities;
            let map_tiles = &state.map.tiles;
            let prev_team_seen = (!public_map_dirty)
                .then(|| prev_seen.and_then(|m| m.get(&team)))
                .flatten();
            let city_idx_slice = &city_idx[..map_len];
            let update_visible_tile = |player: &mut crate::state::Player, i: usize| {
                let tile = &map_tiles[i];
                let ci = city_idx_slice[i];
                if let Some(mem) = &mut player.tile_memory[i] {
                    mem.owner = tile.owner;
                    mem.ruin = tile.ruin;
                    mem.improved = tile.improved;
                    mem.terrain_improvement = tile.terrain_improvement;
                    mem.pillaged = tile.pillaged;
                    if ci == u32::MAX {
                        if mem.city.is_some() {
                            mem.city = None;
                        }
                    } else {
                        let city = &cities_map[&city_ids[ci as usize]];
                        match &mut mem.city {
                            Some(existing) => existing.update_from_city(city),
                            None => mem.city = Some(CityMemory::from(city)),
                        }
                    }
                } else {
                    player.tile_memory[i] = Some(TileMemory {
                        owner: tile.owner,
                        ruin: tile.ruin,
                        improved: tile.improved,
                        terrain_improvement: tile.terrain_improvement,
                        pillaged: tile.pillaged,
                        city: (ci != u32::MAX)
                            .then(|| CityMemory::from(&cities_map[&city_ids[ci as usize]])),
                    });
                }
            };
            for (obs_idx, player) in state
                .players
                .iter_mut()
                .filter(|p| p.team == team)
                .enumerate()
            {
                debug_assert_eq!(observations[obs_idx].0, player.id);
                player.observed_threats = std::mem::take(&mut observations[obs_idx].1);
                // Never fill unseen fog from live state.
                let was_resized = player.tile_memory.len() != map_len;
                if was_resized {
                    player.tile_memory.resize(map_len, None);
                }
                player.explored.union_with(native);
                // Ascending map indices, just like the full scan. Public ownership and city
                // identity change on explored land; private observations change only in sight.
                if let Some(prev) = prev_team_seen
                    && !was_resized
                {
                    for i in seen.iter_ones_not_in(prev) {
                        update_visible_tile(player, i);
                    }
                    for &i in city_tiles.iter() {
                        if seen.get(i) {
                            update_visible_tile(player, i);
                        }
                    }
                } else {
                    for i in seen.iter_ones() {
                        update_visible_tile(player, i);
                    }
                }
                if public_map_dirty {
                    for (i, tile) in map_tiles.iter().enumerate() {
                        if seen.get(i) {
                            continue;
                        }
                        if let Some(memory) = &mut player.tile_memory[i] {
                            if memory.owner != tile.owner {
                                memory.owner = tile.owner;
                            }
                            let ci = city_idx_slice[i];
                            if ci == u32::MAX {
                                if memory.city.is_some() {
                                    memory.city = None;
                                }
                            } else {
                                let city = &cities_map[&city_ids[ci as usize]];
                                match &mut memory.city {
                                    Some(existing) => {
                                        existing.update_public_identity_from_city(city)
                                    }
                                    None => {
                                        memory.city =
                                            Some(CityMemory::with_public_identity_from_city(city));
                                    }
                                }
                            }
                        } else if player.explored.get(i) {
                            let ci = city_idx_slice[i];
                            player.tile_memory[i] = Some(TileMemory {
                                owner: tile.owner,
                                ruin: false,
                                improved: false,
                                terrain_improvement: None,
                                pillaged: false,
                                city: (ci != u32::MAX).then(|| {
                                    CityMemory::with_public_identity_from_city(
                                        &cities_map[&city_ids[ci as usize]],
                                    )
                                }),
                            });
                        }
                    }
                }
            }
            if let Some(barbarians) = state.barbarians.as_mut() {
                barbarians.remember(team, seen.as_ref(), &state.map);
            }
            if let Some(out) = seen_out.as_mut() {
                out.insert(team, seen.into_owned());
            }
        }
        for i in city_tiles.drain(..) {
            city_idx[i] = u32::MAX;
        }
        // First contact is permanent: an Alliance needs it (`diplomacy::check_order`).
        if !contacts.is_empty()
            && let Some(known) = state.diplomacy.as_mut().and_then(|d| d.contacts.as_mut())
        {
            known.extend(contacts);
        }
        seen_out
    })
}

/// Whether any living member of `team` knows `Printing Press`.
pub fn team_knows_printing_press(state: &GameState, team: TeamId) -> bool {
    team != TeamId::BARBARIAN
        && state.players.iter().any(|p| {
            p.team == team && p.alive && p.techs.contains(&crate::types::TechId::PrintingPress)
        })
}

/// Current Printing Press map-expansion radius (in hexes beyond owned borders) during resolution
/// of `turn`, given the team's clock `start_turn`: 5 hexes on start, then +1 every 5 turns.
pub fn printing_press_radius(start_turn: u32, turn: u32) -> u32 {
    crate::data::PRINTING_PRESS_INITIAL_RADIUS
        + turn.saturating_sub(start_turn) / crate::data::PRINTING_PRESS_RING_INTERVAL
}

/// Current Printing Press map-expansion reach and turns until the next +1 hex ring, as shown on
/// planning turn `planning_turn` (after `start_turn` has resolved at least once).
pub fn printing_press_status(start_turn: u32, planning_turn: u32) -> crate::view::MapExpansionView {
    let interval = crate::data::PRINTING_PRESS_RING_INTERVAL;
    let resolved = planning_turn.saturating_sub(1);
    let steps = resolved.saturating_sub(start_turn) / interval;
    let radius = crate::data::PRINTING_PRESS_INITIAL_RADIUS + steps;
    let next_resolve = start_turn.saturating_add((steps + 1) * interval);
    let turns_to_next_ring = next_resolve
        .saturating_sub(planning_turn)
        .saturating_add(1)
        .clamp(1, interval);
    crate::view::MapExpansionView {
        radius,
        turns_to_next_ring,
    }
}

/// Invert [`printing_press_status`] so search determinization preserves the exact clock start turn.
pub fn printing_press_start_from_view(
    planning_turn: u32,
    radius: u32,
    turns_to_next_ring: u32,
) -> u32 {
    let interval = crate::data::PRINTING_PRESS_RING_INTERVAL;
    let steps = radius.saturating_sub(crate::data::PRINTING_PRESS_INITIAL_RADIUS);
    let next_resolve = planning_turn
        .saturating_add(turns_to_next_ring.max(1))
        .saturating_sub(1);
    next_resolve.saturating_sub((steps + 1) * interval)
}

/// All tiles on `state.map` within `radius` hexes of any tile currently owned by `team`
/// (allies' land excluded). Computed in O(W * H) via multi-source BFS on the convex hex grid.
pub(crate) fn tiles_within_owned_borders(state: &GameState, team: TeamId, radius: u32) -> BitSet {
    let map = &state.map;
    let map_len = map.len();
    let mut reached = BitSet::new(map_len);
    if map_len == 0 {
        return reached;
    }
    let max_dist = radius.min(u32::from(u16::MAX - 1)) as u16;
    let mut member = [false; 256];
    for p in &state.players {
        if p.team == team {
            member[p.id.0 as usize] = true;
        }
    }
    let mut dist = vec![u16::MAX; map_len];
    let mut queue = Vec::new();
    for (i, tile) in map.tiles.iter().enumerate() {
        if let Some(owner) = tile.owner
            && !owner.is_barbarian()
            && member[owner.0 as usize]
        {
            dist[i] = 0;
            reached.set(i);
            queue.push(i);
        }
    }
    if queue.is_empty() || max_dist == 0 {
        return reached;
    }
    let width = map.width;
    let height = map.height;
    let fast_grid = width > 0 && height > 0 && map_len == (width as usize) * (height as usize);
    let mut head = 0usize;
    while head < queue.len() {
        let idx = queue[head];
        head += 1;
        let d = dist[idx];
        if d >= max_dist {
            continue;
        }
        let next_d = d + 1;
        if fast_grid {
            let row = (idx as i32) / width;
            let col = (idx as i32) - row * width;
            let offsets = if (row & 1) == 0 {
                &EVEN_ROW_OFFSETS
            } else {
                &ODD_ROW_OFFSETS
            };
            for &(dc, dr) in offsets {
                let nc = col + dc;
                let nr = row + dr;
                if nc >= 0 && nc < width && nr >= 0 && nr < height {
                    let nb = (nr * width + nc) as usize;
                    if dist[nb] == u16::MAX {
                        dist[nb] = next_d;
                        reached.set(nb);
                        queue.push(nb);
                    }
                }
            }
        } else {
            for h in map.hex_at(idx).neighbors() {
                if let Some(nb) = map.index(h)
                    && dist[nb] == u16::MAX
                {
                    dist[nb] = next_d;
                    reached.set(nb);
                    queue.push(nb);
                }
            }
        }
    }
    reached
}

/// Mark only newly explored tiles in `tiles` as explored for every member of `team`.
/// Already-explored tiles are left completely untouched so remembered ruins, pillage state,
/// and city damage are never refreshed by passive map expansion.
fn explore_new_tiles_for_team(
    state: &mut GameState,
    team: TeamId,
    tiles: &BitSet,
    city_by_tile: &BTreeMap<usize, crate::types::CityId>,
) {
    let map_len = state.map.len();
    let map_tiles = &state.map.tiles;
    let cities = &state.cities;
    for player in state.players.iter_mut().filter(|p| p.team == team) {
        if player.tile_memory.len() != map_len {
            player.tile_memory.resize(map_len, None);
        }
        for i in tiles.iter_ones() {
            if player.explored.get(i) || player.tile_memory[i].is_some() {
                continue;
            }
            player.explored.set(i);
            let tile = &map_tiles[i];
            player.tile_memory[i] = Some(TileMemory {
                owner: tile.owner,
                ruin: tile.ruin,
                improved: false,
                terrain_improvement: None,
                pillaged: false,
                city: city_by_tile
                    .get(&i)
                    .and_then(|cid| cities.get(cid))
                    .map(CityMemory::with_public_identity_from_city),
            });
        }
    }
}

/// End-of-turn Printing Press passive map expansion and automatic contact.
///
/// Runs once per turn in `resolve_turn` after borders are final and before `barbarians::end_of_turn`:
/// 1. Starts the team's clock at `state.turn` the first time any living member knows `Printing Press`.
/// 2. Computes tiles within `5 + (turn - start) / 5` hexes of the team's currently owned land
///    (excluding allies' land).
/// 3. Collects mutual contacts across all teams from the same pre-update snapshot (checking every
///    tile in reach for owned tiles and city tiles ONLY — never units, never `native_visible_tiles`,
///    skipping dead teams, barbarians, and `contacts: None`) so seat order cannot matter.
/// 4. Marks only newly explored tiles as explored (leaving already-explored tiles untouched).
pub fn apply_printing_press_expansion(state: &mut GameState) {
    let teams: Vec<TeamId> = state
        .teams()
        .into_iter()
        .filter(|&t| state.team_alive(t) && team_knows_printing_press(state, t))
        .collect();
    if teams.is_empty() {
        return;
    }
    let mut reaches: Vec<(TeamId, BitSet)> = Vec::with_capacity(teams.len());
    for team in teams {
        let start = *state.printing_press_start.entry(team).or_insert(state.turn);
        let radius = printing_press_radius(start, state.turn);
        let reach = tiles_within_owned_borders(state, team, radius);
        reaches.push((team, reach));
    }
    // Collect contacts across all teams from the same pre-update snapshot.
    let mut new_contacts = std::collections::BTreeSet::new();
    if state
        .diplomacy
        .as_ref()
        .and_then(|d| d.contacts.as_ref())
        .is_some()
    {
        for &(team, ref reach) in &reaches {
            for city in state.cities.values() {
                if city.owner.is_barbarian() {
                    continue;
                }
                let other = state.team_of(city.owner);
                if other != team
                    && state.team_alive(other)
                    && state.map.index(city.pos).is_some_and(|i| reach.get(i))
                {
                    new_contacts.insert((team.min(other), team.max(other)));
                }
            }
            for i in reach.iter_ones() {
                if let Some(owner) = state.map.tiles[i].owner
                    && !owner.is_barbarian()
                {
                    let other = state.team_of(owner);
                    if other != team && state.team_alive(other) {
                        new_contacts.insert((team.min(other), team.max(other)));
                    }
                }
            }
        }
    }
    let city_by_tile: BTreeMap<usize, crate::types::CityId> = state
        .cities
        .values()
        .filter_map(|c| state.map.index(c.pos).map(|i| (i, c.id)))
        .collect();
    for (team, reach) in &reaches {
        explore_new_tiles_for_team(state, *team, reach, &city_by_tile);
    }
    if !new_contacts.is_empty()
        && let Some(known) = state.diplomacy.as_mut().and_then(|d| d.contacts.as_mut())
    {
        known.extend(new_contacts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CityId, Faction, GameSetup, Order, Terrain, UnitKind,
        diplomacy::RelationState,
        game::{blank_game, spawn_unit},
        state::Map,
        view::{ViewDetail, player_view_detail, public_view},
    };

    const P0: PlayerId = PlayerId(0);
    const P1: PlayerId = PlayerId(1);

    fn city(state: &mut GameState, owner: PlayerId, pos: Hex) {
        let id = CityId(state.cities.len() as u32);
        let city = crate::rules::test_support::bare_city(id, owner, pos, true);
        state.cities.insert(id, city);
    }

    #[test]
    fn owned_land_and_its_ring_ignore_hills_and_forest() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Germany]);
        let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
        let owned = Hex::new(20, 12);
        let ring = Hex::new(21, 12);
        let far = Hex::new(22, 12);
        let blocker = Hex::new(19, 12);
        spawn_unit(&mut state, P0, UnitKind::Scout, Hex::new(18, 12));
        state.map.get_mut(owned).unwrap().owner = Some(P0);
        state.map.get_mut(owned).unwrap().terrain = Terrain::Hills;
        state.map.get_mut(blocker).unwrap().terrain = Terrain::Forest;
        state.map.get_mut(ring).unwrap().terrain = Terrain::Forest;
        assert!(
            native_visible_tiles(&state, state.team_of(P0)).get(state.map.index(owned).unwrap())
        );
        assert!(
            native_visible_tiles(&state, state.team_of(P0)).get(state.map.index(ring).unwrap())
        );
        assert!(
            !native_visible_tiles(&state, state.team_of(P0)).get(state.map.index(far).unwrap())
        );
    }

    #[test]
    fn celtic_archers_are_seen_inside_rival_territory_like_any_unit() {
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Celts]);
        setup.players[1].team = crate::TeamId(1);
        let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
        let pos = Hex::new(12, 8);
        state.map.get_mut(pos).unwrap().owner = Some(P0);
        let hunter = spawn_unit(&mut state, P1, UnitKind::Crossbowman, pos);
        let view = crate::player_view(&state, P0);
        assert!(view.tile(pos).unwrap().visible);
        assert!(view.units.iter().any(|unit| unit.id == hunter));
    }

    #[test]
    fn ai_and_human_views_share_territory_visibility() {
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Germany]);
        setup.players[1].team = crate::TeamId(1);
        let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
        let owned = Hex::new(20, 12);
        state.map.get_mut(owned).unwrap().owner = Some(P0);
        spawn_unit(&mut state, P1, UnitKind::Crossbowman, Hex::new(21, 12));
        let public = public_view(&state);
        let human = player_view_detail(&state, P0, &public, ViewDetail::Full);
        let ai = player_view_detail(&state, P0, &public, ViewDetail::Decisions);
        assert_eq!(human.tiles, ai.tiles);
        assert_eq!(human.units, ai.units);
        assert!(human.units.iter().any(|u| u.owner == P1));
    }

    #[test]
    fn ordinary_ranged_attacker_is_visible_for_the_victim_turn() {
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Germany]);
        setup.players[1].team = crate::TeamId(1);
        let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
        state.diplomacy.as_mut().unwrap().relations[0].state = RelationState::War;
        let victim = Hex::new(20, 12);
        let screen = Hex::new(21, 12);
        let shooter = Hex::new(22, 12);
        city(&mut state, P0, Hex::new(3, 3));
        city(&mut state, P1, Hex::new(36, 20));
        state.map.get_mut(screen).unwrap().terrain = Terrain::Forest;
        state.map.get_mut(shooter).unwrap().terrain = Terrain::Hills;
        spawn_unit(&mut state, P0, UnitKind::Spearman, victim);
        let attacker = spawn_unit(&mut state, P1, UnitKind::Archer, shooter);
        let (next, events) = crate::resolve_turn(
            &state,
            &[(
                P1,
                vec![Order::RangedAttack {
                    unit: attacker,
                    target: victim,
                }],
            )]
            .into(),
        );
        let view = crate::player_view(&next, P0);
        let lit = |view: &crate::view::PlayerView, at| view.tile(at).is_some_and(|t| t.visible);
        assert!(!lit(&crate::player_view(&state, P0), shooter));
        assert!(lit(&view, shooter) && view.tile(shooter).unwrap().explored);
        assert!(
            shooter
                .neighbors()
                .iter()
                .any(|&h| !lit(&view, h) && next.map.index(h).is_some()),
            "only its own tile"
        );
        assert!(
            view.units.iter().any(|unit| unit.id == attacker),
            "events: {events:#?}"
        );
        assert!(
            crate::rules::battle::check_visible(&next, P0, shooter, &mut None).is_ok(),
            "it may be shot back at"
        );
        // Range and line of sight still apply: a forest stops an Archer, not a Howitzer with Steel.
        let mut answer = next.clone();
        for h in shooter.neighbors() {
            answer.map.get_mut(h).unwrap().terrain = Terrain::Forest;
        }
        answer.player_mut(P0).techs.insert(crate::TechId::Steel);
        let gun = spawn_unit(&mut answer, P0, UnitKind::Howitzer, Hex::new(20, 13));
        let bow = spawn_unit(&mut answer, P0, UnitKind::Archer, Hex::new(20, 12));
        let shot = |state: &GameState, unit| {
            let order = Order::RangedAttack {
                unit,
                target: shooter,
            };
            crate::validate_orders(state, P0, &[order])
        };
        assert_eq!(shot(&answer, gun), vec![]);
        assert!(!shot(&answer, bow).is_empty());
        answer.units.get_mut(&attacker).unwrap().attack_revealed_at = None;
        assert!(!shot(&answer, gun).is_empty(), "only the reveal shows it");
        // The sight stays on the tile it attacked from: where it goes next is not shown.
        let mut moved = next.clone();
        let away = Hex::new(26, 12);
        moved.units.get_mut(&attacker).unwrap().pos = away;
        let after = crate::player_view(&moved, P0);
        assert!(lit(&after, shooter) && !lit(&after, away));
        assert!(!after.units.iter().any(|unit| unit.id == attacker));
        let report = crate::event_visibility::visible_events(
            &events,
            &crate::player_view(&state, P0),
            &view,
        );
        assert!(report.iter().any(|event| matches!(event,
            crate::event_visibility::VisibleEvent::Complete(crate::Event::Battle {
                attacker_at: Some(at), ..
            }) if *at == shooter
        )));
        let (later, _) = crate::resolve_turn(&next, &Default::default());
        assert!(!lit(&crate::player_view(&later, P0), shooter));
        assert!(
            !crate::player_view(&later, P0)
                .units
                .iter()
                .any(|unit| unit.id == attacker)
        );
    }

    #[test]
    fn offset_neighbor_tables_match_hex_neighbors() {
        let map = Map::new(12, 12, Terrain::Grassland);
        for row in 0..map.height {
            let offsets = if (row & 1) == 0 {
                &EVEN_ROW_OFFSETS
            } else {
                &ODD_ROW_OFFSETS
            };
            for col in 0..map.width {
                let h = Hex::from_offset(col, row);
                let expected: Vec<usize> = h
                    .neighbors()
                    .into_iter()
                    .filter_map(|nb| map.index(nb))
                    .collect();
                let actual: Vec<usize> = offsets
                    .iter()
                    .filter_map(|&(dc, dr)| {
                        let nc = col + dc;
                        let nr = row + dr;
                        (nc >= 0 && nc < map.width && nr >= 0 && nr < map.height)
                            .then_some((nr * map.width + nc) as usize)
                    })
                    .collect();
                assert_eq!(actual, expected, "mismatch at ({col}, {row})");
            }
        }
    }

    #[test]
    fn territory_sight_fast_neighbors_match_hex_neighbors_on_all_tiles() {
        let mut setup = crate::state::GameSetup::all_ai(1);
        setup.players.truncate(2);
        setup.width = 9;
        setup.height = 7;
        let mut state = crate::game::blank_game(&setup, Map::new(9, 7, Terrain::Grassland));
        let team = state.team_of(PlayerId(0));
        let len = state.map.len();
        for idx in 0..len {
            for t in &mut state.map.tiles {
                t.owner = None;
            }
            state.map.tiles[idx].owner = Some(PlayerId(0));
            let mut got = BitSet::new(len);
            add_territory_sight(&state, team, &mut got);

            let mut expected = BitSet::new(len);
            expected.set(idx);
            for nb in state.map.hex_at(idx).neighbors() {
                if let Some(j) = state.map.index(nb) {
                    expected.set(j);
                }
            }
            assert_eq!(
                got, expected,
                "territory sight mismatch at tile index {idx}"
            );
        }
    }

    #[test]
    fn quick_unit_sees_never_returns_false_positives() {
        let mut setup = crate::state::GameSetup::all_ai(1);
        setup.players.truncate(2);
        setup.width = 9;
        setup.height = 7;
        let mut map = Map::new(9, 7, Terrain::Grassland);
        map.get_mut(Hex::from_offset(4, 3)).unwrap().terrain = Terrain::Hills;
        map.get_mut(Hex::from_offset(5, 3)).unwrap().terrain = Terrain::Forest;
        map.get_mut(Hex::from_offset(6, 3)).unwrap().terrain = Terrain::Mountains;
        let mut state = crate::game::blank_game(&setup, map);
        let unit_pos = Hex::from_offset(4, 3);
        spawn_unit(&mut state, PlayerId(0), crate::UnitKind::Spearman, unit_pos);
        state.map.get_mut(Hex::from_offset(1, 1)).unwrap().owner = Some(PlayerId(0));
        let team = state.team_of(PlayerId(0));
        let full = visible_tiles(&state, team);
        for idx in 0..state.map.len() {
            let target = state.map.hex_at(idx);
            if quick_unit_sees(&state, Some(unit_pos), team, target) {
                assert!(
                    full.get(idx),
                    "quick_unit_sees false positive at {target:?} (idx {idx})"
                );
            }
        }
        assert!(quick_unit_sees(&state, Some(unit_pos), team, unit_pos));
        assert!(quick_unit_sees(
            &state,
            Some(unit_pos),
            team,
            Hex::from_offset(5, 3)
        ));
        assert!(quick_unit_sees(
            &state,
            Some(unit_pos),
            team,
            Hex::from_offset(1, 2)
        ));
    }

    #[test]
    fn a_unit_on_a_mountain_sees_two_tiles_farther_than_on_flat_land() {
        let mut setup = crate::state::GameSetup::all_ai(1);
        setup.players.truncate(2);
        setup.width = 15;
        setup.height = 11;
        let at = Hex::from_offset(7, 5);
        for (ground, reach) in [
            (Terrain::Grassland, 2),
            (Terrain::Hills, 3),
            (Terrain::Mountains, 4),
        ] {
            let mut map = Map::new(15, 11, Terrain::Grassland);
            map.get_mut(at).unwrap().terrain = ground;
            let mut state = crate::game::blank_game(&setup, map);
            spawn_unit(&mut state, PlayerId(0), crate::UnitKind::Spearman, at);
            let team = state.team_of(PlayerId(0));
            let seen = visible_tiles(&state, team);
            for i in 0..state.map.len() {
                let h = state.map.hex_at(i);
                assert_eq!(seen.get(i), at.distance(h) <= reach, "{ground:?} {h:?}");
                assert!(!quick_unit_sees(&state, Some(at), team, h) || seen.get(i));
            }
        }
    }

    #[test]
    fn incremental_visibility_and_territory_cache_invalidation_match_full_recompute() {
        let mut setup = crate::state::GameSetup::all_ai(19);
        setup.players.truncate(3);
        let mut base = crate::new_game(&setup);
        let seen0 = update_explored_and_seen(&mut base, true, true).unwrap();

        // Advance unit positions (no border change): incremental with `prev_seen` must match
        // a clean full recompute on a cloned state.
        let mut inc = base.clone();
        let mut full = base.clone();
        if let Some(u) = inc.units.values_mut().next() {
            let next = u
                .pos
                .neighbors()
                .into_iter()
                .find(|&h| inc.map.get(h).is_some())
                .unwrap();
            u.pos = next;
        }
        if let Some(u) = full.units.values_mut().next() {
            let next = u
                .pos
                .neighbors()
                .into_iter()
                .find(|&h| full.map.get(h).is_some())
                .unwrap();
            u.pos = next;
        }
        let seen_inc =
            update_explored_and_seen_incremental(&mut inc, true, false, Some(&seen0)).unwrap();
        let seen_full = update_explored_and_seen(&mut full, true, true).unwrap();
        assert_eq!(seen_inc, seen_full);
        assert_eq!(inc.players, full.players);

        // Mutate a tile border owner: SightMemo territory cache must invalidate and reflect new sight.
        let tile_idx = (0..inc.map.len())
            .find(|&i| inc.map.tiles[i].owner.is_none())
            .expect("unowned tile");
        inc.map.tiles[tile_idx].owner = Some(PlayerId(0));
        full.map.tiles[tile_idx].owner = Some(PlayerId(0));
        let seen_inc2 = update_explored_and_seen(&mut inc, true, true).unwrap();
        let team0 = inc.team_of(PlayerId(0));
        assert!(seen_inc2[&team0].get(tile_idx));
        let expected_direct = visible_tiles(&full, team0);
        assert_eq!(seen_inc2[&team0], expected_direct);
    }
}
