//! Hex-edge rivers: deterministic downhill generation, fresh-water yields, and crossing rules.
//!
//! Rivers run along hex edges, stored symmetrically as a 6-bit mask on `Tile::river` (bit `d`
//! marks the edge shared with `hex.neighbor(d)`). Every vertex (hex corner) on the pointy-top
//! grid is uniquely `(Hex, VertexKind::Top | VertexKind::Bottom)`, giving an exact integer
//! dual graph for loop-free downhill tracing from highlands to the coast.

use crate::hex::Hex;
use crate::rng::{Rng, purpose};
use crate::state::Map;
use crate::types::Terrain;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Fresh-water Food bonus on a city center adjacent to a river.
pub const RIVER_CITY_FOOD: i32 = 2;

/// Food bonus on a non-city-center passable land tile adjacent to a river.
pub const RIVER_TILE_FOOD: i32 = 1;

/// Extra movement points required to cross an unbridged river edge (waived when roads stand on
/// both sides of the edge).
pub const RIVER_CROSSING_MOVE_COST: i32 = 1;

/// Percent of base attack strength lost on a melee attack across a river edge (rounded down).
pub const RIVER_MELEE_PENALTY_PERCENT: i32 = 20;

/// Minimum number of river edges for an independent river (from highland to coast).
const MIN_MAIN_RIVER_LEN: usize = 3;

/// Minimum number of river edges for a tributary merging into an existing river.
const MIN_TRIBUTARY_LEN: usize = 2;

/// Maximum length of a single river trace to prevent pathological meandering.
const MAX_RIVER_LEN: usize = 28;

/// Minimum hex distance between river sources so basins spread across the continent.
const SOURCE_MIN_SPACING: i32 = 4;

/// Dedicated mapgen random layer for river generation.
pub const LAYER_RIVERS: u64 = 9;

/// One of the two canonical vertices owned by each pointy-top hex.
///
/// Every hex corner on the grid is either the `Top` (270°) or `Bottom` (90°) corner of a unique
/// hex, touched by 3 hexes and incident to 3 hex edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VertexKind {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vertex {
    pub hex: Hex,
    pub kind: VertexKind,
}

impl Vertex {
    pub const fn new(hex: Hex, kind: VertexKind) -> Self {
        Self { hex, kind }
    }

    /// The 3 hexes meeting at this vertex.
    pub fn touching_hexes(self) -> [Hex; 3] {
        let h = self.hex;
        match self.kind {
            VertexKind::Top => [h, h.neighbor(1), h.neighbor(2)],
            VertexKind::Bottom => [h, h.neighbor(4), h.neighbor(5)],
        }
    }

    /// The 3 adjacent vertices and the `(tile, dir)` hex edge separating the two tiles on either
    /// side of that edge.
    pub fn adjacent_edges(self) -> [(Vertex, Hex, usize); 3] {
        let h = self.hex;
        match self.kind {
            VertexKind::Top => {
                let ne = h.neighbor(1); // (q+1, r-1)
                let nw = h.neighbor(2); // (q, r-1)
                [
                    // Edge between nw and ne (dir 0 from nw = E): leads to (ne + NW, Bottom) = (q+1, r-2)
                    (Vertex::new(nw.neighbor(1), VertexKind::Bottom), nw, 0),
                    // Edge between h and ne (dir 1 from h = NE): leads to (ne, Bottom)
                    (Vertex::new(ne, VertexKind::Bottom), h, 1),
                    // Edge between h and nw (dir 2 from h = NW): leads to (nw, Bottom)
                    (Vertex::new(nw, VertexKind::Bottom), h, 2),
                ]
            }
            VertexKind::Bottom => {
                let sw = h.neighbor(4); // (q-1, r+1)
                let se = h.neighbor(5); // (q, r+1)
                [
                    // Edge between sw and se (dir 0 from sw = E): leads to (sw + SE, Top) = (q-1, r+2)
                    (Vertex::new(sw.neighbor(5), VertexKind::Top), sw, 0),
                    // Edge between h and sw (dir 4 from h = SW): leads to (sw, Top)
                    (Vertex::new(sw, VertexKind::Top), h, 4),
                    // Edge between h and se (dir 5 from h = SE): leads to (se, Top)
                    (Vertex::new(se, VertexKind::Top), h, 5),
                ]
            }
        }
    }
}

/// Canonical undirected edge key so `(a, dir)` and `(a.neighbor(dir), (dir+3)%6)` compare equal.
fn canonical_edge(a: Hex, dir: usize) -> (Hex, Hex) {
    let b = a.neighbor(dir);
    if a <= b { (a, b) } else { (b, a) }
}

/// Whether all 3 hexes touching `v` are on the map.
fn vertex_on_map(map: &Map, v: Vertex) -> bool {
    v.touching_hexes().into_iter().all(|h| map.contains(h))
}

/// Whether `v` sits on the coastline (touches at least one water tile and at least one land tile).
fn is_coastal_vertex(map: &Map, v: Vertex) -> bool {
    let mut has_land = false;
    let mut has_water = false;
    for h in v.touching_hexes() {
        if let Some(t) = map.get(h) {
            if t.terrain.is_land() {
                has_land = true;
            } else {
                has_water = true;
            }
        }
    }
    has_land && has_water
}

/// Whether all 3 hexes touching `v` are land tiles.
fn is_inland_vertex(map: &Map, v: Vertex) -> bool {
    v.touching_hexes()
        .into_iter()
        .all(|h| map.get(h).is_some_and(|t| t.terrain.is_land()))
}

/// Whether the hex edge `(a, dir)` separates two on-map land tiles.
fn is_land_edge(map: &Map, a: Hex, dir: usize) -> bool {
    let b = a.neighbor(dir);
    map.get(a).is_some_and(|t| t.terrain.is_land())
        && map.get(b).is_some_and(|t| t.terrain.is_land())
}

/// Deterministic integer elevation for an inland vertex, biased up near Mountains and Hills.
fn vertex_elevation(map: &Map, elevation: &[i64], v: Vertex) -> i64 {
    let mut sum = 0i64;
    for h in v.touching_hexes() {
        if let Some(i) = map.index(h) {
            sum += elevation[i];
            match map.tiles[i].terrain {
                Terrain::Mountains => sum += 280,
                Terrain::Hills => sum += 140,
                Terrain::Desert => sum -= 120,
                _ => {}
            }
        }
    }
    sum
}

/// Generate natural downhill rivers across the landmass before starts and ruins are placed.
pub fn generate(map: &mut Map, elevation: &[i64], moisture: &[i64], seed: u64, attempt: u64) {
    let land = map.tiles.iter().filter(|t| t.terrain.is_land()).count();
    if land < 30 {
        return;
    }
    let target_rivers = (land / 75).clamp(2, 14);
    let mut rng = Rng::derive(seed, &[purpose::MAPGEN, attempt, LAYER_RIVERS]);

    // 1. Collect all on-map vertices and run multi-source BFS from coastal vertices.
    let mut coast_dist: BTreeMap<Vertex, u32> = BTreeMap::new();
    let mut queue: VecDeque<Vertex> = VecDeque::new();
    let mut inland_vertices: Vec<Vertex> = Vec::new();

    for i in 0..map.len() {
        let h = map.hex_at(i);
        for kind in [VertexKind::Top, VertexKind::Bottom] {
            let v = Vertex::new(h, kind);
            if !vertex_on_map(map, v) {
                continue;
            }
            if is_coastal_vertex(map, v) {
                coast_dist.insert(v, 0);
                queue.push_back(v);
            } else if is_inland_vertex(map, v) {
                inland_vertices.push(v);
            }
        }
    }

    while let Some(v) = queue.pop_front() {
        let d = coast_dist[&v];
        for (nb, a, dir) in v.adjacent_edges() {
            if !vertex_on_map(map, nb) || !is_land_edge(map, a, dir) {
                continue;
            }
            if !coast_dist.contains_key(&nb) && is_inland_vertex(map, nb) {
                coast_dist.insert(nb, d + 1);
                queue.push_back(nb);
            }
        }
    }

    if inland_vertices.is_empty() {
        return;
    }

    // 2. Rank highland source candidates (preferring mountains/hills, moderate-to-high moisture,
    //    and sufficient distance from the coast so rivers have meaningful length).
    let min_source_dist = if land >= 200 { 4 } else { 3 };
    let mut candidates: Vec<(i64, u64, Vertex)> = Vec::new();
    for &v in &inland_vertices {
        let Some(&cd) = coast_dist.get(&v) else {
            continue;
        };
        if cd < min_source_dist {
            continue;
        }
        let hexes = v.touching_hexes();
        let desert_count = hexes
            .iter()
            .filter(|&&h| map.get(h).is_some_and(|t| t.terrain == Terrain::Desert))
            .count();
        if desert_count >= 2 {
            continue;
        }
        let highland = hexes.iter().any(|&h| {
            map.get(h)
                .is_some_and(|t| matches!(t.terrain, Terrain::Mountains | Terrain::Hills))
        });
        let moist_sum: i64 = hexes
            .iter()
            .filter_map(|&h| map.index(h))
            .map(|i| moisture[i])
            .sum();
        let elev = vertex_elevation(map, elevation, v);
        let jitter = rng.range(-120, 120);
        let score =
            elev + moist_sum / 4 + if highland { 350 } else { 0 } + (cd as i64) * 35 + jitter;
        candidates.push((score, rng.next_u64(), v));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));

    // 3. Trace rivers downhill one by one, allowing tributaries to merge cleanly into existing
    //    rivers and rejecting dead ends or short stubs.
    let mut river_vertices: BTreeSet<Vertex> = BTreeSet::new();
    let mut river_edges: BTreeSet<(Hex, Hex)> = BTreeSet::new();
    let mut source_hexes: Vec<Hex> = Vec::new();
    let mut placed = 0usize;

    for (_, _, start) in candidates {
        if placed >= target_rivers {
            break;
        }
        if river_vertices.contains(&start) {
            continue;
        }
        if source_hexes
            .iter()
            .any(|&sh| sh.distance(start.hex) < SOURCE_MIN_SPACING)
        {
            continue;
        }

        let mut cur = start;
        let mut visited: BTreeSet<Vertex> = BTreeSet::new();
        visited.insert(cur);
        let mut path_verts: Vec<Vertex> = vec![cur];
        let mut path_edges: Vec<(Hex, usize)> = Vec::new();
        let mut reached_coast = false;
        let mut merged_tributary = false;

        for _ in 0..MAX_RIVER_LEN {
            let cur_dist = *coast_dist.get(&cur).unwrap_or(&u32::MAX);
            let cur_elev = vertex_elevation(map, elevation, cur);
            let mut best: Option<(i64, u64, Vertex, Hex, usize)> = None;

            for (nb, a, dir) in cur.adjacent_edges() {
                if !vertex_on_map(map, nb) || !is_land_edge(map, a, dir) {
                    continue;
                }
                if visited.contains(&nb) {
                    continue;
                }
                let ekey = canonical_edge(a, dir);
                if river_edges.contains(&ekey) {
                    continue;
                }

                // Immediate finish if we reach the coastline.
                let coastal = is_coastal_vertex(map, nb);
                // Immediate merge if we reach an existing river vertex (avoiding 1-edge stubs).
                let joins_river = river_vertices.contains(&nb);
                if joins_river && path_edges.len() + 1 < MIN_TRIBUTARY_LEN {
                    continue;
                }

                let nb_dist = if coastal {
                    0
                } else {
                    match coast_dist.get(&nb) {
                        Some(&d) => d,
                        None => continue,
                    }
                };

                // Allow slight meandering (equal coast_dist), rarely uphill, strongly prefer
                // moving closer to the sea and lower elevation.
                if nb_dist > cur_dist + 1 {
                    continue;
                }

                let nb_elev = vertex_elevation(map, elevation, nb);
                let dist_gain = (cur_dist as i64) - (nb_dist as i64);
                let elev_gain = (cur_elev - nb_elev) / 6;
                let mut score = dist_gain * 420 + elev_gain + rng.range(-75, 75);
                if coastal {
                    score += 600;
                }
                if joins_river {
                    score += 220;
                }
                // Mild penalty if the next vertex is adjacent to an existing river without joining
                // it, so rivers don't run awkwardly parallel one edge apart.
                if !joins_river
                    && nb
                        .adjacent_edges()
                        .iter()
                        .any(|(n2, _, _)| *n2 != cur && river_vertices.contains(n2))
                {
                    score -= 180;
                }

                let tie = rng.next_u64();
                let cand = (score, tie, nb, a, dir);
                if best
                    .as_ref()
                    .is_none_or(|b| cand.0 > b.0 || (cand.0 == b.0 && cand.1 < b.1))
                {
                    best = Some(cand);
                }
            }

            let Some((_, _, next, a, dir)) = best else {
                break;
            };
            path_edges.push((a, dir));
            path_verts.push(next);
            visited.insert(next);
            cur = next;

            if is_coastal_vertex(map, cur) {
                reached_coast = true;
                break;
            }
            if river_vertices.contains(&cur) {
                merged_tributary = true;
                break;
            }
        }

        let valid = (reached_coast && path_edges.len() >= MIN_MAIN_RIVER_LEN)
            || (merged_tributary && path_edges.len() >= MIN_TRIBUTARY_LEN);
        if valid {
            for &(a, dir) in &path_edges {
                map.set_river_edge(a, dir);
                river_edges.insert(canonical_edge(a, dir));
            }
            for &v in &path_verts {
                river_vertices.insert(v);
            }
            source_hexes.push(start.hex);
            placed += 1;
        }
    }
}

/// Validate river invariants on a finished map:
/// 1. Every river edge is symmetric across the two adjacent tiles.
/// 2. Every river edge lies strictly between two land tiles.
/// 3. Every connected river network reaches at least one coastal vertex (no floating inland stubs).
pub fn validate(map: &Map) -> Result<(), String> {
    let mut adj: BTreeMap<Vertex, Vec<Vertex>> = BTreeMap::new();

    for i in 0..map.len() {
        let a = map.hex_at(i);
        let mask = map.tiles[i].river;
        if mask == 0 {
            continue;
        }
        if mask & !0x3f != 0 {
            return Err(format!("invalid river mask {mask:#x} at {a:?}"));
        }
        for dir in 0..6 {
            if (mask & (1 << dir)) == 0 {
                continue;
            }
            let b = a.neighbor(dir);
            let Some(tb) = map.get(b) else {
                return Err(format!("river edge leads off-map from {a:?} dir {dir}"));
            };
            let opp = (dir + 3) % 6;
            if (tb.river & (1 << opp)) == 0 {
                return Err(format!(
                    "asymmetric river edge between {a:?} (dir {dir}) and {b:?} (dir {opp})"
                ));
            }
            if !map.tiles[i].terrain.is_land() || !tb.terrain.is_land() {
                return Err(format!("river edge borders water between {a:?} and {b:?}"));
            }
        }
    }

    // Build vertex adjacency from all river edges to verify every component reaches a coast.
    for i in 0..map.len() {
        let h = map.hex_at(i);
        for kind in [VertexKind::Top, VertexKind::Bottom] {
            let v = Vertex::new(h, kind);
            for (nb, a, dir) in v.adjacent_edges() {
                if map.get(a).is_some_and(|t| t.has_river_edge(dir)) {
                    adj.entry(v).or_default().push(nb);
                }
            }
        }
    }

    let mut seen: BTreeSet<Vertex> = BTreeSet::new();
    for &start in adj.keys() {
        if !seen.insert(start) {
            continue;
        }
        let mut stack = vec![start];
        let mut touches_coast = false;
        while let Some(v) = stack.pop() {
            if is_coastal_vertex(map, v) {
                touches_coast = true;
            }
            if let Some(nbs) = adj.get(&v) {
                for &nb in nbs {
                    if seen.insert(nb) {
                        stack.push(nb);
                    }
                }
            }
        }
        if !touches_coast {
            return Err(format!(
                "river component containing {start:?} does not reach a coast"
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::GameSetup;
    use crate::types::Faction;

    #[test]
    fn vertex_edge_graph_is_symmetric() {
        for q in -3..=3 {
            for r in -3..=3 {
                let h = Hex::new(q, r);
                for kind in [VertexKind::Top, VertexKind::Bottom] {
                    let v = Vertex::new(h, kind);
                    for (nb, a, dir) in v.adjacent_edges() {
                        let e1 = canonical_edge(a, dir);
                        let back = nb
                            .adjacent_edges()
                            .into_iter()
                            .find(|(u, _, _)| *u == v)
                            .expect("neighbor must link back to v");
                        let e2 = canonical_edge(back.1, back.2);
                        assert_eq!(e1, e2, "edge mismatch between {v:?} and {nb:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn generated_maps_have_valid_deterministic_rivers() {
        for seed in [1u64, 7, 42, 99] {
            let setup = GameSetup::standard(seed, [Faction::Switzerland, Faction::Rome]);
            let (map1, _) = crate::mapgen::generate(&setup);
            let (map2, _) = crate::mapgen::generate(&setup);
            assert_eq!(map1.tiles, map2.tiles, "river mapgen must be deterministic");
            validate(&map1).expect("generated rivers must pass validation");
            let river_tiles = map1.tiles.iter().filter(|t| t.has_river()).count();
            let land_tiles = map1.tiles.iter().filter(|t| t.terrain.is_land()).count();
            assert!(
                river_tiles >= 20,
                "seed {seed}: expected visible rivers, got only {river_tiles}/{land_tiles} river tiles"
            );
            assert!(
                river_tiles * 2 < land_tiles,
                "seed {seed}: rivers too dense ({river_tiles}/{land_tiles})"
            );
        }
    }

    #[test]
    fn river_city_fresh_water_and_worked_tile_food_bonuses() {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Rome]);
        let mut state = crate::game::new_game(&setup);
        for t in &mut state.map.tiles {
            t.terrain = Terrain::Plains;
            t.river = 0;
            t.resource = None;
            t.wonder = None;
            t.landmark = None;
        }
        let center = state.cities.values().next().unwrap().pos;
        let city_id = state.cities.values().next().unwrap().id;

        let base_food = crate::economy::city_yields(&state, &state.cities[&city_id])
            .total
            .food;

        // Place a river edge on a ring-1 worked tile (not touching center): +1 Food on worked tile.
        let ring1 = center.neighbor(0);
        state.map.set_river_edge(ring1, 0);
        let with_ring1 = crate::economy::city_yields(&state, &state.cities[&city_id]);
        assert_eq!(with_ring1.total.food, base_food + RIVER_TILE_FOOD);
        assert!(with_ring1.sources.iter().any(|s| s.label == "River tiles"));

        // Place a river edge directly on the city center (shared with neighbor 3):
        // city center gains +2 Food ("Fresh water (river)") and neighbor 3 gains +1 Food.
        state.map.set_river_edge(center, 3);
        let with_center = crate::economy::city_yields(&state, &state.cities[&city_id]);
        assert_eq!(
            with_center.total.food,
            base_food + RIVER_CITY_FOOD + 2 * RIVER_TILE_FOOD
        );
        assert!(
            with_center
                .sources
                .iter()
                .any(|s| s.label == "Fresh water (river)" && s.yields.food == RIVER_CITY_FOOD)
        );
    }

    #[test]
    fn river_site_scores_higher_in_settlement_advice() {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Rome]);
        let mut state = crate::game::new_game(&setup);
        for t in &mut state.map.tiles {
            t.terrain = Terrain::Plains;
            t.river = 0;
            t.resource = None;
            t.wonder = None;
            t.landmark = None;
            t.owner = None;
            t.city = None;
        }
        let p0 = crate::types::PlayerId(0);
        let a = Hex::from_offset(10, 10);
        let b = Hex::from_offset(20, 10);
        state.map.set_river_edge(a, 0);
        let view = crate::view::observer_view_for(&state, p0);
        let score_river = crate::settlement::base_site_score(&view, a);
        let score_dry = crate::settlement::base_site_score(&view, b);
        assert!(
            score_river > score_dry,
            "river site ({score_river}) should outscore dry site ({score_dry})"
        );
    }

    #[test]
    fn river_crossing_penalizes_melee_but_not_ranged() {
        use crate::orders::Order;
        use crate::types::{PlayerId, UnitKind};

        let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Rome]);
        setup.legacy_all_war = true;
        let mut state = crate::game::new_game(&setup);
        for t in &mut state.map.tiles {
            t.terrain = Terrain::Plains;
            t.river = 0;
            t.resource = None;
            t.wonder = None;
            t.landmark = None;
        }
        state.units.clear();
        let a_hex = Hex::from_offset(12, 10);
        let d_hex = a_hex.neighbor(0);
        state.map.set_river_edge(a_hex, 0);

        let spear = crate::game::spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, a_hex);
        let archer =
            crate::game::spawn_unit(&mut state, PlayerId(0), UnitKind::Archer, a_hex.neighbor(3));
        let _def = crate::game::spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, d_hex);

        let view = crate::view::observer_view_for(&state, PlayerId(0));

        // Melee forecast across river shows -20% penalty (-4 on base 20 Spearman -> 16).
        let melee_fc =
            crate::forecast::forecast_attack(&view, spear, d_hex).expect("melee forecast");
        assert!(
            melee_fc
                .attacker_strength
                .parts
                .iter()
                .any(|(label, val)| label == crate::combat::RIVER_CROSSING_LABEL && *val == -4),
            "expected river penalty in melee forecast: {:?}",
            melee_fc.attacker_strength
        );
        assert_eq!(melee_fc.attacker_strength.total, 16);

        // Ranged forecast across river suffers no penalty.
        let ranged_fc =
            crate::forecast::forecast_attack(&view, archer, d_hex).expect("ranged forecast");
        assert!(
            !ranged_fc
                .attacker_strength
                .parts
                .iter()
                .any(|(label, _)| label == crate::combat::RIVER_CROSSING_LABEL),
            "ranged attack should not suffer river penalty: {:?}",
            ranged_fc.attacker_strength
        );

        // Actual melee battle resolution matches the forecast strength exactly.
        let orders = BTreeMap::from([(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: spear,
                to: d_hex,
            }],
        )]);
        let (_, events) = crate::rules::resolve_turn(&state, &orders);
        let fight = events
            .iter()
            .find_map(|e| match e {
                crate::events::Event::Battle {
                    attacker,
                    attacker_strength,
                    ..
                } if *attacker == spear => Some(attacker_strength),
                _ => None,
            })
            .expect("melee battle event");
        assert_eq!(fight.total, melee_fc.attacker_strength.total);
    }

    #[test]
    fn river_crossing_costs_extra_move_until_bridged_by_roads() {
        let mut map = Map::new(10, 10, Terrain::Plains);
        let a = Hex::from_offset(4, 4);
        let b = a.neighbor(0);
        assert_eq!(map.step_cost(a, b), Some(1));

        map.set_river_edge(a, 0);
        assert_eq!(map.step_cost(a, b), Some(1 + RIVER_CROSSING_MOVE_COST));
        assert_eq!(map.step_cost(b, a), Some(1 + RIVER_CROSSING_MOVE_COST));

        // Road on only one side does not bridge the river.
        map.get_mut(a).unwrap().road = crate::roads::NODE;
        assert_eq!(map.step_cost(a, b), Some(1 + RIVER_CROSSING_MOVE_COST));

        // Roads on both sides bridge the river: normal 1 MP road entry.
        map.get_mut(b).unwrap().road = crate::roads::NODE;
        assert_eq!(map.step_cost(a, b), Some(1));
        assert_eq!(map.step_cost(b, a), Some(1));
    }
}
