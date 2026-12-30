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
use crate::state::{GameState, Map};
use crate::types::{BuildingKind, CityId, PlayerId, ProductionItem};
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

/// A domestic route may cross unclaimed land and permanent teammates, even
/// when an alliance or Open Borders would also allow a foreign shortcut.
#[derive(Clone, Copy, Default)]
struct RoadAccess<'a> {
    alpine: bool,
    team: Option<&'a [PlayerId]>,
}

impl RoadAccess<'_> {
    fn allows(self, tile: &crate::state::Tile) -> bool {
        self.team
            .is_none_or(|team| tile.owner.is_none_or(|p| team.contains(&p)))
    }
}

/// Steps along the existing network from every road tile to `hub` (BFS over links); -1 where
/// a road tile is not joined to it.
fn network_steps(map: &Map, hub: Hex, access: RoadAccess<'_>) -> Vec<i32> {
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
                && access.allows(&map.tiles[i])
                && (access.alpine || map.tiles[i].terrain != crate::types::Terrain::Mountains)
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
    network_steps(map, hub, RoadAccess::default())
}

/// Lays the road from `city` to the network rooted at `hub`: the cheapest new road plus network
/// trip (see the module doc). Returns false when no road tile is reachable over land.
fn connect_one(map: &mut Map, hub: Hex, city: Hex, net: &[i32], access: RoadAccess<'_>) -> bool {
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
            if !access.allows(&map.tiles[j]) {
                continue;
            }
            let terrain = map.tiles[j].terrain;
            let Some(terrain) = (if access.alpine && terrain == crate::types::Terrain::Mountains {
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
    connect_for(
        map,
        hub,
        cities.iter().map(|&city| (city, false)).collect(),
        None,
    )
}

struct Roadworks {
    team: Vec<PlayerId>,
    alpine: bool,
    new: bool,
}

fn connect_for(
    map: &mut Map,
    hub: Hex,
    mut pending: Vec<(Hex, bool)>,
    works: Option<Roadworks>,
) -> usize {
    if let Some(t) = map.get_mut(hub) {
        t.road |= NODE;
        map.roaded = true;
    }
    pending.sort_by_key(|&(c, _)| (c.distance(hub), c));
    // Cache ordinary, Alpine and team-only reachability for this hub. A new
    // link can join several networks, so invalidate all three together.
    let mut networks = [None, None];
    let mut team_network = None;
    let mut joined = 0;
    for (city, own) in pending {
        let Some(i) = map.index(city) else { continue };
        let domestic = works.as_ref().filter(|_| own);
        let alpine = domestic.is_some_and(|w| w.alpine);
        let ordinary = RoadAccess { alpine, team: None };
        let net =
            networks[usize::from(alpine)].get_or_insert_with(|| network_steps(map, hub, ordinary));
        let linked = net[i] >= 0;
        // Only a new building can bypass a physically connected route. Later
        // changes of territory or passage never lay a second road.
        if linked && !domestic.is_some_and(|w| w.new) {
            continue;
        }
        let added = if let Some(w) = domestic {
            let safe = RoadAccess {
                alpine,
                team: Some(&w.team),
            };
            let safe_net = team_network.get_or_insert_with(|| network_steps(map, hub, safe));
            if safe_net[i] >= 0 {
                continue;
            }
            connect_one(map, hub, city, safe_net, safe)
        } else {
            false
        };
        if added || (!linked && connect_one(map, hub, city, net, ordinary)) {
            joined += 1;
            networks = [None, None];
            team_network = None;
        }
    }
    joined
}

/// Reuse one sight calculation across a network forecast. Resolution uses true state.
type NetworkLabels = std::rc::Rc<[Option<usize>]>;
type NetworkCache = std::cell::RefCell<Vec<(crate::bitset::BitSet, NetworkLabels)>>;

#[derive(Default)]
pub(crate) struct CommercialSight {
    viewer: Option<(PlayerId, crate::bitset::BitSet)>,
    /// Memoizes `commercial_components_from` by exact `closed` bitset within one snapshot.
    cache: NetworkCache,
}

impl CommercialSight {
    pub(crate) fn new(state: &GameState, viewer: Option<PlayerId>) -> Self {
        Self {
            viewer: viewer.filter(|_| state.map.has_roads()).map(|p| {
                let seen = crate::deal_start::DealStart::of(state, Some(p)).map(|s| s.seen());
                let now = || crate::visibility::visible_tiles(state, state.team_of(p));
                (p, seen.cloned().unwrap_or_else(now))
            }),
            cache: std::cell::RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn with_visible(
        state: &GameState,
        viewer: PlayerId,
        visible: crate::bitset::BitSet,
    ) -> Self {
        let seen = crate::deal_start::DealStart::of(state, Some(viewer)).map(|s| s.seen());
        let visible = seen.cloned().unwrap_or(visible);
        Self {
            viewer: state.map.has_roads().then_some((viewer, visible)),
            cache: std::cell::RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn visible_mask(&self) -> Option<&crate::bitset::BitSet> {
        self.viewer.as_ref().map(|(_, v)| v)
    }

    /// Commercial roads carry goods across peaceful borders without granting military passage.
    /// Each usable tile gets the lowest map index of its linked component. A single traversal
    /// serves every city pair in a food network. As in TileView, explored roads and their
    /// current owners are public under fog. Hidden military units are not.
    pub(crate) fn components(
        &self,
        state: &GameState,
        a: PlayerId,
        b: PlayerId,
    ) -> std::rc::Rc<[Option<usize>]> {
        self.networks(state, Some((a, b)))
    }

    /// Roads remain physically linked while a war or a raider suspends deliveries.
    pub(crate) fn physical_components(&self, state: &GameState) -> std::rc::Rc<[Option<usize>]> {
        self.networks(state, None)
    }

    fn networks(
        &self,
        state: &GameState,
        parties: Option<(PlayerId, PlayerId)>,
    ) -> std::rc::Rc<[Option<usize>]> {
        let map = &state.map;
        if !map.has_roads() || parties.is_some_and(|(a, b)| state.at_war(a, b)) {
            return std::rc::Rc::from(vec![None; map.len()]);
        }
        let sight = self.viewer.as_ref().map(|(p, v)| (state.player(*p), v));
        let mut closed = crate::bitset::BitSet::new(map.len());
        if let Some((a, b)) = parties {
            for u in state.units.values() {
                if crate::rules::is_military(u.kind)
                    && let Some(i) = map.index(u.pos)
                    && map.tiles[i].is_road()
                    && (crate::rules::is_threat(state, a, u.owner)
                        || crate::rules::is_threat(state, b, u.owner))
                    && sight.as_ref().is_none_or(|(p, visible)| {
                        visible.get(i) || crate::visibility::attack_revealed_to(state, p.team, u)
                    })
                {
                    closed.set(i);
                }
            }
        }
        for (i, tile) in map.tiles.iter().enumerate() {
            if !tile.is_road()
                || tile.owner.is_some_and(|o| {
                    parties.is_some_and(|(a, b)| state.at_war(a, o) || state.at_war(b, o))
                })
                || sight.as_ref().is_some_and(|(p, visible)| {
                    !visible.get(i)
                        && !p.explored.get(i)
                        && p.tile_memory.get(i).is_none_or(Option::is_none)
                })
            {
                closed.set(i);
            }
        }
        if let Some(hit) = self
            .cache
            .borrow()
            .iter()
            .find(|(k, _)| *k == closed)
            .map(|(_, v)| std::rc::Rc::clone(v))
        {
            debug_assert_eq!(
                &*hit,
                &commercial_components_from(
                    map.width,
                    map.height,
                    |i| map.tiles[i].road,
                    |i| closed.get(i),
                )[..],
                "CommercialSight memo hit"
            );
            return hit;
        }
        let components: std::rc::Rc<[Option<usize>]> =
            std::rc::Rc::from(commercial_components_from(
                map.width,
                map.height,
                |i| map.tiles[i].road,
                |i| closed.get(i),
            ));
        self.cache
            .borrow_mut()
            .push((closed, std::rc::Rc::clone(&components)));
        components
    }

    pub(crate) fn endpoint(&self, state: &GameState, c: &crate::state::City, i: usize) -> bool {
        if let Some((p, visible)) = &self.viewer
            && *p != c.owner
        {
            // Even in sight, foreign resistance and disposition are private.
            if visible.get(i) {
                return !c.razing;
            }
            // Razing is remembered until next sight.
            return !state
                .player(*p)
                .tile_memory
                .get(i)
                .and_then(Option::as_ref)
                .and_then(|memory| memory.city.as_ref())
                .is_some_and(|m| m.id == c.id && m.owner == c.owner && m.razing);
        }
        !c.razing && c.resistance == 0 && !crate::provinces::is_unannexed_outpost(state, c)
    }
}

/// Pure connected-component walk over `Tile::road` links on a `width x height` map, assigning
/// each non-closed tile the lowest map index in its linked component. Shared by
/// `CommercialSight::networks` and client-side forecasts (`crates/client/src/plan.rs`).
pub fn commercial_components_from(
    width: i32,
    height: i32,
    road_at: impl Fn(usize) -> u8,
    closed_at: impl Fn(usize) -> bool,
) -> Vec<Option<usize>> {
    let len = (width.max(0) as usize).saturating_mul(height.max(0) as usize);
    let mut components = vec![None; len];
    let mut pending = Vec::new();
    for root in 0..len {
        if closed_at(root) || components[root].is_some() {
            continue;
        }
        components[root] = Some(root);
        pending.push(root);
        while let Some(i) = pending.pop() {
            let mask = road_at(i);
            let h = Hex::from_offset((i as i32) % width, (i as i32) / width);
            for (d, tile) in h.neighbors().into_iter().enumerate() {
                if mask & (1 << d) == 0 {
                    continue;
                }
                let (col, row) = tile.to_offset();
                if col < 0 || col >= width || row < 0 || row >= height {
                    continue;
                }
                let j = (row * width + col) as usize;
                if !closed_at(j) && components[j].is_none() {
                    components[j] = Some(root);
                    pending.push(j);
                }
            }
        }
    }
    components
}

/// Whether roads join `city` to another working city of its empire. The roads alone count, as in
/// `CommercialSight::physical_components`: War, borders and raiders don't break the link.
pub fn joined_to_own_city(state: &GameState, city: &crate::state::City) -> bool {
    let map = &state.map;
    if !map.is_road(city.pos) {
        return false;
    }
    let active = |c: &crate::state::City| {
        !c.razing && c.resistance == 0 && !crate::provinces::is_unannexed_outpost(state, c)
    };
    let goals: Vec<Hex> = state
        .cities_of(city.owner)
        .filter(|c| c.id != city.id && map.is_road(c.pos) && active(c))
        .map(|c| c.pos)
        .collect();
    if goals.is_empty() || !active(city) {
        return false;
    }
    let mut seen = crate::bitset::BitSet::new(map.len());
    let mut pending = std::collections::VecDeque::from([city.pos]);
    seen.set(map.index(city.pos).expect("a city stands on the map"));
    while let Some(h) = pending.pop_front() {
        let road = map.get(h).map_or(0, |t| t.road);
        for (d, next) in h.neighbors().into_iter().enumerate() {
            if road & (1 << d) == 0 {
                continue;
            }
            if goals.contains(&next) {
                return true;
            }
            if let Some(i) = map.index(next)
                && !seen.get(i)
            {
                seen.set(i);
                pending.push_back(next);
            }
        }
    }
    false
}

/// Gold and strategic goods can use any active city at either end.
pub fn commercial_connected(state: &GameState, a: PlayerId, b: PlayerId) -> bool {
    commercial_connected_inner(state, a, b, None)
}

/// As [`commercial_connected`] for a viewer's forecast.
pub fn commercial_connected_visible(
    state: &GameState,
    a: PlayerId,
    b: PlayerId,
    viewer: PlayerId,
) -> bool {
    commercial_connected_inner(state, a, b, Some(viewer))
}

pub(crate) fn commercial_connected_inner(
    state: &GameState,
    a: PlayerId,
    b: PlayerId,
    viewer: Option<PlayerId>,
) -> bool {
    commercial_connected_with_sight(state, a, b, &CommercialSight::new(state, viewer))
}

pub(crate) fn commercial_connected_with_visible(
    state: &GameState,
    a: PlayerId,
    b: PlayerId,
    viewer: PlayerId,
    visible: &crate::bitset::BitSet,
) -> bool {
    commercial_connected_with_sight(
        state,
        a,
        b,
        &CommercialSight::with_visible(state, viewer, visible.clone()),
    )
}

pub(crate) fn commercial_connected_with_sight(
    state: &GameState,
    a: PlayerId,
    b: PlayerId,
    sight: &CommercialSight,
) -> bool {
    if !state.map.has_roads()
        || !state.player(a).alive
        || !state.player(b).alive
        || state.at_war(a, b)
    {
        return false;
    }
    let groups = sight.components(state, a, b);
    let component = |c: &crate::state::City| {
        let i = state.map.index(c.pos)?;
        groups[i].filter(|_| sight.endpoint(state, c, i))
    };
    let starts: Vec<_> = state.cities_of(a).filter_map(component).collect();
    state
        .cities_of(b)
        .filter_map(component)
        .any(|g| starts.contains(&g))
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

/// Extend standing hubs without granting a construction bypass.
pub fn extend_roadworks(state: &mut GameState) {
    extend_roadworks_after_production(state, &[]);
}

/// Production and Gold purchases both emit ProductionCompleted. Check the
/// builder too, since a purchased building can change hands before this phase.
pub(crate) fn extend_roadworks_after_production(
    state: &mut GameState,
    events: &[crate::events::Event],
) {
    let built: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            crate::events::Event::ProductionCompleted {
                city,
                owner,
                item:
                    ProductionItem::Building {
                        building: BuildingKind::Roadworks,
                    },
            } => Some((*city, *owner)),
            _ => None,
        })
        .collect();
    let works: Vec<_> = state
        .cities
        .values()
        .filter(|c| crate::data::has_building(&c.buildings, BuildingKind::Roadworks))
        .map(|c| (c.id, built.contains(&(c.id, c.owner))))
        .collect();
    for (id, new) in works {
        extend_from(state, id, new);
    }
}

pub(crate) fn extend_from(state: &mut GameState, id: CityId, new: bool) {
    let city = &state.cities[&id];
    if !crate::provinces::road_hub_active(state, city) {
        return;
    }
    let hub = city.pos;
    let owner = state.player(city.owner);
    let range = crate::data::roadworks_range_rules(
        state.setup.rule_experiments.faction_rules_off,
        owner.faction,
        owner.techs.contains(&crate::types::TechId::Railways),
    );
    let works = Roadworks {
        team: state.team_members(owner.team),
        alpine: state.can_cross_mountains(owner.id),
        new,
    };
    let near = state
        .cities
        .values()
        .filter(|c| c.pos != hub && c.pos.distance(hub) <= range)
        .map(|c| (c.pos, c.owner == owner.id))
        .collect();
    connect_for(&mut state.map, hub, near, Some(works));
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
        let net = network_steps(&state.map, hub, RoadAccess::default());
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

    use crate::diplomacy::{ActiveGptDeal, ActiveResourceDeal, RelationState};
    use crate::resources::Resource;
    use crate::rules::cities::tests::{P0, P1, P2, at, found, test_game};
    use crate::types::{Faction, PlayerId, TechId, UnitKind};

    fn trade_world() -> GameState {
        let mut state = test_game(&[
            (Faction::Athens, 0),
            (Faction::Rome, 1),
            (Faction::India, 2),
        ]);
        state.setup.deals = true;
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::Peace;
        }
        found(&mut state, P0, at(3, 6));
        found(&mut state, P1, at(15, 6));
        found(&mut state, P2, at(9, 16));
        state
    }

    fn transit_war(state: &mut GameState) {
        let a = state.team_of(P1);
        let b = state.team_of(P2);
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            if (r.a, r.b) == (a, b) || (r.a, r.b) == (b, a) {
                r.state = RelationState::War;
            }
        }
    }

    fn add_iron_sale(s: &mut GameState) {
        s.player_mut(P1).gold = 20;
        s.map.get_mut(at(3, 6)).unwrap().resource = Some(Resource::Iron);
        for p in [P0, P1] {
            s.player_mut(p)
                .techs
                .extend([TechId::BronzeWorking, TechId::IronWorking]);
        }
        let d = s.diplomacy.as_mut().unwrap();
        d.resource_deals.push(ActiveResourceDeal {
            from: P0,
            to: P1,
            resource: Resource::Iron,
            amount: 1,
            turns_left: 10,
        });
        d.gpt_deals.push(ActiveGptDeal {
            from: P1,
            to: P0,
            gold_per_turn: 4,
            turns_left: 10,
        });
    }

    #[test]
    fn a_hidden_blocker_shows_in_the_buyers_own_deal_and_nowhere_else() {
        let mut s = trade_world();
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        transit_war(&mut s);
        add_iron_sale(&mut s);
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
        }
        let before = crate::player_view(&s, P1);
        assert_eq!(
            before.diplomacy.effective_resource_transfers,
            vec![(P0, Resource::Iron, 1)]
        );
        crate::game::spawn_unit(&mut s, P2, UnitKind::Spearman, at(9, 6));
        let fog = crate::player_view(&s, P1);
        // The buyer is told that the goods don't arrive and that the Gold stays (user, 2026-12-28).
        assert!(fog.diplomacy.effective_resource_transfers.is_empty());
        assert_eq!(fog.diplomacy.blocked_partners, vec![P0]);
        assert_eq!(
            fog.economy.gold_per_turn,
            crate::economy::player_income(&s, P1).gold
        );
        let iron = fog
            .supply
            .iter()
            .find(|v| v.resource == Resource::Iron)
            .unwrap();
        assert_eq!(iron.supplied.total, 0);
        assert_eq!(
            iron.undelivered,
            vec![crate::resources::UndeliveredImport {
                from: P0,
                amount: 1,
                road_blocked: true
            }]
        );
        // Never what blocks the road, whose it is or where: the map, the units and the routes open
        // to new deals read as before.
        assert_eq!(fog.units, before.units);
        assert_eq!(fog.tiles, before.tiles);
        assert_eq!(
            fog.diplomacy.commercial_partners,
            before.diplomacy.commercial_partners
        );
        assert_eq!(crate::economy::effective_gpt_transfers(&s, |_| 20), vec![0]);
        assert!(crate::resources::effective_resource_transfers(&s).is_empty());
        crate::game::spawn_unit(&mut s, P1, UnitKind::Scout, at(10, 6));
        let seen = crate::player_view(&s, P1);
        assert!(seen.diplomacy.effective_resource_transfers.is_empty());
        assert_eq!(
            seen.economy.gold_per_turn,
            crate::economy::player_income(&s, P1).gold
        );
        assert_eq!(
            seen.supply
                .iter()
                .find(|s| s.resource == Resource::Iron)
                .unwrap()
                .supplied
                .total,
            0
        );
    }

    fn assert_hidden_cutoff(state: &mut GameState, orders: &[crate::Order]) {
        use crate::rules::{resolve_turn, validate_orders};
        for i in 0..state.map.len() {
            state.player_mut(P1).explored.set(i);
        }
        state.player_mut(P1).gold = 10_000;
        for order in orders {
            let errors = validate_orders(state, P1, std::slice::from_ref(order));
            assert!(errors.is_empty(), "open {order:?}: {errors:?}");
        }
        crate::game::spawn_unit(state, P2, UnitKind::Spearman, at(9, 6));
        for order in orders {
            // Planning refuses what resolution would, and says the goods aren't arriving.
            let errors = validate_orders(state, P1, std::slice::from_ref(order));
            assert!(
                errors.iter().any(|e| e
                    .message
                    .contains("from Athens isn't arriving because the road is blocked")),
                "fog {order:?}: {errors:?}"
            );
            let (_, events) = resolve_turn(
                state,
                &std::collections::BTreeMap::from([(P1, vec![order.clone()])]),
            );
            assert!(
                events
                    .iter()
                    .any(|event| matches!(event, crate::events::Event::OrderFailed { .. })),
                "actual {order:?}: {events:?}"
            );
        }
        crate::game::spawn_unit(state, P1, UnitKind::Scout, at(10, 6));
        for order in orders {
            assert!(
                !validate_orders(state, P1, std::slice::from_ref(order)).is_empty(),
                "visible {order:?}"
            );
        }
    }

    #[test]
    fn planning_iron_orders_knows_the_deal_is_cut() {
        use crate::{Order, ProductionItem};
        let mut s = trade_world();
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        transit_war(&mut s);
        add_iron_sale(&mut s);
        s.player_mut(P1).techs.insert(TechId::Mathematics);
        let city = s.city_at(at(15, 6)).unwrap().id;
        let unit = crate::game::spawn_unit(&mut s, P1, UnitKind::Spearman, at(15, 6));
        let item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        assert_hidden_cutoff(
            &mut s,
            &[
                Order::SetProduction { city, item },
                Order::SetProductionQueue {
                    city,
                    queue: vec![item],
                },
                Order::BuyItem { city, item },
                Order::UpgradeUnit { unit },
                Order::UpgradeSiege { unit },
            ],
        );
    }

    /// `trade_world` with a fourth empire at War with P2, and P0's Iron (3) promised to P2 first and
    /// P1 second. P1 knows every road. Returns a road tile only the P0-P2 route uses.
    fn competing_sales() -> (GameState, Hex) {
        let mut s = test_game(&[
            (Faction::Athens, 0),
            (Faction::Rome, 1),
            (Faction::India, 2),
            (Faction::Germany, 3),
        ]);
        s.setup.deals = true;
        let (t2, t3) = (s.team_of(P2), s.team_of(PlayerId(3)));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            let war = (r.a, r.b) == (t2, t3) || (r.a, r.b) == (t3, t2);
            r.state = if war {
                RelationState::War
            } else {
                RelationState::Peace
            };
        }
        found(&mut s, P0, at(3, 6));
        found(&mut s, P1, at(15, 6));
        found(&mut s, P2, at(3, 16));
        found(&mut s, PlayerId(3), at(15, 16));
        connect(&mut s.map, at(3, 6), &[at(3, 16)]);
        let own_route: Vec<Hex> = (0..s.map.len())
            .filter(|&i| s.map.tiles[i].is_road())
            .map(|i| s.map.hex_at(i))
            .collect();
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        s.map.get_mut(at(3, 6)).unwrap().resource = Some(Resource::Iron);
        for p in [P0, P1, P2, PlayerId(3)] {
            s.player_mut(p)
                .techs
                .extend([TechId::BronzeWorking, TechId::IronWorking]);
        }
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
        }
        let d = s.diplomacy.as_mut().unwrap();
        for to in [P2, P1] {
            d.resource_deals.push(ActiveResourceDeal {
                from: P0,
                to,
                resource: Resource::Iron,
                amount: 2,
                turns_left: 10,
            });
        }
        let mid = own_route
            .into_iter()
            .max_by_key(|h| h.distance(at(3, 6)).min(h.distance(at(3, 16))))
            .unwrap();
        (s, mid)
    }

    /// What `p`'s view says of its own Iron import, and what settlement delivers.
    fn iron_import(s: &GameState, p: PlayerId) -> (i32, i32, i32) {
        let v = crate::player_view(s, p);
        let iron = v
            .supply
            .iter()
            .find(|x| x.resource == Resource::Iron)
            .unwrap();
        let missing = iron.undelivered.iter().map(|u| u.amount).sum();
        let settled = crate::resources::effective_resource_transfers(s)
            .into_iter()
            .filter(|t| t.1 == p)
            .map(|t| t.3)
            .sum();
        (iron.supplied.total, missing, settled)
    }

    #[test]
    fn a_buyers_forecast_counts_the_sellers_other_sales_as_settlement_does() {
        let p3 = PlayerId(3);
        let (mut s, mid) = competing_sales();
        // P2 is served first and leaves P1 one of its two.
        assert_eq!(iron_import(&s, P1), (1, 1, 1));
        // Out of P1's sight, P3 cuts P2's road: P1 now gets both, and is not told why.
        crate::game::spawn_unit(&mut s, p3, UnitKind::Spearman, mid);
        assert_eq!(iron_import(&s, P1), (2, 0, 2));
        let v = crate::player_view(&s, P1);
        assert!(v.diplomacy.blocked_partners.is_empty());
        assert!(v.diplomacy.resource_deals.iter().all(|d| d.to != P2));
        // The other way: P2's road is open but P1 has never seen it. P1 is not promised too much.
        let (mut s, _) = competing_sales();
        let tiles = s.map.len();
        s.player_mut(P1).explored = crate::bitset::BitSet::new(tiles);
        crate::visibility::update_explored(&mut s);
        assert_eq!(iron_import(&s, P1), (1, 1, 1));
    }

    #[test]
    fn a_hidden_cut_shows_to_no_one_outside_the_deal() {
        let p3 = PlayerId(3);
        for teammate in [false, true] {
            let (mut s, mid) = competing_sales();
            // The watcher knows the roads but is no party: P1 as an outsider or as P2's teammate.
            s.diplomacy.as_mut().unwrap().resource_deals.pop();
            if teammate {
                s.players[P1.0 as usize].team = s.team_of(P2);
            }
            let before = crate::resources::effective_resource_transfers_visible(&s, P1);
            assert_eq!(before.len(), 1);
            let mid = (0..s.map.len())
                .map(|i| s.map.hex_at(i))
                .filter(|&h| s.map.is_road(h) && h.distance(mid) <= 1)
                .find(|&h| {
                    let seen = crate::visibility::visible_tiles(&s, s.team_of(P1));
                    !seen.get(s.map.index(h).unwrap())
                })
                .expect("a road tile out of sight");
            crate::game::spawn_unit(&mut s, p3, UnitKind::Spearman, mid);
            assert!(crate::resources::effective_resource_transfers(&s).is_empty());
            assert_eq!(
                crate::resources::effective_resource_transfers_visible(&s, P1),
                before,
                "teammate {teammate}"
            );
            let v = crate::player_view(&s, P1);
            assert!(v.diplomacy.blocked_partners.is_empty());
            assert!(v.supply.iter().all(|x| x.undelivered.is_empty()));
        }
    }

    #[test]
    fn a_payer_short_of_gold_pays_the_forecast_amount() {
        let (mut s, mid) = competing_sales();
        s.diplomacy.as_mut().unwrap().resource_deals.clear();
        let own = |s: &GameState| crate::player_view(s, P1).economy.gold_per_turn.total;
        let without = own(&s);
        s.player_mut(P0).gold = 4 - crate::economy::player_income(&s, P0).gold.total;
        for to in [P2, P1] {
            s.diplomacy.as_mut().unwrap().gpt_deals.push(ActiveGptDeal {
                from: P0,
                to,
                gold_per_turn: 4,
                turns_left: 10,
            });
        }
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        // An offer is checked by the known roads: it can't promise the Gold of a payment that comes
        // only because another customer's is stopped (review of #3705).
        let to = s.team_of(P2);
        let offered = |s: &GameState| {
            let v = crate::player_view(s, P1);
            assert!(v.diplomacy.commercial_partners.contains(&P2));
            let most = v.economy.gold_per_turn.total;
            let most = most.min(v.diplomacy.offer_gpt_cap.unwrap_or(i32::MAX));
            let offer = |gold_per_turn| {
                let order = crate::Order::ProposeTreaty {
                    to,
                    kind: crate::diplomacy::TreatyKind::Trade,
                    gold: 0,
                    gold_per_turn,
                    food_per_turn: 0,
                    resources: Vec::new(),
                };
                crate::rules::validate_orders(s, P1, &[order])
            };
            assert!(offer(most).is_empty(), "{:?}", offer(most));
            assert!(!offer(most + 1).is_empty());
            most
        };
        assert_eq!(own(&s), without);
        assert_eq!(offered(&s), without);
        crate::game::spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, mid);
        assert_eq!(own(&s), without + 4);
        assert_eq!(own(&s), crate::economy::player_income(&s, P1).gold.total);
        assert_eq!(offered(&s), without);
    }

    /// Whether a partner's city runs a project is its own affair: the view of an empire it pays
    /// is the same with one and without (review of #3705).
    #[test]
    fn a_gold_deal_does_not_tell_on_the_payers_project() {
        use crate::types::IndustryProject;
        let mut s = trade_world();
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        let techs = TechId::ALL
            .into_iter()
            .filter(|t| *t != TechId::FusionPower);
        s.player_mut(P0).techs.extend(techs);
        s.player_mut(P0).gold = 100;
        s.diplomacy.as_mut().unwrap().gpt_deals.push(ActiveGptDeal {
            from: P0,
            to: P1,
            gold_per_turn: 1,
            turns_left: 10,
        });
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
        }
        let view = |s: &GameState| serde_json::to_value(crate::player_view(s, P1)).unwrap();
        let before = view(&s);
        let id = s.city_at(at(3, 6)).unwrap().id;
        for project in [IndustryProject::Science, IndustryProject::Gold] {
            s.cities.get_mut(&id).unwrap().producing =
                Some(crate::ProductionItem::Project { project });
            let now = view(&s);
            for (key, was) in before.as_object().unwrap() {
                // Everyone sees each empire's economy score, which counts a Gold project.
                if project == IndustryProject::Gold && key == "players" {
                    continue;
                }
                assert_eq!(&now[key], was, "{project:?}: {key}");
            }
        }
    }

    #[test]
    fn a_hidden_cut_does_not_free_promised_gold() {
        let (mut s, mid) = competing_sales();
        let d = s.diplomacy.as_mut().unwrap();
        d.resource_deals.clear();
        d.gpt_deals.push(ActiveGptDeal {
            from: P0,
            to: P2,
            gold_per_turn: 2,
            turns_left: 10,
        });
        // Income to promise from.
        d.gpt_deals.push(ActiveGptDeal {
            from: P1,
            to: P0,
            gold_per_turn: 20,
            turns_left: 10,
        });
        s.player_mut(P0).gold = 100;
        s.player_mut(P1).gold = 100;
        for i in 0..s.map.len() {
            s.player_mut(P0).explored.set(i);
        }
        let capacity = crate::diplomacy::available_gpt(&s, P0);
        assert!(capacity > 0);
        crate::game::spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, mid);
        assert_eq!(crate::diplomacy::available_gpt(&s, P0), capacity);
    }

    /// Two roads that share no tile, one from each of the buyer's cities. Something the buyer can't
    /// see closes one of them to the seller. Whichever it is, trying orders out must read the same.
    #[test]
    fn trying_orders_out_does_not_find_the_blocked_road() {
        use crate::{Order, ProductionItem};
        let far = at(15, 12);
        let build = |closed: Option<Hex>| {
            let mut s = trade_world();
            found(&mut s, P1, far);
            connect(&mut s.map, at(3, 6), &[at(15, 6)]);
            let north: Vec<Hex> = (0..s.map.len())
                .map(|i| s.map.hex_at(i))
                .filter(|&h| s.map.is_road(h))
                .collect();
            // Its own way round, joined only at the seller's city.
            let mut south = vec![at(3, 6)];
            south.extend((7..=12).map(|row| at(3, row)));
            south.extend((4..=15).map(|col| at(col, 12)));
            for pair in south.windows(2) {
                let d = pair[0].neighbors().iter().position(|n| *n == pair[1]);
                let d = d.expect("adjacent");
                s.map.get_mut(pair[0]).unwrap().road |= 1 << d;
                s.map.get_mut(pair[1]).unwrap().road |= 1 << ((d + 3) % 6);
            }
            assert!(south[1..].iter().all(|h| !north.contains(h)));
            s.map.roaded = true;
            for c in s.cities.values_mut().filter(|c| c.owner == P1) {
                c.founder = P0;
                c.original_capital = false;
                c.is_capital = false;
            }
            let (a, b) = (s.team_of(P0), s.team_of(P2));
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                if (r.a, r.b) == (a, b) || (r.a, r.b) == (b, a) {
                    r.state = RelationState::War;
                }
            }
            add_iron_sale(&mut s);
            s.player_mut(P1).gold = 1_000;
            s.player_mut(P1).techs.insert(TechId::Mathematics);
            for i in 0..s.map.len() {
                s.player_mut(P1).explored.set(i);
            }
            // The one Iron is in use, and a tile that can be bought looks out over the north road.
            let home = s.city_at(at(15, 6)).unwrap().id;
            for h in [at(13, 6), at(14, 6)] {
                let t = s.map.get_mut(h).unwrap();
                (t.owner, t.city) = (Some(P1), Some(home));
            }
            crate::game::spawn_unit(&mut s, P1, UnitKind::Phalangite, at(15, 6));
            if let Some(h) = closed {
                assert!(s.map.is_road(h));
                crate::game::spawn_unit(&mut s, P2, UnitKind::Spearman, h);
            }
            s
        };
        let states = [build(None), build(Some(at(11, 6))), build(Some(at(11, 12)))];
        let ids: Vec<_> = states[0].cities_of(P1).map(|c| c.id).collect();
        let item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let raze = |city| Order::Raze { city, razing: true };
        let mut plans = Vec::new();
        for &city in &ids {
            let make = [
                Order::SetProduction { city, item },
                Order::BuyItem { city, item },
            ];
            for order in make {
                plans.push(vec![order.clone()]);
                for &gone in &ids {
                    plans.push(vec![raze(gone), order.clone()]);
                }
                plans.push(vec![raze(ids[0]), raze(ids[1]), order]);
            }
        }
        let read = |s: &GameState| {
            assert_eq!(crate::resources::effective_resource_transfers(s).len(), 1);
            let v = crate::player_view(s, P1);
            let told: Vec<_> = plans.iter().map(|p| validate(s, p)).collect();
            let blocked = v.diplomacy.blocked_partners.clone();
            (v.supply, v.cities, blocked, told)
        };
        fn validate(s: &GameState, plan: &[Order]) -> Vec<String> {
            crate::rules::validate_orders(s, P1, plan)
                .into_iter()
                .map(|e| e.message)
                .collect()
        }
        let open = read(&states[0]);
        assert_eq!(open, read(&states[1]));
        assert_eq!(open, read(&states[2]));
        // Only the build for want of Iron is refused, whichever road carries it.
        let tile = at(12, 6);
        let far_city = s_city(&states[1], far);
        let home = s_city(&states[1], at(15, 6));
        let plan = [
            raze(far_city),
            Order::BuyTile { city: home, tile },
            Order::SetProduction { city: home, item },
        ];
        let told = states.each_ref().map(|s| validate(s, &plan));
        assert_eq!(told[0].len(), 1, "{told:?}");
        assert_eq!(told[0], told[1]);
        assert_eq!(told[0], told[2]);
        fn s_city(s: &GameState, h: Hex) -> crate::types::CityId {
            s.city_at(h).unwrap().id
        }
    }

    /// The buyer last saw the seller's only road city being razed, and it has stopped since: the
    /// goods arrive, and nothing says otherwise (review of #3705).
    #[test]
    fn an_old_sight_of_razing_does_not_stop_a_delivery() {
        use crate::{Order, ProductionItem};
        let mut s = trade_world();
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        found(&mut s, P0, at(3, 15));
        let seller = s.city_at(at(3, 6)).unwrap().id;
        let c = s.cities.get_mut(&seller).unwrap();
        (c.population, c.founder) = (4, P2);
        (c.is_capital, c.original_capital, c.razing) = (false, false, true);
        add_iron_sale(&mut s);
        s.diplomacy
            .as_mut()
            .unwrap()
            .food_deals
            .push(crate::diplomacy::ActiveFoodDeal {
                from: P0,
                to: P1,
                food_per_turn: 1,
                turns_left: 10,
            });
        s.player_mut(P1).techs.insert(TechId::Mathematics);
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
        }
        let scout = crate::game::spawn_unit(&mut s, P1, UnitKind::Scout, at(4, 6));
        crate::visibility::update_explored(&mut s);
        s.units.remove(&scout);
        s.cities.get_mut(&seller).unwrap().razing = false;
        crate::visibility::update_explored(&mut s);
        assert!(commercial_connected(&s, P0, P1));
        assert!(!commercial_connected_visible(&s, P0, P1, P1));
        let food = crate::food::effective_food_transfers(&s);
        assert_eq!(food, vec![(P0, P1, 1)]);

        let v = crate::player_view(&s, P1);
        assert_eq!(
            v.diplomacy.effective_resource_transfers,
            vec![(P0, Resource::Iron, 1)]
        );
        assert_eq!(v.diplomacy.effective_food_transfers, vec![(P0, 1)]);
        assert!(v.diplomacy.blocked_partners.is_empty());
        let iron = v.supply.iter().find(|x| x.resource == Resource::Iron);
        let iron = iron.unwrap();
        assert_eq!(iron.supplied.total, 1);
        assert!(iron.undelivered.is_empty());
        let home = s.city_at(at(15, 6)).unwrap().id;
        let build = |city| Order::SetProduction {
            city,
            item: ProductionItem::Unit {
                unit: UnitKind::Phalangite,
            },
        };
        let told = crate::rules::validate_orders(&s, P1, &[build(home)]);
        assert!(told.is_empty(), "{told:?}");
    }

    /// The seller's near city has a road to the buyer, partly unseen, and nothing to sell. Its rich
    /// city is cut off out of sight. Nothing leaves, and the seller is told so (review of #3705).
    #[test]
    fn a_sale_that_sends_nothing_by_an_unseen_road_shows_nothing() {
        let mut s = trade_world();
        let rich = at(3, 16);
        found(&mut s, P0, rich);
        connect(&mut s.map, at(3, 6), &[at(15, 6), rich]);
        transit_war(&mut s);
        s.player_mut(P0).techs.extend(TechId::ALL);
        let near = s.city_at(at(3, 6)).unwrap().id;
        s.cities.get_mut(&near).unwrap().population = 9;
        let id = s.city_at(rich).unwrap().id;
        let c = s.cities.get_mut(&id).unwrap();
        c.population = 3;
        c.buildings.insert(crate::BuildingKind::Granary);
        for h in rich.neighbors() {
            let t = s.map.get_mut(h).unwrap();
            (t.owner, t.city) = (Some(P0), Some(id));
            t.terrain_improvement = Some(crate::types::ImprovementKind::Farm);
        }
        let unseen = s.map.index(at(9, 6)).unwrap();
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
            if i != unseen {
                s.player_mut(P0).explored.set(i);
            }
        }
        s.diplomacy
            .as_mut()
            .unwrap()
            .food_deals
            .push(crate::diplomacy::ActiveFoodDeal {
                from: P0,
                to: P1,
                food_per_turn: 3,
                turns_left: 10,
            });
        let sent = |s: &GameState| crate::food::effective_food_transfers(s);
        assert_eq!(sent(&s), vec![(P0, P1, 3)]);
        let cut = at(2, 11);
        assert!(s.map.is_road(cut));
        crate::game::spawn_unit(&mut s, P2, UnitKind::Spearman, cut);
        assert!(sent(&s).is_empty());
        let told = |s: &GameState| crate::player_view(s, P0).diplomacy;
        let d = told(&s);
        assert!(d.effective_food_transfers.is_empty());
        assert!(d.blocked_partners.is_empty());
        assert_eq!(d.food_sent_fixed, vec![P1]);
        s.player_mut(P0).explored.set(unseen);
        assert!(told(&s).effective_food_transfers.is_empty());
    }

    /// A deal by a road the viewer hasn't seen arrives, but an offer is checked by the roads it
    /// knows: what it is told it can offer or accept is what the check allows (review of #3705).
    #[test]
    fn an_unseen_road_never_widens_what_can_be_offered() {
        use crate::Order;
        use crate::diplomacy::{PeaceProposal, ProposalId, ResourceTerm, TreatyKind};
        let mut s = trade_world();
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        connect(&mut s.map, at(15, 6), &[at(3, 6), at(9, 16)]);
        add_iron_sale(&mut s);
        s.player_mut(P2)
            .techs
            .extend([TechId::BronzeWorking, TechId::IronWorking]);
        s.map.get_mut(at(16, 6)).unwrap().resource = Some(Resource::Iron);
        s.player_mut(P1).techs.insert(TechId::Mathematics);
        crate::game::spawn_unit(&mut s, P1, UnitKind::Phalangite, at(15, 6));
        let (me, them) = (s.team_of(P1), s.team_of(P2));
        let d = s.diplomacy.as_mut().unwrap();
        (d.gpt_deals[0].from, d.gpt_deals[0].to) = (P0, P1);
        d.gpt_deals[0].gold_per_turn = 20;
        s.player_mut(P0).gold = 100;
        let unseen = s.map.index(at(9, 6)).unwrap();
        for i in (0..s.map.len()).filter(|&i| i != unseen) {
            s.player_mut(P1).explored.set(i);
        }
        let (turn, d) = (s.turn, s.diplomacy.as_mut().unwrap());
        d.proposals.push(PeaceProposal {
            settlement: None,
            explanation: None,
            id: ProposalId(900),
            kind: TreatyKind::Trade,
            from: them,
            to: me,
            proposer: P2,
            created_turn: turn,
            respond_by: turn + 5,
            relation_version: d.relation(them, me).unwrap().version,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![ResourceTerm {
                resource: Resource::Iron,
                amount: -2,
            }],
            consents: vec![them],
            needs: Vec::new(),
            required_teams: Vec::new(),
        });
        let seen = {
            let mut s = s.clone();
            s.player_mut(P1).explored.set(unseen);
            s
        };
        for (s, iron, open) in [(&s, 1, false), (&seen, 2, true)] {
            let v = crate::player_view(s, P1);
            assert_eq!(
                v.diplomacy.effective_resource_transfers,
                vec![(P0, Resource::Iron, 1)]
            );
            assert_eq!(v.diplomacy.spare_supply[&P1][&Resource::Iron], iron);
            let cap = v.diplomacy.offer_gpt_cap.unwrap();
            assert_eq!(cap == v.economy.gold_per_turn.total, open);
            let accept = Order::RespondToProposal {
                proposal: v.diplomacy.proposals[0].id,
                accept: true,
                explanation: None,
            };
            let action = v.diplomacy.actions.iter().find(|a| a.order == accept);
            let refused = action.unwrap().blocked_reason.is_some();
            let told = crate::rules::validate_orders(s, P1, &[accept]);
            assert_eq!((refused, told.is_empty()), (!open, open), "{told:?}");
        }

        // The forecasts that can be asked for alone say what the whole view says, cut or not.
        let mut cut = seen;
        cut.diplomacy
            .as_mut()
            .unwrap()
            .food_deals
            .push(crate::diplomacy::ActiveFoodDeal {
                from: P0,
                to: P1,
                food_per_turn: 1,
                turns_left: 10,
            });
        let (a, b) = (cut.team_of(P0), cut.team_of(P2));
        for r in &mut cut.diplomacy.as_mut().unwrap().relations {
            if (r.a, r.b) == (a, b) || (r.a, r.b) == (b, a) {
                r.state = RelationState::War;
            }
        }
        let open = cut.clone();
        crate::game::spawn_unit(&mut cut, P2, UnitKind::Spearman, at(9, 6));
        crate::visibility::update_explored(&mut cut);
        for (s, arrives) in [(&open, 1), (&cut, 0)] {
            let v = crate::player_view(s, P1);
            let d = crate::diplomacy::view(s, P1);
            let json = |d: &crate::diplomacy::DiplomacyView| serde_json::to_value(d).unwrap();
            assert_eq!(json(&d), json(&v.diplomacy));
            assert_eq!(d.effective_resource_transfers.len(), arrives);
            assert_eq!(d.effective_food_transfers.len(), arrives);
            let supply = crate::resources::supply_views(s, P1);
            let whole = serde_json::to_value(&v.supply).unwrap();
            assert_eq!(serde_json::to_value(&supply).unwrap(), whole);
            let food = crate::food::forecast(s, P1);
            for c in v.cities.iter().filter(|c| c.owner == P1) {
                let shared = c.detail.as_ref().unwrap().shared_food;
                assert_eq!(food.get(&c.id).copied().unwrap_or(0), shared);
            }
        }
    }

    /// The payer's Gold project loses the Production that a corridor carries to its other city.
    /// Both sides read what is paid, though only one can see that (review of #3705).
    #[test]
    fn both_sides_of_a_gold_deal_read_what_a_project_really_pays() {
        use crate::types::{BuildingKind, ImprovementKind, IndustryProject};
        use crate::{Order, ProductionItem};
        use std::collections::BTreeMap;
        let mut s = test_game(&[(Faction::Germany, 0), (Faction::Sparta, 1)]);
        s.setup.deals = true;
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::Peace;
        }
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        for h in [at(4, 6), at(10, 6)] {
            found(&mut s, P0, h);
        }
        found(&mut s, P1, at(18, 6));
        let (donor, taker) = (at(4, 6), at(10, 6));
        let (donor, taker) = (s.city_at(donor).unwrap().id, s.city_at(taker).unwrap().id);
        let techs = TechId::ALL
            .into_iter()
            .filter(|t| *t != TechId::FusionPower);
        s.player_mut(P0).techs.extend(techs);
        s.player_mut(P0).gold = 5;
        for (h, r) in [(at(3, 6), Resource::Iron), (at(5, 6), Resource::Coal)] {
            let t = s.map.get_mut(h).unwrap();
            (t.owner, t.city, t.resource) = (Some(P0), Some(donor), Some(r));
            t.improved = true;
            t.terrain_improvement = Some(ImprovementKind::Mine);
        }
        let c = s.cities.get_mut(&donor).unwrap();
        c.population = 8;
        crate::economy::install_building(c, BuildingKind::Factory);
        c.producing = Some(ProductionItem::Project {
            project: IndustryProject::Gold,
        });
        let c = s.cities.get_mut(&taker).unwrap();
        c.population = 6;
        crate::economy::install_building(c, BuildingKind::Forge);
        c.producing = Some(ProductionItem::Building {
            building: BuildingKind::Factory,
        });
        connect(&mut s.map, at(4, 6), &[at(10, 6), at(18, 6)]);
        crate::resources::update_supply(&mut s, &mut Vec::new());
        for i in 0..s.map.len() {
            s.player_mut(P0).explored.set(i);
            if i != s.map.index(at(14, 6)).unwrap() {
                s.player_mut(P1).explored.set(i);
            }
        }
        let free = s.clone();
        s.diplomacy.as_mut().unwrap().gpt_deals.push(ActiveGptDeal {
            from: P0,
            to: P1,
            gold_per_turn: 50,
            turns_left: 10,
        });
        let none = BTreeMap::<PlayerId, Vec<Order>>::new();
        let after = |s: &GameState| crate::resolve_turn(s, &none).0;
        let (paid, kept) = (after(&s), after(&free));
        let moved = |p| paid.player(p).gold - kept.player(p).gold;
        let told = |p| {
            let gold = |s: &GameState| crate::player_view(s, p).economy.gold_per_turn.clone();
            let part = gold(&s)
                .parts
                .into_iter()
                .find(|l| l.0.starts_with("Deal "));
            part.unwrap().1
        };
        assert!(moved(P1) > 0 && moved(P1) < 50);
        assert_eq!((told(P0), told(P1)), (moved(P0), moved(P1)));
        let naive = crate::economy::player_income(&s, P1).gold;
        let naive = naive.parts.iter().find(|l| l.0.starts_with("Deal "));
        assert!(naive.unwrap().1 > moved(P1), "nothing was exported");
    }

    /// Planning tells the payer that promised Gold isn't arriving; what a proposal is checked
    /// against, at the turn boundary too, stays the roads they know.
    #[test]
    fn a_hidden_cut_does_not_change_which_proposals_stand() {
        let (mut s, mid) = competing_sales();
        let d = s.diplomacy.as_mut().unwrap();
        d.resource_deals.clear();
        d.gpt_deals.push(ActiveGptDeal {
            from: P2,
            to: P0,
            gold_per_turn: 20,
            turns_left: 10,
        });
        let teams: Vec<_> = (0..4).map(|p| s.team_of(PlayerId(p))).collect();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        for p in [P0, P2] {
            s.player_mut(p).gold = 100;
        }
        for i in 0..s.map.len() {
            s.player_mut(P0).explored.set(i);
        }
        let offer = crate::Order::ProposeTreaty {
            to: s.team_of(P1),
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 10,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let stands = |s: &GameState| {
            let orders = std::collections::BTreeMap::from([(P0, vec![offer.clone()])]);
            let (next, _) = crate::rules::resolve_turn(s, &orders);
            next.diplomacy.unwrap().proposals.len()
        };
        assert_eq!(stands(&s), 1);
        crate::game::spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, mid);
        assert!(crate::player_view(&s, P0).economy.gold_per_turn.total < 10);
        assert_eq!(stands(&s), 1);
        assert!(crate::rules::validate_orders(&s, P0, &[offer]).is_empty());
    }

    #[test]
    fn a_blocked_upgrade_names_the_next_form_and_the_cut_deal() {
        let mut s = trade_world();
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        transit_war(&mut s);
        add_iron_sale(&mut s);
        s.diplomacy.as_mut().unwrap().resource_deals[0].resource = Resource::Coal;
        s.map.get_mut(at(3, 6)).unwrap().resource = Some(Resource::Coal);
        // P1 has a Munitions Works and domestic Niter, so Athens's Coal deal is what enables
        // upgrading Musketman -> Rifleman (1 Munitions = 1 Niter + 1 Coal).
        s.map.get_mut(at(15, 6)).unwrap().resource = Some(Resource::Niter);
        let p1_city = s.city_at(at(15, 6)).unwrap().id;
        s.cities
            .get_mut(&p1_city)
            .unwrap()
            .buildings
            .insert(crate::BuildingKind::MunitionsWorks);
        for p in [P0, P1] {
            s.player_mut(p).techs.extend(TechId::ALL);
        }
        s.player_mut(P1).gold = 10_000;
        let unit = crate::game::spawn_unit(&mut s, P1, UnitKind::Musketman, at(15, 6));
        crate::resources::update_supply(&mut s, &mut Vec::new());
        let order = crate::Order::UpgradeUnit { unit };
        let own = |s: &GameState| {
            let v = crate::player_view(s, P1);
            v.units.iter().find(|u| u.id == unit).unwrap().clone()
        };
        assert_eq!(own(&s).upgrade_to, Some(UnitKind::Infantry));
        assert_eq!(own(&s).upgrade_supply_blocker, None);
        crate::game::spawn_unit(&mut s, P2, UnitKind::Spearman, at(9, 6));
        crate::resources::update_supply(&mut s, &mut Vec::new());
        let u = own(&s);
        assert_eq!(u.upgrade_to, Some(UnitKind::Rifleman));
        assert_eq!(
            u.upgrade_supply_blocker.as_deref(),
            Some(
                "Needs 1 Munitions: 1 Coal from Athens isn't arriving because the road is blocked."
            )
        );
        assert_eq!(u.upgrade_held_back, None);
        let errors = crate::rules::validate_orders(&s, P1, &[order]);
        assert!(
            errors[0]
                .message
                .contains("upgrading to Rifleman: needs 1 Munitions"),
            "{errors:?}"
        );
    }

    #[test]
    fn visible_foreign_endpoints_only_disclose_razing() {
        let mut s = trade_world();
        s.setup.rule_experiments.provinces = true;
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        for i in 0..s.map.len() {
            s.player_mut(P1).explored.set(i);
        }
        crate::game::spawn_unit(&mut s, P1, UnitKind::Scout, at(4, 6));
        let id = s.city_at(at(3, 6)).unwrap().id;
        assert!(commercial_connected(&s, P0, P1));
        s.cities.get_mut(&id).unwrap().resistance = 1;
        assert!(commercial_connected_visible(&s, P0, P1, P1));
        assert!(!commercial_connected(&s, P0, P1));
        s.cities.get_mut(&id).unwrap().resistance = 0;
        s.cities.get_mut(&id).unwrap().disposition = crate::provinces::CityDisposition::Pending;
        assert!(commercial_connected_visible(&s, P0, P1, P1));
        assert!(!commercial_connected(&s, P0, P1));
        s.cities.get_mut(&id).unwrap().razing = true;
        assert!(!commercial_connected_visible(&s, P0, P1, P1));
    }

    #[test]
    fn planning_machines_and_aircraft_knows_the_oil_is_cut() {
        use crate::{BuildingKind, Order, ProductionItem};
        let mut s = trade_world();
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        connect(&mut s.map, at(3, 6), &[at(15, 6)]);
        transit_war(&mut s);
        add_iron_sale(&mut s);
        s.diplomacy.as_mut().unwrap().resource_deals[0].resource = Resource::Oil;
        s.map.get_mut(at(3, 6)).unwrap().resource = Some(Resource::Oil);
        s.map.get_mut(at(15, 6)).unwrap().resource = Some(Resource::Iron);
        s.map.get_mut(at(16, 6)).unwrap().resource = Some(Resource::Coal);
        s.player_mut(P0).techs.insert(TechId::Combustion);
        s.player_mut(P1).techs.extend(TechId::ALL);
        for u in [UnitKind::JetFighter, UnitKind::JetBomber] {
            s.player_mut(P1)
                .techs
                .remove(&crate::data::unit_stats(u).requires.unwrap());
        }
        let city = s.city_at(at(15, 6)).unwrap().id;
        crate::economy::install_building(s.cities.get_mut(&city).unwrap(), BuildingKind::Factory);
        crate::resources::update_supply(&mut s, &mut Vec::new());
        // Diverting one of two factories leaves one Steel dependent on the Oil road.
        let mut plants = s.clone();
        found(&mut plants, P1, at(15, 12));
        let second = plants.city_at(at(15, 12)).unwrap().id;
        crate::economy::install_building(
            plants.cities.get_mut(&second).unwrap(),
            BuildingKind::Factory,
        );
        for i in 0..plants.map.len() {
            plants.player_mut(P1).explored.set(i);
        }
        // Move an existing unit so the public army score stays constant.
        let guard = crate::game::spawn_unit(&mut plants, P2, UnitKind::Spearman, at(9, 7));
        let before = crate::player_view(&plants, P1);
        let detail = before
            .cities
            .iter()
            .find(|c| c.id == city)
            .unwrap()
            .detail
            .as_ref()
            .unwrap();
        assert_eq!(
            detail
                .options
                .iter()
                .find(|o| o.item == crate::industry::PLANT)
                .unwrap()
                .plant_machines_after,
            Some(1)
        );
        plants.units.get_mut(&guard).unwrap().pos = at(9, 6);
        assert_eq!(
            crate::industry::supply_summary(&plants, P1).machines_supply,
            0
        );
        assert_ne!(before.supply, crate::player_view(&plants, P1).supply);
        let item = ProductionItem::Unit {
            unit: UnitKind::Tank,
        };
        assert_hidden_cutoff(
            &mut s.clone(),
            &[
                Order::SetProduction { city, item },
                Order::BuyItem { city, item },
            ],
        );
        // A Biplane already holds the one available Machine.
        crate::rules::air::base_new(&mut s, city, UnitKind::Biplane);
        let plane = s.aircraft[0].id;
        crate::resources::update_supply(&mut s, &mut Vec::new());
        assert_hidden_cutoff(
            &mut s,
            &[Order::UpgradeAircraft {
                plane,
                to: Some(UnitKind::Fighter),
            }],
        );
    }

    #[test]
    fn peaceful_transit_needs_no_treaty_and_a_detour_restores_both_halves_of_trade() {
        let mut s = trade_world();
        let hub = at(3, 6);
        let destination = at(15, 6);
        let pass = at(9, 6);
        s.map.get_mut(pass).unwrap().owner = Some(P2);
        add_iron_sale(&mut s);
        let check = |s: &GameState, open: bool| {
            for (a, b) in [(P0, P1), (P1, P0)] {
                assert_eq!(commercial_connected(s, a, b), open);
            }
            assert_eq!(
                crate::economy::effective_gpt_transfers(s, |_| 20),
                vec![if open { 4 } else { 0 }]
            );
            assert_eq!(
                crate::resources::net_resource_transfer(s, P1, Resource::Iron),
                i32::from(open)
            );
            let own = crate::resources::domestic_supply(s, P0, Resource::Iron);
            assert_eq!(
                crate::resources::exportable_spare(s, P0, Resource::Iron),
                own - 1
            );
        };
        check(&s, false);
        connect(&mut s.map, hub, &[destination]);
        assert!(!s.borders_open(P0, P2));
        check(&s, true);
        transit_war(&mut s);
        // Only the buyer is at war with the empty transit tile's owner.
        check(&s, false);
        let domestic = CommercialSight::default().components(&s, P0, P0);
        assert_eq!(
            domestic[s.map.index(hub).unwrap()],
            domestic[s.map.index(destination).unwrap()]
        );
        let bypass = [at(8, 6), at(8, 7), at(9, 7), at(10, 6)];
        for pair in bypass.windows(2) {
            link(&mut s.map, pair[0], pair[1]);
        }
        check(&s, true);
    }

    #[test]
    fn a_commercial_forecast_respects_fog_and_does_not_reveal_a_hidden_blocker() {
        let mut s = trade_world();
        let (hub, pass, end) = (at(3, 6), at(9, 6), at(15, 6));
        connect(&mut s.map, hub, &[end]);
        transit_war(&mut s);
        assert!(commercial_connected(&s, P0, P1));
        assert!(!commercial_connected_visible(&s, P0, P1, P0));
        for i in 0..s.map.len() {
            s.player_mut(P0).explored.set(i);
        }
        assert!(commercial_connected_visible(&s, P0, P1, P0));
        // The owner of an explored tile is public even if the tile is currently fogged.
        s.map.get_mut(pass).unwrap().owner = Some(P2);
        assert!(!commercial_connected_visible(&s, P0, P1, P0));
        s.map.get_mut(pass).unwrap().owner = None;
        crate::game::spawn_unit(&mut s, P2, UnitKind::Spearman, pass);
        assert!(!commercial_connected(&s, P0, P1));
        assert!(commercial_connected_visible(&s, P0, P1, P0));
        crate::game::spawn_unit(&mut s, P0, UnitKind::Scout, at(8, 6));
        assert!(!commercial_connected_visible(&s, P0, P1, P0));
    }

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
