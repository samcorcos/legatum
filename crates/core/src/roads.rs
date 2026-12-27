//! Roads: the Yam Relay Station's open road.
//!
//! When the first Yam Relay Station completes, every city on the map (all empires, enemy land
//! included) is joined to the Station's city by roads, and a city founded later is joined the next
//! turn while a Station stands (`extend`). Roads are land, not a city's property: a captured or
//! razed Station, or a razed city, takes none of them away, and nothing ever removes one.
//!
//! Movement: entering a road tile costs 1 move whatever the terrain (`Map::move_cost`), and a
//! unit that starts its turn on a road has +1 move (`rules::units::reset_turn`). Roads grant no
//! passage: Peace borders still apply (`GameState::passage_allowed`).
//!
//! The layout is deterministic integer arithmetic. Cities join one at a time, nearest to the
//! Station first. Each runs a Dijkstra search over land and ends at the road tile (a terminal)
//! where its new road plus the trip along the existing network to the Station is cheapest, so
//! branches share trunks and every road leads towards the Station (a shortest-path tree grown
//! outward). Costs, in 64ths of a move: a new road tile costs 64 x its terrain cost (water and
//! mountains are impassable except for Swiss city pairs, where peaks cost as much as Hills), a step along existing road costs 48 (joining
//! a trunk beats building a parallel one), and a tile off the straight line from the city to
//! the Station costs a little more (about 1 per 0.4 tile of distance), so a road runs as a
//! straight line rather than a zig-zag or an L.

use crate::hex::Hex;
use crate::state::Map;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// `Tile::road` bit marking a road tile that has no link yet (the Station's own tile at first).
pub const NODE: u8 = 1 << 6;

const NEW_ROAD: i32 = 64;
const ALONG_ROAD: i32 = 48;
/// Straight-line penalty: 1 per this many plane units off the line (a tile is about 3464 wide).
const DEVIATION_UNIT: i64 = 1500;

/// Flat plane coordinates, doubled and scaled so hex centres are integers (pointy-top odd-r:
/// x = sqrt(3) (q + r/2), y = 1.5 r, both times 2000).
fn plane(h: Hex) -> (i64, i64) {
    (1732 * (2 * h.q as i64 + h.r as i64), 3000 * h.r as i64)
}

fn dir_of(from: Hex, to: Hex) -> usize {
    from.neighbors()
        .iter()
        .position(|&n| n == to)
        .expect("adjacent hexes")
}

/// Links `a` and `b` (adjacent) both ways, marking both as road.
fn link(map: &mut Map, a: Hex, b: Hex) {
    map.roaded = true;
    let d = dir_of(a, b);
    map.get_mut(a).expect("on map").road |= NODE | (1 << d);
    map.get_mut(b).expect("on map").road |= NODE | (1 << ((d + 3) % 6));
}

/// Roads reach `to` from `from` as one link of the network (both tiles are road).
pub fn linked(map: &Map, from: Hex, to: Hex) -> bool {
    from.distance(to) == 1
        && map
            .get(from)
            .is_some_and(|t| t.road & (1 << dir_of(from, to)) != 0)
}

/// Steps along the existing network from every road tile to `hub` (BFS over links); -1 where
/// a road tile is not joined to it.
fn network_steps(map: &Map, hub: Hex, alpine: bool) -> Vec<i32> {
    let mut steps = vec![-1; map.len()];
    let Some(start) = map.index(hub) else {
        return steps;
    };
    steps[start] = 0;
    let mut queue = std::collections::VecDeque::from([hub]);
    while let Some(h) = queue.pop_front() {
        let here = steps[map.index(h).expect("on map")];
        let mask = map.get(h).expect("on map").road;
        for (d, nb) in h.neighbors().into_iter().enumerate() {
            if mask & (1 << d) == 0 {
                continue;
            }
            if let Some(i) = map.index(nb)
                && steps[i] < 0
                && (alpine || map.tiles[i].terrain != crate::types::Terrain::Mountains)
            {
                steps[i] = here + 1;
                queue.push_back(nb);
            }
        }
    }
    steps
}

#[cfg(test)]
pub fn network_steps_for_tests(map: &Map, hub: Hex) -> Vec<i32> {
    network_steps(map, hub, false)
}

/// Lays the road from `city` to the network rooted at `hub`: the cheapest new road plus network
/// trip (see the module doc). Returns false when no road tile is reachable over land.
fn connect_one(map: &mut Map, hub: Hex, city: Hex, net: &[i32], alpine: bool) -> bool {
    let n = map.len();
    let (ax, ay) = plane(city);
    let (hx, hy) = plane(hub);
    let (dx, dy) = (hx - ax, hy - ay);
    let len = ((dx * dx + dy * dy) as u64).isqrt() as i64;
    let deviation = |h: Hex| -> i32 {
        if len == 0 {
            return 0;
        }
        let (x, y) = plane(h);
        let cross = (dx * (y - ay) - dy * (x - ax)).abs();
        (cross / len / DEVIATION_UNIT) as i32
    };

    let start = map.index(city).expect("city on map");
    let mut g = vec![i32::MAX; n];
    let mut prev = vec![usize::MAX; n];
    let mut open = BinaryHeap::new();
    g[start] = 0;
    open.push(Reverse((0, start)));
    let mut best: Option<(i32, usize)> = None;
    while let Some(Reverse((cost, i))) = open.pop() {
        if cost > g[i] {
            continue;
        }
        if best.is_some_and(|(total, _)| cost >= total) {
            break;
        }
        let here = map.hex_at(i);
        if i != start && map.tiles[i].is_road() && net[i] >= 0 {
            // A terminal: finish along the existing network. (A road tile of another network
            // is walked over for free below, and the walk links it in.)
            let total = cost + ALONG_ROAD * net[i];
            if best.is_none_or(|(b, bi)| (total, i) < (b, bi)) {
                best = Some((total, i));
            }
            continue;
        }
        for nb in here.neighbors() {
            let Some(j) = map.index(nb) else { continue };
            let terrain = map.tiles[j].terrain;
            let Some(terrain) = (if alpine && terrain == crate::types::Terrain::Mountains {
                Some(crate::data::mountain_cost(false))
            } else {
                terrain.move_cost()
            }) else {
                continue;
            };
            let step = if map.tiles[j].is_road() {
                0
            } else {
                NEW_ROAD * terrain + deviation(nb)
            };
            let next = cost + step;
            if next < g[j] {
                g[j] = next;
                prev[j] = i;
                open.push(Reverse((next, j)));
            }
        }
    }
    let Some((_, mut i)) = best else {
        return false;
    };
    while prev[i] != usize::MAX {
        let p = prev[i];
        link(map, map.hex_at(p), map.hex_at(i));
        i = p;
    }
    true
}

/// Joins every city of `cities` that is not yet on a road to the network rooted at `hub`
/// (marked as road itself), nearest to the hub first. Returns how many it joined.
pub fn connect(map: &mut Map, hub: Hex, cities: &[Hex]) -> usize {
    connect_for(map, hub, cities.iter().map(|&city| (city, false)).collect())
}

fn connect_for(map: &mut Map, hub: Hex, mut pending: Vec<(Hex, bool)>) -> usize {
    if let Some(t) = map.get_mut(hub) {
        t.road |= NODE;
        map.roaded = true;
    }
    pending.sort_by_key(|&(c, _)| (c.distance(hub), c));
    // Keep nearest-first trunk sharing across both kinds of destination. Each
    // new link can change either network, so rebuild lazily on the next query.
    let mut networks = [None, None];
    let mut joined = 0;
    for (city, alpine) in pending {
        let net =
            networks[usize::from(alpine)].get_or_insert_with(|| network_steps(map, hub, alpine));
        // Already on the hub's network (a road laid for an earlier city may pass through it).
        if map.index(city).is_some_and(|i| net[i] >= 0) {
            continue;
        }
        if connect_one(map, hub, city, net, alpine) {
            joined += 1;
            networks = [None, None];
        }
    }
    joined
}

/// Result of checking a contestable road link between two tiles for `player`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoadLinkStatus {
    /// Connected by an unblocked road path (`from` to `to`, inclusive).
    Connected { path: Vec<Hex> },
    /// Connected by road through passable territory, but every road route is interrupted by at-War
    /// military units (or hostile barbarians) standing on these road tiles.
    Blocked { blockers: Vec<Hex> },
    /// No road path exists through allowed territory.
    Disconnected,
}

/// Deterministic contestable road connectivity check (`industry`, #3333): traverses `Tile::road`
/// links through tiles owned by `player`, a teammate, an ally/open-borders/Yam-open empire (never
/// at-War enemy land), or unowned tiles. Any at-War military unit (or hostile barbarian) standing
/// on a road tile interrupts that tile for the turn: if an unblocked alternate road route exists,
/// returns `Connected { path }`; otherwise if a road route exists only through interdicted tiles,
/// returns `Blocked { blockers }` naming the blocking hexes; otherwise returns `Disconnected`.
///
/// Uses true world state; call during turn resolution only. Views and forecasts must use
/// [`connected_unblocked_visible`] so unexplored roads and hidden hostile units never leak.
pub fn connected_unblocked(
    state: &crate::state::GameState,
    player: crate::types::PlayerId,
    from: Hex,
    to: Hex,
) -> RoadLinkStatus {
    connected_unblocked_inner(state, player, from, to, None)
}

/// Fog-of-war-safe variant of [`connected_unblocked`] for `PlayerView` and turn forecasts:
/// traverses only road tiles explored by `player` (`visible`, `explored`, or `tile_memory`) and
/// treats only hostile military units currently visible to `player`'s team (or attack-revealed
/// this turn) as blockers.
pub fn connected_unblocked_visible(
    state: &crate::state::GameState,
    player: crate::types::PlayerId,
    from: Hex,
    to: Hex,
    visible: &crate::bitset::BitSet,
) -> RoadLinkStatus {
    connected_unblocked_inner(state, player, from, to, Some(visible))
}

fn connected_unblocked_inner(
    state: &crate::state::GameState,
    player: crate::types::PlayerId,
    from: Hex,
    to: Hex,
    visible: Option<&crate::bitset::BitSet>,
) -> RoadLinkStatus {
    let map = &state.map;
    if !map.has_roads() || !map.is_road(from) || !map.is_road(to) {
        return RoadLinkStatus::Disconnected;
    }
    let Some(start) = map.index(from) else {
        return RoadLinkStatus::Disconnected;
    };
    let Some(goal) = map.index(to) else {
        return RoadLinkStatus::Disconnected;
    };
    let owner_player = state.player(player);
    let team = owner_player.team;
    let can_cross_mountains = state.can_cross_mountains(player);
    let tile_allowed = |idx: usize| -> bool {
        if let Some(vis) = visible {
            let known = vis.get(idx)
                || owner_player.explored.get(idx)
                || owner_player
                    .tile_memory
                    .get(idx)
                    .and_then(Option::as_ref)
                    .is_some();
            if !known {
                return false;
            }
        }
        let t = &map.tiles[idx];
        road_tile_passable(t.road, Some(t.terrain), can_cross_mountains, t.owner, |o| {
            state.same_team(player, o)
                || (!state.at_war(player, o)
                    && state.passage_allowed(player, crate::types::UnitKind::Settler, Some(o)))
        })
    };
    if !tile_allowed(start) || !tile_allowed(goal) {
        return RoadLinkStatus::Disconnected;
    }

    let n = map.len();
    let mut interdicted = vec![false; n];
    for u in state.units.values() {
        if crate::rules::is_military(u.kind)
            && crate::rules::is_threat(state, player, u.owner)
            && let Some(idx) = map.index(u.pos)
        {
            let seen = match visible {
                None => true,
                Some(vis) => vis.get(idx) || crate::visibility::attack_revealed_to(state, team, u),
            };
            if seen {
                interdicted[idx] = true;
            }
        }
    }

    connected_unblocked_from(
        map.width,
        map.height,
        from,
        to,
        |idx| map.tiles[idx].road,
        tile_allowed,
        |idx| interdicted[idx],
    )
}

/// Pure tile-passability predicate for contestable road links shared by [`connected_unblocked`],
/// [`connected_unblocked_visible`], and client-side corridor forecasts (`crates/client/src/plan.rs`).
#[inline]
pub fn road_tile_passable(
    road_mask: u8,
    terrain: Option<crate::types::Terrain>,
    can_cross_mountains: bool,
    owner: Option<crate::types::PlayerId>,
    owner_allowed: impl FnOnce(crate::types::PlayerId) -> bool,
) -> bool {
    road_mask != 0
        && (terrain != Some(crate::types::Terrain::Mountains) || can_cross_mountains)
        && owner.is_none_or(owner_allowed)
}

/// Pure road-link connectivity & interdiction search shared by [`connected_unblocked`],
/// [`connected_unblocked_visible`], and client-side corridor forecasts (`crates/client/src/plan.rs`).
pub fn connected_unblocked_from(
    width: i32,
    height: i32,
    from: Hex,
    to: Hex,
    road_mask: impl Fn(usize) -> u8,
    tile_allowed: impl Fn(usize) -> bool,
    interdicted: impl Fn(usize) -> bool,
) -> RoadLinkStatus {
    if width <= 0 || height <= 0 {
        return RoadLinkStatus::Disconnected;
    }
    let index_of = |h: Hex| -> Option<usize> {
        let (c, r) = h.to_offset();
        if c < 0 || r < 0 || c >= width || r >= height {
            None
        } else {
            Some((r * width + c) as usize)
        }
    };
    let hex_at = |idx: usize| -> Hex {
        let i = idx as i32;
        Hex::from_offset(i % width, i / width)
    };
    let Some(start) = index_of(from) else {
        return RoadLinkStatus::Disconnected;
    };
    let Some(goal) = index_of(to) else {
        return RoadLinkStatus::Disconnected;
    };
    if !tile_allowed(start) || !tile_allowed(goal) {
        return RoadLinkStatus::Disconnected;
    }
    let n = (width * height) as usize;

    if start == goal {
        return if interdicted(start) {
            RoadLinkStatus::Blocked {
                blockers: vec![from],
            }
        } else {
            RoadLinkStatus::Connected { path: vec![from] }
        };
    }

    // Pass 1: shortest unblocked road path via deterministic BFS over Tile::road links.
    if !interdicted(start) && !interdicted(goal) {
        let mut prev = vec![usize::MAX; n];
        let mut visited = vec![false; n];
        visited[start] = true;
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(cur) = queue.pop_front() {
            if cur == goal {
                let mut path = Vec::new();
                let mut at = goal;
                while at != usize::MAX {
                    path.push(hex_at(at));
                    at = prev[at];
                }
                path.reverse();
                return RoadLinkStatus::Connected { path };
            }
            let h = hex_at(cur);
            let mask = road_mask(cur);
            for (d, nb) in h.neighbors().into_iter().enumerate() {
                if mask & (1 << d) == 0 {
                    continue;
                }
                if let Some(j) = index_of(nb)
                    && !visited[j]
                    && tile_allowed(j)
                    && !interdicted(j)
                {
                    visited[j] = true;
                    prev[j] = cur;
                    queue.push_back(j);
                }
            }
        }
    }

    // Pass 2: minimum-blockers Dijkstra over allowed road tiles to distinguish Blocked vs
    // Disconnected and report the deterministic blocking hexes.
    let mut best = vec![(u32::MAX, u32::MAX); n];
    let mut prev = vec![usize::MAX; n];
    let start_cost = (u32::from(interdicted(start)), 0u32);
    best[start] = start_cost;
    let mut open: BinaryHeap<Reverse<((u32, u32), usize)>> = BinaryHeap::new();
    open.push(Reverse((start_cost, start)));
    while let Some(Reverse((cost, cur))) = open.pop() {
        if cost > best[cur] {
            continue;
        }
        if cur == goal {
            let mut blockers = Vec::new();
            let mut at = goal;
            while at != usize::MAX {
                if interdicted(at) {
                    blockers.push(hex_at(at));
                }
                at = prev[at];
            }
            blockers.sort();
            blockers.dedup();
            return RoadLinkStatus::Blocked { blockers };
        }
        let h = hex_at(cur);
        let mask = road_mask(cur);
        for (d, nb) in h.neighbors().into_iter().enumerate() {
            if mask & (1 << d) == 0 {
                continue;
            }
            if let Some(j) = index_of(nb)
                && tile_allowed(j)
            {
                let next = (cost.0 + u32::from(interdicted(j)), cost.1 + 1);
                if next < best[j] {
                    best[j] = next;
                    prev[j] = cur;
                    open.push(Reverse((next, j)));
                }
            }
        }
    }

    RoadLinkStatus::Disconnected
}

/// Every standing Roadworks city links itself to every city within `ROADWORKS_RANGE` hexes, any
/// empire's, that its road network does not reach yet. Run every turn, so a city founded or
/// captured later within range is linked automatically. Roads outlive their Roadworks.
pub fn extend_roadworks(state: &mut crate::state::GameState) {
    let works: Vec<_> = state
        .cities
        .values()
        .filter(|c| {
            crate::data::has_building(&c.buildings, crate::types::BuildingKind::Roadworks)
                && crate::provinces::road_hub_active(state, c)
        })
        .map(|c| {
            let owner = state.player(c.owner);
            let has_railways = owner.techs.contains(&crate::types::TechId::Railways);
            (
                c.pos,
                c.owner,
                crate::data::roadworks_range_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    owner.faction,
                    has_railways,
                ),
            )
        })
        .collect();
    if works.is_empty() {
        return;
    }
    for (hub, owner, range) in works {
        let alpine = state.can_cross_mountains(owner);
        let near = state
            .cities
            .values()
            .filter(|c| c.pos != hub && c.pos.distance(hub) <= range)
            .map(|c| (c.pos, alpine && c.owner == owner))
            .collect();
        connect_for(&mut state.map, hub, near);
    }
}

/// Every turn, while a Yam Relay Station stands: the first one's completion lays the roads (rooted at
/// its city, announced with `Event::RoadsLaid`), and any city without a road (founded since, or
/// the city of a later Station) is joined to the network. With no Station standing nothing is laid, and
/// nothing is ever removed.
pub fn extend(state: &mut crate::state::GameState, events: &mut Vec<crate::events::Event>) {
    let Some((owner, city, pos)) = state
        .players
        .iter()
        .filter_map(|p| crate::goals::hall_city(state, p.id).map(|c| (p.id, c.id, c.pos)))
        .next()
    else {
        return;
    };
    let first = state.map.road_hub.is_none();
    let hub = state.map.road_hub.unwrap_or(pos);
    let cities: Vec<Hex> = state.cities.values().map(|c| c.pos).collect();
    if !first && state.map.roaded {
        let net = network_steps(&state.map, hub, false);
        if cities
            .iter()
            .all(|&c| state.map.index(c).is_some_and(|i| net[i] >= 0))
        {
            return;
        }
    }
    state.map.road_hub = Some(hub);
    let linked = connect(&mut state.map, hub, &cities);
    if first {
        events.push(crate::events::Event::RoadsLaid {
            owner,
            city,
            at: pos,
            linked: linked as u32,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Terrain;

    fn road_tiles(map: &Map) -> Vec<Hex> {
        map.hexes().filter(|&h| map.is_road(h)).collect()
    }

    #[test]
    fn two_cities_get_one_straight_road() {
        let mut map = Map::new(30, 12, Terrain::Grassland);
        let hub = Hex::from_offset(3, 6);
        let far = Hex::from_offset(25, 6);
        assert_eq!(connect(&mut map, hub, &[hub, far]), 1);
        // A road along a row: exactly the 23 tiles, hub to far, no wobble.
        let tiles = road_tiles(&map);
        assert_eq!(tiles.len(), 23);
        assert!(tiles.iter().all(|h| h.to_offset().1 == 6));
        assert!(map.has_roads());
    }

    #[test]
    fn diagonal_road_is_a_straight_hex_line() {
        let mut map = Map::new(40, 40, Terrain::Grassland);
        let hub = Hex::from_offset(5, 5);
        let far = Hex::from_offset(30, 25);
        connect(&mut map, hub, &[far]);
        let tiles = road_tiles(&map);
        // A shortest path (no step wasted).
        assert_eq!(tiles.len() as i32, hub.distance(far) + 1);
        // Within a tile of the straight line between the two centres.
        let (ax, ay) = plane(hub);
        let (bx, by) = plane(far);
        let len = (((bx - ax).pow(2) + (by - ay).pow(2)) as u64).isqrt() as i64;
        for h in tiles {
            let (x, y) = plane(h);
            let d = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)).abs() / len;
            assert!(d < 3464, "{h:?} is {d} off the line");
        }
    }

    #[test]
    fn roads_go_around_mountains_and_water() {
        let mut map = Map::new(30, 20, Terrain::Grassland);
        for r in 2..18 {
            let h = Hex::from_offset(15, r);
            map.get_mut(h).unwrap().terrain = if r % 2 == 0 {
                Terrain::Mountains
            } else {
                Terrain::Ocean
            };
        }
        let hub = Hex::from_offset(3, 10);
        let far = Hex::from_offset(27, 10);
        assert_eq!(connect(&mut map, hub, &[far]), 1);
        for h in road_tiles(&map) {
            assert!(map.get(h).unwrap().terrain.move_cost().is_some());
        }
    }

    #[test]
    fn a_pass_is_used_instead_of_a_detour() {
        // A ridge of Mountains with one Hills gap.
        let mut map = Map::new(30, 21, Terrain::Grassland);
        for r in 0..21 {
            let h = Hex::from_offset(15, r);
            map.get_mut(h).unwrap().terrain = if r == 10 {
                Terrain::Hills
            } else {
                Terrain::Mountains
            };
        }
        let hub = Hex::from_offset(3, 10);
        let far = Hex::from_offset(27, 10);
        connect(&mut map, hub, &[far]);
        assert!(map.is_road(Hex::from_offset(15, 10)));
    }

    #[test]
    fn later_cities_join_a_trunk_instead_of_a_parallel_road() {
        let mut map = Map::new(40, 14, Terrain::Grassland);
        let hub = Hex::from_offset(2, 7);
        let first = Hex::from_offset(30, 7);
        let near = Hex::from_offset(31, 8);
        connect(&mut map, hub, &[first]);
        let before = road_tiles(&map).len();
        assert_eq!(connect(&mut map, hub, &[near]), 1);
        assert!(road_tiles(&map).len() <= before + 2, "a short spur only");
    }

    #[test]
    fn layout_is_deterministic_and_idempotent() {
        let make = || {
            let mut map = Map::new(36, 24, Terrain::Grassland);
            for (c, r) in [(10, 5), (11, 6), (20, 14), (21, 14)] {
                map.get_mut(Hex::from_offset(c, r)).unwrap().terrain = Terrain::Hills;
            }
            let cities: Vec<_> = [(4, 4), (30, 5), (31, 20), (6, 21), (18, 12)]
                .iter()
                .map(|&(c, r)| Hex::from_offset(c, r))
                .collect();
            connect(&mut map, cities[4], &cities);
            (map, cities)
        };
        let (a, cities) = make();
        let (mut b, _) = make();
        assert_eq!(a.tiles, b.tiles);
        let before = b.tiles.clone();
        assert_eq!(connect(&mut b, cities[4], &cities), 0);
        assert_eq!(b.tiles, before);
        for c in &cities {
            assert!(a.is_road(*c));
        }
    }

    #[test]
    fn an_unreachable_city_is_left_alone() {
        let mut map = Map::new(20, 10, Terrain::Grassland);
        for r in 0..10 {
            map.get_mut(Hex::from_offset(10, r)).unwrap().terrain = Terrain::Ocean;
        }
        let hub = Hex::from_offset(3, 5);
        let island = Hex::from_offset(15, 5);
        assert_eq!(connect(&mut map, hub, &[island]), 0);
        assert!(!map.is_road(island));
    }
}

#[cfg(test)]
#[path = "roads_tests.rs"]
mod state_tests;
