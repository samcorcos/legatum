//! A* pathfinding on the hex map. Deterministic: ties break on hex order.

use crate::hex::Hex;
use crate::state::Map;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cheapest path from `from` to `to`, excluding `from`. `cost(h)` is the cost to enter `h`
/// (`None` = impassable). Returns `None` if unreachable.
pub fn find_path(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(Hex) -> Option<i32>,
) -> Option<Vec<Hex>> {
    if from != to {
        map.index(from)?;
        map.index(to)?;
        cost(to)?;
    }
    find_path_by_step(map, from, to, |_, h| cost(h))
}

/// Edge-aware pathfinding also supports mandatory progress toward a closed-border exit.
pub fn find_path_by_step(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(Hex, Hex) -> Option<i32>,
) -> Option<Vec<Hex>> {
    if from == to {
        return Some(Vec::new());
    }
    let goal = map.index(to)?;
    let start = map.index(from)?;
    // No search can reach a goal with no legal incoming edge. Unlike cost(from,to),
    // this preserves egress paths whose permissions depend on the preceding tile.
    if !to
        .neighbors()
        .into_iter()
        .any(|h| map.contains(h) && cost(h, to).is_some())
    {
        return None;
    }

    // Equal-cost routes prefer road tiles (-1) and land over Coast (+1), so units use roads laid
    // beside a plain route and stay on land unless a Coast crossing is strictly shorter. Costs
    // scale by `STEP_SCALE`, which never outweighs a whole step on any sensible path length; the
    // heuristic scales with the minimum possible edge cost so A* stays admissible.
    let hscale = STEP_SCALE - i32::from(map.has_roads());
    let scaled = |_: usize, bi: usize, a: Hex, b: Hex| {
        cost(a, b).map(|c| {
            c * STEP_SCALE - i32::from(map.tiles[bi].is_road())
                + i32::from(map.tiles[bi].terrain == crate::types::Terrain::Coast)
        })
    };
    run_search(map, from, to, start, goal, &scaled, hscale)
}

/// Edge-aware pathfinding passing tile indices `(from_idx, to_idx)` directly so hot closures
/// index dense tables without converting `Hex` to `usize` on every edge.
pub fn find_path_by_index(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(usize, usize) -> Option<i32>,
) -> Option<Vec<Hex>> {
    find_path_by_index_within(map, from, to, i32::MAX, cost)
}

/// Like [`find_path_by_index`], pruning states whose scaled movement cost exceeds `max_cost`.
/// Because the scaled bound leaves headroom for tie-break costs, this can return a path slightly
/// over `max_cost` on long or roaded routes; callers needing a strict cap must still check the
/// returned path's total cost.
pub fn find_path_by_index_within(
    map: &Map,
    from: Hex,
    to: Hex,
    max_cost: i32,
    cost: impl Fn(usize, usize) -> Option<i32>,
) -> Option<Vec<Hex>> {
    find_path_by_index_dir_within(map, from, to, max_cost, |ai, bi, _| cost(ai, bi))
}

/// Like [`find_path_by_index`], also passing the neighbor direction (`0..6`, `Hex::neighbors`
/// order) so callers checking river edges avoid `hex_at`/`direction_to` divisions inside A*.
pub fn find_path_by_index_dir(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(usize, usize, usize) -> Option<i32>,
) -> Option<Vec<Hex>> {
    find_path_by_index_dir_within(map, from, to, i32::MAX, cost)
}

/// Bounded form of [`find_path_by_index_dir`].
pub fn find_path_by_index_dir_within(
    map: &Map,
    from: Hex,
    to: Hex,
    max_cost: i32,
    cost: impl Fn(usize, usize, usize) -> Option<i32>,
) -> Option<Vec<Hex>> {
    if from == to {
        return Some(Vec::new());
    }
    if max_cost <= 0 {
        return None;
    }
    let goal = map.index(to)?;
    let start = map.index(from)?;
    if let Some(dir) = from.direction_to(to)
        && cost(start, goal, dir) == Some(1)
    {
        return Some(vec![to]);
    }
    let hscale = STEP_SCALE - i32::from(map.has_roads());
    let max_f = if max_cost >= (1 << KEY_BITS) / (STEP_SCALE + 1) {
        (1 << KEY_BITS) - 1
    } else {
        max_cost * (STEP_SCALE + 1)
    };
    let scaled = |ai: usize, bi: usize, dir: usize| {
        cost(ai, bi, dir).map(|c| {
            c * STEP_SCALE - i32::from(map.tiles[bi].is_road())
                + i32::from(map.tiles[bi].terrain == crate::types::Terrain::Coast)
        })
    };
    run_search_indexed(map, from, to, start, goal, &scaled, hscale, max_f)
}

/// Edge-cost callback for indexed A* (`Scratch::search_indexed`), allowing hot callers to use
/// concrete `#[inline(always)]` structs so edge pricing inlines directly into the neighbor loop.
pub trait IndexedCost {
    fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32>;
}

impl<F: Fn(usize, usize, usize) -> Option<i32>> IndexedCost for F {
    #[inline(always)]
    fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
        self(ai, bi, dir)
    }
}

/// Connected-component terrain cache for one `&Map` (built lazily once per turn in
/// `rules::units::apply_unit_orders` so multi-order turns never re-scan `map.tiles`).
pub struct TerrainRegions {
    width: i32,
    height: i32,
    classes: Vec<u8>,
    land: Vec<u32>,
    embark: Vec<u32>,
}

impl TerrainRegions {
    pub fn new(map: &Map) -> Self {
        let classes = map.tiles.iter().map(terrain_class).collect();
        Self {
            width: map.width,
            height: map.height,
            classes,
            land: Vec::new(),
            embark: Vec::new(),
        }
    }

    /// Whether `to` is reachable from `from` over passable terrain (`Terrain::move_cost().is_some()`,
    /// plus `Terrain::Coast` when `can_embark`), matching `find_path_by_index`.
    pub fn connected(&mut self, map: &Map, from: Hex, to: Hex, can_embark: bool) -> bool {
        let (Some(start), Some(goal)) = (map.index(from), map.index(to)) else {
            return false;
        };
        if start == goal {
            return true;
        }
        let goal_cls = self.classes[goal];
        if goal_cls == 0 || (goal_cls == 2 && !can_embark) {
            return false;
        }
        if from.distance(to) == 1 {
            return true;
        }
        let regions = if can_embark {
            if self.embark.is_empty() {
                build_terrain_regions(
                    self.width,
                    self.height,
                    &self.classes,
                    true,
                    &mut self.embark,
                );
            }
            &self.embark
        } else {
            if self.land.is_empty() {
                build_terrain_regions(
                    self.width,
                    self.height,
                    &self.classes,
                    false,
                    &mut self.land,
                );
            }
            &self.land
        };
        let goal_reg = regions[goal];
        if goal_reg == 0 {
            return false;
        }
        let start_reg = regions[start];
        if start_reg != 0 {
            return start_reg == goal_reg;
        }
        // `find_path_by_index` only checks destination passability (`bi`), so a unit standing
        // on an impassable tile (e.g. Coast without embark) can still step out onto a neighbor.
        from.neighbors()
            .into_iter()
            .any(|nb| map.index(nb).is_some_and(|ni| regions[ni] == goal_reg))
    }
}

#[inline(always)]
fn terrain_class(t: &crate::state::Tile) -> u8 {
    if t.terrain == crate::types::Terrain::Coast {
        2
    } else if t.terrain.move_cost().is_some() {
        1
    } else {
        0
    }
}

fn build_terrain_regions(
    width: i32,
    height: i32,
    classes: &[u8],
    allow_coast: bool,
    out: &mut Vec<u32>,
) {
    let n = classes.len();
    out.clear();
    out.resize(n, 0);
    let w = width as usize;
    let h = height as usize;
    let passable = |c: u8| c == 1 || (allow_coast && c == 2);
    let mut stack = Vec::new();
    for start in 0..n {
        if out[start] != 0 || !passable(classes[start]) {
            continue;
        }
        let label = (start as u32) + 1;
        out[start] = label;
        stack.clear();
        stack.push(start);
        while let Some(i) = stack.pop() {
            let row = i / w;
            let col = i - row * w;
            let parity = row & 1;
            if col > 0 {
                let j = i - 1;
                if out[j] == 0 && passable(classes[j]) {
                    out[j] = label;
                    stack.push(j);
                }
            }
            if col + 1 < w {
                let j = i + 1;
                if out[j] == 0 && passable(classes[j]) {
                    out[j] = label;
                    stack.push(j);
                }
            }
            if row > 0 {
                let up = i - w;
                let left_col = col + parity;
                if left_col > 0 {
                    let j = up + parity - 1;
                    if out[j] == 0 && passable(classes[j]) {
                        out[j] = label;
                        stack.push(j);
                    }
                }
                if left_col < w {
                    let j = up + parity;
                    if out[j] == 0 && passable(classes[j]) {
                        out[j] = label;
                        stack.push(j);
                    }
                }
            }
            if row + 1 < h {
                let down = i + w;
                let left_col = col + parity;
                if left_col > 0 {
                    let j = down + parity - 1;
                    if out[j] == 0 && passable(classes[j]) {
                        out[j] = label;
                        stack.push(j);
                    }
                }
                if left_col < w {
                    let j = down + parity;
                    if out[j] == 0 && passable(classes[j]) {
                        out[j] = label;
                        stack.push(j);
                    }
                }
            }
        }
    }
}

#[inline]
fn grid_index(width: i32, height: i32, hex: Hex) -> Option<usize> {
    let (c, r) = hex.to_offset();
    (c >= 0 && r >= 0 && c < width && r < height).then(|| (r * width + c) as usize)
}

#[inline]
fn grid_hex_at(width: i32, i: usize) -> Hex {
    Hex::from_offset(i as i32 % width, i as i32 / width)
}

/// Like [`find_path_by_index_dir_within`], taking a caller-supplied pre-scaled edge cost
/// (`c * STEP_SCALE - is_road(bi) + is_coast(bi)`), so callers with a compact L1 tile table avoid
/// reading `map.tiles[bi]` inside the A* inner loop.
pub fn find_path_by_scaled_dir_within(
    map: &Map,
    from: Hex,
    to: Hex,
    max_cost: i32,
    scaled: impl Fn(usize, usize, usize) -> Option<i32>,
) -> Option<Vec<Hex>> {
    find_path_on_grid_scaled_dir_within_cost(
        map.width,
        map.height,
        map.has_roads(),
        from,
        to,
        max_cost,
        &scaled,
    )
}

/// Grid-dimension counterpart of [`find_path_by_scaled_dir_within`] using [`IndexedCost`] so
/// callers backed by a packed L1 tile table need neither allocate a `Map` nor go through an
/// uninlined closure call per neighbor edge.
#[allow(clippy::too_many_arguments)]
pub fn find_path_on_grid_scaled_dir_within_cost<C: IndexedCost>(
    width: i32,
    height: i32,
    has_roads: bool,
    from: Hex,
    to: Hex,
    max_cost: i32,
    scaled: &C,
) -> Option<Vec<Hex>> {
    if from == to {
        return Some(Vec::new());
    }
    if max_cost <= 0 {
        return None;
    }
    let goal = grid_index(width, height, to)?;
    let start = grid_index(width, height, from)?;
    if let Some(dir) = from.direction_to(to)
        && let Some(s) = scaled.edge_cost(start, goal, dir)
        && s <= STEP_SCALE + 1
    {
        return Some(vec![to]);
    }
    let hscale = STEP_SCALE - i32::from(has_roads);
    let max_f = if max_cost >= (1 << KEY_BITS) / (STEP_SCALE + 1) {
        (1 << KEY_BITS) - 1
    } else {
        max_cost * (STEP_SCALE + 1)
    };
    run_search_indexed_grid(width, height, from, to, start, goal, scaled, hscale, max_f)
}

/// Cost scale for tie-breaking (road preference and land-over-Coast preference): more than any
/// sensible path length.
pub const STEP_SCALE: i32 = 256;

fn run_search(
    map: &Map,
    from: Hex,
    to: Hex,
    start: usize,
    goal: usize,
    cost: &impl Fn(usize, usize, Hex, Hex) -> Option<i32>,
    hscale: i32,
) -> Option<Vec<Hex>> {
    let fast = SEARCH.with(|cache| {
        let mut cache = cache.try_borrow_mut().ok()?;
        cache
            .slot_for_dims(map.width, map.height, map.len())
            .search(map, (from, to), (start, goal), cost, hscale)
    });
    let path = match fast {
        Some(path) => path,
        None => search_generic(map, from, to, start, goal, cost, hscale),
    };
    debug_assert_eq!(
        path,
        search_generic(map, from, to, start, goal, cost, hscale),
        "packed A* from {from:?} to {to:?}"
    );
    path
}

#[allow(clippy::too_many_arguments)]
fn run_search_indexed<C: IndexedCost>(
    map: &Map,
    from: Hex,
    to: Hex,
    start: usize,
    goal: usize,
    cost: &C,
    hscale: i32,
    max_f: i32,
) -> Option<Vec<Hex>> {
    run_search_indexed_grid(
        map.width, map.height, from, to, start, goal, cost, hscale, max_f,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_search_indexed_grid<C: IndexedCost>(
    width: i32,
    height: i32,
    from: Hex,
    to: Hex,
    start: usize,
    goal: usize,
    cost: &C,
    hscale: i32,
    max_f: i32,
) -> Option<Vec<Hex>> {
    let n = (width.max(0) as usize).saturating_mul(height.max(0) as usize);
    let fast = SEARCH.with(|cache| {
        let mut cache = cache.try_borrow_mut().ok()?;
        cache.slot_for_dims(width, height, n).search_indexed(
            width,
            height,
            (from, to),
            (start, goal),
            cost,
            hscale,
            max_f,
        )
    });
    let path = match fast {
        Some(path) => path,
        None => {
            if !to.neighbors().into_iter().enumerate().any(|(d, h)| {
                grid_index(width, height, h)
                    .is_some_and(|hi| cost.edge_cost(hi, goal, (d + 3) % 6).is_some())
            }) {
                return None;
            }
            search_generic_grid(
                width,
                height,
                from,
                to,
                start,
                goal,
                &|ai, bi, a, b| cost.edge_cost(ai, bi, a.direction_to(b).expect("adjacent")),
                hscale,
            )
        }
    };
    if max_f >= (1 << KEY_BITS) - 1 {
        debug_assert_eq!(
            path,
            search_generic_grid(
                width,
                height,
                from,
                to,
                start,
                goal,
                &|ai, bi, a, b| cost.edge_cost(ai, bi, a.direction_to(b).expect("adjacent")),
                hscale
            ),
            "packed indexed A* from {from:?} to {to:?}"
        );
    }
    path
}

/// The reference A*: the order `Scratch::search` reproduces exactly.
fn search_generic(
    map: &Map,
    from: Hex,
    to: Hex,
    start: usize,
    goal: usize,
    cost: &impl Fn(usize, usize, Hex, Hex) -> Option<i32>,
    hscale: i32,
) -> Option<Vec<Hex>> {
    search_generic_grid(map.width, map.height, from, to, start, goal, cost, hscale)
}

#[allow(clippy::too_many_arguments)]
fn search_generic_grid(
    width: i32,
    height: i32,
    from: Hex,
    to: Hex,
    start: usize,
    goal: usize,
    cost: &impl Fn(usize, usize, Hex, Hex) -> Option<i32>,
    hscale: i32,
) -> Option<Vec<Hex>> {
    let n = (width.max(0) as usize) * (height.max(0) as usize);
    let mut g = vec![i32::MAX; n];
    let mut prev = vec![usize::MAX; n];
    let mut open = BinaryHeap::new();
    g[start] = 0;
    open.push(Reverse((from.distance(to) * hscale, 0, from)));

    while let Some(Reverse((_, cur_g, cur))) = open.pop() {
        let ci = grid_index(width, height, cur).expect("on map");
        if ci == goal {
            let mut path = vec![to];
            let mut i = goal;
            while prev[i] != start {
                i = prev[i];
                path.push(grid_hex_at(width, i));
            }
            path.reverse();
            return Some(path);
        }
        if cur_g > g[ci] {
            continue;
        }
        for nb in cur.neighbors() {
            let Some(ni) = grid_index(width, height, nb) else {
                continue;
            };
            let Some(step) = cost(ci, ni, cur, nb) else {
                continue;
            };
            let ng = cur_g + step;
            if ng < g[ni] {
                g[ni] = ng;
                prev[ni] = ci;
                open.push(Reverse((ng + nb.distance(to) * hscale, ng, nb)));
            }
        }
    }
    None
}

/// Two-slot LRU cache of A* scratch tables so alternating between the full map and a local
/// tactical arena (e.g. `joint_tactics` 11x12 cutout) never rebuilds neighbor/rank tables.
#[derive(Default)]
struct ScratchCache {
    slots: [Scratch; 2],
    mru: usize,
}

impl ScratchCache {
    #[inline]
    fn slot_for_dims(&mut self, width: i32, height: i32, n: usize) -> &mut Scratch {
        if self.slots[self.mru].matches_dims(width, height, n) {
            return &mut self.slots[self.mru];
        }
        let other = 1 - self.mru;
        self.mru = other;
        &mut self.slots[other]
    }
}

thread_local! {
    /// This thread's A* buffers, reused across searches (`Scratch::search`).
    static SEARCH: std::cell::RefCell<ScratchCache> = std::cell::RefCell::new(ScratchCache::default());
}

/// Bits of a packed open-list key: f (16) | g (16) | rank (16) | tile index (16).
/// Since `rank` is a bijection with tile index `ci`, `(f, g, rank, ci)` orders identically
/// to `(f, g, hex)` while allowing O(1) index extraction on `pop()` with no lookup table.
const KEY_BITS: u32 = 16;

#[derive(Clone, Copy, Default)]
struct SearchNode {
    stamp: u32,
    g: i32,
    prev: u16,
    rank: u16,
    q: i16,
    r: i16,
}

/// Compact binary min-heap of packed `u64` keys with early-stopping top-down sift.
#[derive(Default)]
struct MinHeapU64 {
    data: Vec<u64>,
}

impl MinHeapU64 {
    #[inline(always)]
    fn clear(&mut self) {
        self.data.clear();
    }

    #[inline(always)]
    fn peek(&self) -> Option<u64> {
        self.data.first().copied()
    }

    #[inline(always)]
    fn push(&mut self, val: u64) {
        let mut i = self.data.len();
        self.data.push(val);
        while i > 0 {
            let p = (i - 1) >> 1;
            let pv = self.data[p];
            if val >= pv {
                break;
            }
            self.data[i] = pv;
            i = p;
        }
        self.data[i] = val;
    }

    #[inline(always)]
    fn pop(&mut self) -> Option<u64> {
        let last = self.data.pop()?;
        if self.data.is_empty() {
            return Some(last);
        }
        let min = self.data[0];
        let len = self.data.len();
        // Floyd's bottom-up sift: one comparison per level down to a leaf, then sift `last` up.
        let mut hole = 0usize;
        let half = len >> 1;
        while hole < half {
            let mut c = (hole << 1) + 1;
            let r = c + 1;
            if r < len && self.data[r] < self.data[c] {
                c = r;
            }
            self.data[hole] = self.data[c];
            hole = c;
        }
        while hole > 0 {
            let p = (hole - 1) >> 1;
            let pv = self.data[p];
            if last >= pv {
                break;
            }
            self.data[hole] = pv;
            hole = p;
        }
        self.data[hole] = last;
        Some(min)
    }
}

/// A* buffers for one map size: per-tile costs, parents and static hex/rank metadata packed
/// into one 16-byte `SearchNode` per tile (stamped by search so only reached tiles are touched),
/// a neighbour table, and a reusable min-heap of packed keys.
#[derive(Default)]
struct Scratch {
    width: i32,
    height: i32,
    /// Neighbour tile index per tile and direction (`Hex::neighbors` order); u16::MAX off map.
    neighbors: Vec<[u16; 6]>,
    /// Per-tile search state + static `(rank, q, r)` packed into 16 bytes (4 per cache line).
    nodes: Vec<SearchNode>,
    epoch: u32,
    open: MinHeapU64,
    bfs_queue: Vec<usize>,
}

impl Scratch {
    #[inline]
    fn matches_dims(&self, width: i32, height: i32, n: usize) -> bool {
        self.width == width && self.height == height && self.nodes.len() == n
    }

    fn prepare_dims(&mut self, width: i32, height: i32) -> bool {
        if width <= 0 || height <= 0 || width > i16::MAX as i32 / 2 || height > i16::MAX as i32 / 2
        {
            return false;
        }
        let n = (width as usize) * (height as usize);
        if n >= u16::MAX as usize {
            return false;
        }
        if !self.matches_dims(width, height, n) {
            self.width = width;
            self.height = height;
            let hexes: Vec<Hex> = (0..n).map(|i| grid_hex_at(width, i)).collect();
            self.neighbors = hexes
                .iter()
                .map(|h| {
                    let nb = h.neighbors();
                    std::array::from_fn(|d| {
                        grid_index(width, height, nb[d]).map_or(u16::MAX, |i| i as u16)
                    })
                })
                .collect();
            let mut order: Vec<u16> = (0..n as u16).collect();
            order.sort_by_key(|&i| hexes[i as usize]);
            self.nodes = hexes
                .into_iter()
                .map(|hex| SearchNode {
                    stamp: 0,
                    g: 0,
                    prev: 0,
                    rank: 0,
                    q: hex.q as i16,
                    r: hex.r as i16,
                })
                .collect();
            for (r, &i) in order.iter().enumerate() {
                self.nodes[i as usize].rank = r as u16;
            }
            self.epoch = 0;
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            for node in &mut self.nodes {
                node.stamp = 0;
            }
            self.epoch = 1;
        }
        self.open.clear();
        true
    }

    /// `search_generic`, with every open-list entry packed into one integer that sorts the
    /// same way ((f, g, hex) ascending). None when the map or a cost doesn't fit the packing;
    /// the caller then runs `search_generic`.
    fn search(
        &mut self,
        map: &Map,
        (from, to): (Hex, Hex),
        (start, goal): (usize, usize),
        cost: &impl Fn(usize, usize, Hex, Hex) -> Option<i32>,
        hscale: i32,
    ) -> Option<Option<Vec<Hex>>> {
        if map.len() != (map.width.max(0) as usize) * (map.height.max(0) as usize)
            || !self.prepare_dims(map.width, map.height)
        {
            return None;
        }
        const LIMIT: i32 = 1 << KEY_BITS;
        let pack = |f: i32, g: i32, rank: u16, idx: usize| -> u64 {
            ((f as u64) << 48) | ((g as u64) << 32) | (u64::from(rank) << 16) | (idx as u64)
        };
        let epoch = self.epoch;
        let h0 = from.distance(to).saturating_mul(hscale);
        if h0 >= LIMIT {
            return None;
        }
        let to_q = to.q;
        let to_r = to.r;
        self.nodes[start].stamp = epoch;
        self.nodes[start].g = 0;
        let start_rank = self.nodes[start].rank;
        let min_step = (STEP_SCALE - 1).min(hscale);
        let mut cur_key = pack(h0, 0, start_rank, start);
        loop {
            let ci = (cur_key & 0xFFFF) as usize;
            let cur_g = ((cur_key >> 32) & 0xFFFF) as i32;
            if ci == goal {
                let mut path = vec![to];
                let mut i = goal;
                while self.nodes[i].prev as usize != start {
                    i = self.nodes[i].prev as usize;
                    let n = self.nodes[i];
                    path.push(Hex::new(i32::from(n.q), i32::from(n.r)));
                }
                path.reverse();
                return Some(Some(path));
            }
            let cur_node = self.nodes[ci];
            let mut best_new = u64::MAX;
            // Stamped this search: an entry is only pushed after its tile's g is set.
            if cur_g <= cur_node.g {
                let cur = Hex::new(i32::from(cur_node.q), i32::from(cur_node.r));
                let min_ng = cur_g + min_step;
                let nbs = self.neighbors[ci];
                for ni in nbs {
                    if ni == u16::MAX {
                        continue;
                    }
                    let ni = ni as usize;
                    let prev_node = self.nodes[ni];
                    if prev_node.stamp == epoch && min_ng >= prev_node.g {
                        continue;
                    }
                    let nb_hex = Hex::new(i32::from(prev_node.q), i32::from(prev_node.r));
                    let Some(step) = cost(ci, ni, cur, nb_hex) else {
                        continue;
                    };
                    debug_assert!(
                        step >= min_step,
                        "A* edge cost {step} below min_step {min_step}"
                    );
                    let ng = cur_g + step;
                    if prev_node.stamp != epoch || ng < prev_node.g {
                        let dq = i32::from(prev_node.q) - to_q;
                        let dr = i32::from(prev_node.r) - to_r;
                        let dist = (dq.abs() + dr.abs() + (dq + dr).abs()) >> 1;
                        let f = ng.saturating_add(dist.saturating_mul(hscale));
                        if !(0..LIMIT).contains(&ng) || !(0..LIMIT).contains(&f) {
                            return None;
                        }
                        let node = &mut self.nodes[ni];
                        node.stamp = epoch;
                        node.g = ng;
                        node.prev = ci as u16;
                        let key = pack(f, ng, prev_node.rank, ni);
                        if key < best_new {
                            if best_new != u64::MAX {
                                self.open.push(best_new);
                            }
                            best_new = key;
                        } else {
                            self.open.push(key);
                        }
                    }
                }
            }
            if best_new != u64::MAX {
                if self.open.peek().is_none_or(|top| best_new < top) {
                    cur_key = best_new;
                    continue;
                }
                self.open.push(best_new);
            }
            let Some(next) = self.open.pop() else {
                break;
            };
            cur_key = next;
        }
        Some(None)
    }

    /// Indexed counterpart of [`Self::search`]: touches a single 16-byte `SearchNode` per
    /// neighbor, passes neighbor direction `0..6` directly to `cost`, and uses precomputed
    /// `neighbors[goal]` to reject unreachable goals before expanding.
    #[allow(clippy::too_many_arguments)]
    fn search_indexed<C: IndexedCost>(
        &mut self,
        width: i32,
        height: i32,
        (from, to): (Hex, Hex),
        (start, goal): (usize, usize),
        cost: &C,
        hscale: i32,
        max_f: i32,
    ) -> Option<Option<Vec<Hex>>> {
        if !self.prepare_dims(width, height) {
            return None;
        }
        const LIMIT: i32 = 1 << KEY_BITS;
        let min_step = (STEP_SCALE - 1).min(hscale);
        let start_nbs = self.neighbors[start];
        if let Some(d) = start_nbs.iter().position(|&n| n as usize == goal)
            && let Some(step) = cost.edge_cost(start, goal, d)
            && step < min_step.saturating_mul(2)
            && step <= max_f
            && (0..LIMIT).contains(&step)
        {
            return Some(Some(vec![to]));
        }
        let h0 = from.distance(to).saturating_mul(hscale);
        if h0 >= LIMIT {
            return None;
        }
        if h0 > max_f {
            return Some(None);
        }
        let goal_nbs = self.neighbors[goal];
        if !goal_nbs.into_iter().enumerate().any(|(d, hi)| {
            hi != u16::MAX && cost.edge_cost(hi as usize, goal, (d + 3) % 6).is_some()
        }) {
            return Some(None);
        }
        let pack = |f: i32, g: i32, rank: u16, idx: usize| -> u64 {
            ((f as u64) << 48) | ((g as u64) << 32) | (u64::from(rank) << 16) | (idx as u64)
        };
        let epoch = self.epoch;
        let to_q = to.q;
        let to_r = to.r;
        self.nodes[start].stamp = epoch;
        self.nodes[start].g = 0;
        let start_rank = self.nodes[start].rank;
        let mut cur_key = pack(h0, 0, start_rank, start);
        loop {
            let ci = (cur_key & 0xFFFF) as usize;
            let cur_g = ((cur_key >> 32) & 0xFFFF) as i32;
            if ci == goal {
                let mut path = vec![to];
                let mut i = goal;
                while self.nodes[i].prev as usize != start {
                    i = self.nodes[i].prev as usize;
                    let n = self.nodes[i];
                    path.push(Hex::new(i32::from(n.q), i32::from(n.r)));
                }
                path.reverse();
                return Some(Some(path));
            }
            let mut best_new = u64::MAX;
            if cur_g <= self.nodes[ci].g {
                let nbs = self.neighbors[ci];
                let min_ng = cur_g + min_step;
                for (d, ni) in nbs.into_iter().enumerate() {
                    if ni == u16::MAX {
                        continue;
                    }
                    let ni = ni as usize;
                    let node = &mut self.nodes[ni];
                    if node.stamp == epoch && min_ng >= node.g {
                        continue;
                    }
                    let Some(step) = cost.edge_cost(ci, ni, d) else {
                        continue;
                    };
                    debug_assert!(
                        step >= min_step,
                        "A* edge cost {step} below min_step {min_step}"
                    );
                    let ng = cur_g + step;
                    if node.stamp != epoch || ng < node.g {
                        let dq = i32::from(node.q) - to_q;
                        let dr = i32::from(node.r) - to_r;
                        let dist = (dq.abs() + dr.abs() + (dq + dr).abs()) >> 1;
                        let f = ng.saturating_add(dist.saturating_mul(hscale));
                        if !(0..LIMIT).contains(&ng) || !(0..LIMIT).contains(&f) {
                            return None;
                        }
                        if f > max_f {
                            continue;
                        }
                        node.stamp = epoch;
                        node.g = ng;
                        node.prev = ci as u16;
                        let key = pack(f, ng, node.rank, ni);
                        if key < best_new {
                            if best_new != u64::MAX {
                                self.open.push(best_new);
                            }
                            best_new = key;
                        } else {
                            self.open.push(key);
                        }
                    }
                }
            }
            if best_new != u64::MAX {
                if self.open.peek().is_none_or(|top| best_new < top) {
                    cur_key = best_new;
                    continue;
                }
                self.open.push(best_new);
            }
            let Some(next) = self.open.pop() else {
                break;
            };
            cur_key = next;
        }
        Some(None)
    }

    fn exit_distances(
        &mut self,
        width: i32,
        height: i32,
        passable: &impl Fn(usize) -> bool,
        open: &impl Fn(usize) -> bool,
        city: &impl Fn(usize) -> bool,
    ) -> Option<Vec<i32>> {
        if !self.prepare_dims(width, height) {
            return None;
        }
        let n = self.nodes.len();
        let mut distances = vec![i32::MAX; n];
        self.bfs_queue.clear();
        for (i, distance) in distances.iter_mut().enumerate() {
            if passable(i) && open(i) {
                *distance = 0;
                self.bfs_queue.push(i);
            }
        }
        let mut head = 0usize;
        while head < self.bfs_queue.len() {
            let ci = self.bfs_queue[head];
            head += 1;
            let next = distances[ci] + 1;
            for ni in self.neighbors[ci] {
                if ni == u16::MAX {
                    continue;
                }
                let ni = ni as usize;
                if next < distances[ni] && passable(ni) && !city(ni) {
                    distances[ni] = next;
                    self.bfs_queue.push(ni);
                }
            }
        }
        Some(distances)
    }
}

/// Grid-indexed counterpart of [`exit_distances_with_passable`]: reuses `Scratch`'s precomputed
/// neighbour table and flat BFS queue, avoiding `Hex::neighbors` and `Map::index` inside the flood.
pub fn exit_distances_on_grid(
    width: i32,
    height: i32,
    passable: impl Fn(usize) -> bool,
    open: impl Fn(usize) -> bool,
    city: impl Fn(usize) -> bool,
) -> Vec<i32> {
    let n = (width.max(0) as usize).saturating_mul(height.max(0) as usize);
    let fast = SEARCH.with(|cache| {
        let mut cache = cache.try_borrow_mut().ok()?;
        cache
            .slot_for_dims(width, height, n)
            .exit_distances(width, height, &passable, &open, &city)
    });
    if let Some(distances) = fast {
        return distances;
    }
    let mut distances = vec![i32::MAX; n];
    let mut queue = Vec::with_capacity(n);
    for (i, distance) in distances.iter_mut().enumerate() {
        if passable(i) && open(i) {
            *distance = 0;
            queue.push(i);
        }
    }
    let mut head = 0usize;
    while head < queue.len() {
        let ci = queue[head];
        head += 1;
        let h = grid_hex_at(width, ci);
        let next = distances[ci] + 1;
        for nb in h.neighbors() {
            if let Some(ni) = grid_index(width, height, nb)
                && next < distances[ni]
                && passable(ni)
                && !city(ni)
            {
                distances[ni] = next;
                queue.push(ni);
            }
        }
    }
    distances
}

/// Minimum number of passable steps to any legally enterable tile, ignoring units.
/// Using steps (not movement points) makes every egress order visibly approach an exit.
pub fn exit_distances(map: &Map, open: impl Fn(Hex) -> bool) -> Vec<i32> {
    exit_distances_around(map, open, |_| false)
}

/// `exit_distances` where a closed tile that `city` calls a city centre is a wall, not a
/// stepping stone: nobody walks into a foreign city at Peace, so no egress route runs through
/// one (`Map` has no city centres: callers pass `GameState::city_at` or the view's known
/// cities). Open city tiles are exits already, whatever `city` says.
pub fn exit_distances_around(
    map: &Map,
    open: impl Fn(Hex) -> bool,
    city: impl Fn(Hex) -> bool,
) -> Vec<i32> {
    exit_distances_with_passable(map, |h| map.move_cost(h).is_some(), open, city)
}

/// `exit_distances_around` with an explicit passability predicate (e.g. allowing Coast tiles
/// for an empire that knows `Currency`).
pub fn exit_distances_with_passable(
    map: &Map,
    passable: impl Fn(Hex) -> bool,
    open: impl Fn(Hex) -> bool,
    city: impl Fn(Hex) -> bool,
) -> Vec<i32> {
    use std::collections::VecDeque;
    let mut distances = vec![i32::MAX; map.len()];
    let mut queue = VecDeque::new();
    for (i, distance) in distances.iter_mut().enumerate() {
        let h = map.hex_at(i);
        if passable(h) && open(h) {
            *distance = 0;
            queue.push_back((i, h));
        }
    }
    while let Some((ci, h)) = queue.pop_front() {
        let next = distances[ci] + 1;
        for nb in h.neighbors() {
            if let Some(i) = map.index(nb)
                && next < distances[i]
                && passable(nb)
                && !city(nb)
            {
                distances[i] = next;
                queue.push_back((i, nb));
            }
        }
    }
    distances
}

pub fn border_step(
    map: &Map,
    from: Hex,
    to: Hex,
    open: impl Fn(Hex) -> bool,
    exits: Option<&[i32]>,
) -> bool {
    if open(to) {
        return true;
    }
    if open(from) {
        return false;
    }
    exits.is_some_and(|d| match (map.index(from), map.index(to)) {
        (Some(a), Some(b)) => d[b] < d[a],
        _ => false,
    })
}

/// The landing of a hop across friends: when `path` starts on a `crossable` tile (a friend of
/// the mover's class that stays put), the index of the first tile after the run of crossable
/// tiles. None when the path does not start on one, or the run reaches the goal (a unit never
/// ends a move on a friend, so there is nothing to land on).
pub fn crossing_end(path: &[Hex], crossable: impl Fn(Hex) -> bool) -> Option<usize> {
    let run = path.iter().take_while(|h| crossable(**h)).count();
    (run > 0 && run < path.len()).then_some(run)
}

/// The hop a unit makes when its route starts across friends that stay put: it passes them in
/// one move and lands on the first tile beyond, paying every tile it crossed. Returns the
/// landing and the total cost, or None when the route does not start on a crossable tile (or
/// ends on one: the goal itself is never crossed).
pub fn hop(
    path: &[Hex],
    from: Hex,
    cost: impl Fn(Hex, Hex) -> Option<i32>,
    crossable: impl Fn(Hex) -> bool,
) -> Option<(Hex, i32)> {
    let end = crossing_end(path, crossable)?;
    let mut prev = from;
    let mut total = 0;
    for &h in &path[..=end] {
        total += cost(prev, h)?;
        prev = h;
    }
    Some((path[end], total))
}

/// Turns needed to walk `path` under the engine's step rule (`rules::movement::can_step`):
/// a step needs moves ≥ its cost, except that a unit at full moves may always take one step.
/// A hop across crossable friends (`hop`) is one atomic move that needs moves ≥ its whole cost:
/// short of that the unit waits for the next turn. Mirrored by `app/src/path.ts:pathTurns`.
pub fn path_turns(
    path: &[Hex],
    mut step_cost: impl FnMut(Hex) -> i32,
    start: (Hex, i32, i32),
    on_road: impl Fn(Hex) -> bool,
    crossable: impl Fn(Hex) -> bool,
) -> i32 {
    path_turns_by_step(path, |_, h| step_cost(h), start, on_road, crossable)
}

/// Edge-aware `path_turns`, passing `(prev, next)` to `step_cost` so river crossings are priced.
pub fn path_turns_by_step(
    path: &[Hex],
    mut step_cost: impl FnMut(Hex, Hex) -> i32,
    (from, moves_left, max_moves): (Hex, i32, i32),
    on_road: impl Fn(Hex) -> bool,
    crossable: impl Fn(Hex) -> bool,
) -> i32 {
    let mut turns = 1;
    let mut moves = moves_left;
    let mut at = from;
    let mut i = 0;
    while i < path.len() {
        let end = crossing_end(&path[i..], &crossable).map_or(i, |k| i + k);
        let mut prev = at;
        let mut cost = 0;
        for &h in &path[i..=end] {
            cost += step_cost(prev, h);
            prev = h;
        }
        let affordable = if end == i {
            crate::rules::movement::can_step(moves, max_moves, cost)
        } else {
            moves >= cost
        };
        if !affordable {
            turns += 1;
            // A unit that starts its turn on a road has +1 move (`rules::units::reset_turn`).
            moves = max_moves + i32::from(on_road(at));
        }
        moves = (moves - cost).max(0);
        at = path[end];
        i = end + 1;
    }
    turns
}

/// How friendly occupancy shapes a land route. The one costing used by movement resolution
/// (`rules::movement::next_step`), the AI's movement preflight (`legatum_ai::movement`) and,
/// mirrored, the client preview and mock (`app/src/path.ts:routeAroundFriends`).
///
/// - `blocked` tiles are never entered on the way (the goal itself is always allowed): hostile
///   or neutral occupants. Pass the answer for the goal too: a crossing
///   cannot land on a blocked goal.
/// - `passable` tiles hold a friend of the same class that stays put this turn (parked, out of
///   moves, or attacking from where it stands). A unit passes through them but never ends its
///   move on one (Civ 6, user 2026-10-21): `hop` crosses the whole run in one move and lands
///   on the first tile beyond, paying for every tile. A crossing is only planned where that
///   landing exists (not a blocked goal, not the end of the route) and the unit can pay for it
///   in one turn (`crossing_faults`); otherwise the first tile of the run is a wall for that
///   search.
/// - `waiting` is the part of `passable` that clears on a later turn: a friend out of moves
///   for now that still has a destination. When its crossing cannot be made (a friend that sits
///   on hills, a landing dearer than the unit's moves) the unit waits behind it, and walks
///   round only if the way round takes fewer turns (playtest 8.6, turn 77: a follower turned
///   back for a friend that moved on next turn).
/// - `risky` tiles hold a friend of the same class with a move out this turn. Following it
///   works when it leaves first (friendly chains move together), but its step may fail, so a
///   route that avoids every risky tile wins whenever it arrives in as few turns.
/// - `reserved` tiles are claimed by a lower-id friend in this round. Entering one waits a
///   movement round under the ordinary claim rules, without spending moves. Prefer following
///   it when that still arrives in no more turns than a route avoiding the reservation.
/// - The route through friends that stay wins unless walking round them arrives in fewer
///   turns (a hop that does not fit the moves left waits for the next turn: `path_turns`).
/// - With no route around the blocked tiles at all, the plain terrain route is returned: the
///   unit waits in a choke behind whatever blocks it rather than losing its destination.
///
/// Deterministic: every search breaks ties on hex order.
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(Hex, Hex) -> Option<i32>,
    blocked: impl Fn(Hex) -> bool,
    passable: impl Fn(Hex) -> bool,
    waiting: impl Fn(Hex) -> bool,
    risky: impl Fn(Hex) -> bool,
    (moves_left, max_moves): (i32, i32),
    reserved: impl Fn(Hex) -> bool,
) -> Option<Vec<Hex>> {
    route_around_friends_indexed(
        map,
        from,
        to,
        |ai, bi| cost(map.hex_at(ai), map.hex_at(bi)),
        |i| blocked(map.hex_at(i)),
        |i| passable(map.hex_at(i)),
        |i| waiting(map.hex_at(i)),
        |i| risky(map.hex_at(i)),
        (moves_left, max_moves),
        |i| reserved(map.hex_at(i)),
    )
}

/// Index-based counterpart of [`route_around_friends`]: every tile predicate and step cost
/// receives map tile indices directly instead of converting `Hex` on each A* edge.
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends_indexed(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(usize, usize) -> Option<i32>,
    blocked: impl Fn(usize) -> bool,
    passable: impl Fn(usize) -> bool,
    waiting: impl Fn(usize) -> bool,
    risky: impl Fn(usize) -> bool,
    (moves_left, max_moves): (i32, i32),
    reserved: impl Fn(usize) -> bool,
) -> Option<Vec<Hex>> {
    route_around_friends_indexed_dir(
        map,
        from,
        to,
        |ai, bi, _| cost(ai, bi),
        blocked,
        passable,
        waiting,
        risky,
        (moves_left, max_moves),
        reserved,
    )
}

/// Direction-aware counterpart of [`route_around_friends_indexed`]: `cost` receives
/// `(from_idx, to_idx, dir)` where `dir` is the `Hex::neighbors` direction (`0..6`).
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends_indexed_dir(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(usize, usize, usize) -> Option<i32>,
    blocked: impl Fn(usize) -> bool,
    passable: impl Fn(usize) -> bool,
    waiting: impl Fn(usize) -> bool,
    risky: impl Fn(usize) -> bool,
    (moves_left, max_moves): (i32, i32),
    reserved: impl Fn(usize) -> bool,
) -> Option<Vec<Hex>> {
    route_around_friends_scaled_dir(
        map,
        from,
        to,
        cost,
        |bi| {
            let t = &map.tiles[bi];
            (t.is_road(), t.terrain == crate::types::Terrain::Coast)
        },
        blocked,
        passable,
        waiting,
        risky,
        (moves_left, max_moves),
        reserved,
    )
}

/// Like [`route_around_friends_indexed_dir`], taking a compact `tile_flags(idx) -> (is_road, is_coast)`
/// closure so callers with an L1-resident packed tile table avoid touching `map.tiles` inside A*.
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends_scaled_dir(
    map: &Map,
    from: Hex,
    to: Hex,
    cost: impl Fn(usize, usize, usize) -> Option<i32>,
    tile_flags: impl Fn(usize) -> (bool, bool),
    blocked: impl Fn(usize) -> bool,
    passable: impl Fn(usize) -> bool,
    waiting: impl Fn(usize) -> bool,
    risky: impl Fn(usize) -> bool,
    moves: (i32, i32),
    reserved: impl Fn(usize) -> bool,
) -> Option<Vec<Hex>> {
    route_around_friends_on_grid_scaled_dir_cost(
        map.width,
        map.height,
        map.has_roads(),
        from,
        to,
        &cost,
        tile_flags,
        blocked,
        passable,
        waiting,
        risky,
        moves,
        reserved,
    )
}

/// Grid-dimension counterpart of [`route_around_friends_scaled_dir`] taking an [`IndexedCost`]
/// struct so callers backed by a packed L1 tile table avoid both `Map` allocation and per-edge
/// closure call overhead inside `Scratch::search_indexed`.
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends_on_grid_scaled_dir_cost<C: IndexedCost>(
    width: i32,
    height: i32,
    has_roads: bool,
    from: Hex,
    to: Hex,
    cost: &C,
    tile_flags: impl Fn(usize) -> (bool, bool),
    blocked: impl Fn(usize) -> bool,
    passable: impl Fn(usize) -> bool,
    waiting: impl Fn(usize) -> bool,
    risky: impl Fn(usize) -> bool,
    (moves_left, max_moves): (i32, i32),
    reserved: impl Fn(usize) -> bool,
) -> Option<Vec<Hex>> {
    if from == to {
        return Some(Vec::new());
    }
    let to_idx = grid_index(width, height, to)?;
    let from_idx = grid_index(width, height, from)?;
    // A direct 1-cost adjacent step is always the unique shortest path (scaled cost <= 257 vs
    // >= 510 for any 2+ step path) and has no interior tiles to check for friends/risk/coast.
    if let Some(dir) = from.direction_to(to)
        && cost.edge_cost(from_idx, to_idx, dir) == Some(1)
    {
        return Some(vec![to]);
    }
    let idx = |h: Hex| grid_index(width, height, h).expect("path hex on map");
    let cost_hex = |a: Hex, b: Hex| {
        a.direction_to(b)
            .and_then(|dir| cost.edge_cost(idx(a), idx(b), dir))
    };
    let blocked_hex = |h: Hex| blocked(idx(h));
    let passable_hex = |h: Hex| passable(idx(h));
    // Only fall back to plain terrain if occupancy actually pruned a legal edge. Terrain or
    // border disconnection cannot be repaired by the same second search.
    let pruned = std::cell::Cell::new(false);

    struct AroundCost<'a, C, TF, BL, PA, RI, RE> {
        to_idx: usize,
        cross: bool,
        avoid_risky: bool,
        avoid_reserved: bool,
        avoid_coast: bool,
        walls: &'a [usize],
        pruned: &'a std::cell::Cell<bool>,
        cost: &'a C,
        tile_flags: &'a TF,
        blocked: &'a BL,
        passable: &'a PA,
        risky: &'a RI,
        reserved: &'a RE,
    }

    impl<C, TF, BL, PA, RI, RE> IndexedCost for AroundCost<'_, C, TF, BL, PA, RI, RE>
    where
        C: IndexedCost,
        TF: Fn(usize) -> (bool, bool),
        BL: Fn(usize) -> bool,
        PA: Fn(usize) -> bool,
        RI: Fn(usize) -> bool,
        RE: Fn(usize) -> bool,
    {
        #[inline(always)]
        fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
            if bi != self.to_idx {
                if self.avoid_coast && (self.tile_flags)(bi).1 {
                    return None;
                }
                let avoid = (self.blocked)(bi)
                    || (!self.cross && (self.passable)(bi))
                    || (!self.walls.is_empty() && self.walls.contains(&bi))
                    || (self.avoid_risky && (self.risky)(bi))
                    || (self.avoid_reserved && (self.reserved)(bi));
                if avoid {
                    if !self.pruned.get() && self.cost.edge_cost(ai, bi, dir).is_some() {
                        self.pruned.set(true);
                    }
                    return None;
                }
            }
            let (road, coast) = (self.tile_flags)(bi);
            self.cost
                .edge_cost(ai, bi, dir)
                .map(|c| c * STEP_SCALE - i32::from(road) + i32::from(coast))
        }
    }

    struct PlainScaledCost<'a, C, TF> {
        cost: &'a C,
        tile_flags: &'a TF,
    }

    impl<C, TF> IndexedCost for PlainScaledCost<'_, C, TF>
    where
        C: IndexedCost,
        TF: Fn(usize) -> (bool, bool),
    {
        #[inline(always)]
        fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
            let (road, coast) = (self.tile_flags)(bi);
            self.cost
                .edge_cost(ai, bi, dir)
                .map(|c| c * STEP_SCALE - i32::from(road) + i32::from(coast))
        }
    }

    // Which tiles a search treats as walls: the blocked ones; friends that stay unless
    // `cross`; the first tile of any crossing that cannot be made (unless that friend is
    // waited for); risky ones when asked. Also whether the route waits behind a friend.
    let per_turn_cost_cap = (moves_left.max(max_moves) + 2).max(4);
    let max_cost_for_turns = |turns: i32| -> i32 { turns.max(0).saturating_mul(per_turn_cost_cap) };
    let around = |cross: bool,
                  avoid_risky: bool,
                  avoid_reserved: bool,
                  avoid_coast: bool,
                  max_cost: i32,
                  used_walls: &mut bool|
     -> Option<(Vec<Hex>, bool)> {
        let mut walls: Vec<usize> = Vec::new();
        // Every retry walls a new tile, so this ends; the cap keeps a crowded route cheap.
        for _ in 0..6 {
            let edge = AroundCost {
                to_idx,
                cross,
                avoid_risky,
                avoid_reserved,
                avoid_coast,
                walls: &walls,
                pruned: &pruned,
                cost,
                tile_flags: &tile_flags,
                blocked: &blocked,
                passable: &passable,
                risky: &risky,
                reserved: &reserved,
            };
            let path = find_path_on_grid_scaled_dir_within_cost(
                width, height, has_roads, from, to, max_cost, &edge,
            )?;
            let faults = crossing_faults_with_bonus(
                &path,
                from,
                cost_hex,
                blocked_hex,
                passable_hex,
                max_moves,
                |h| i32::from(tile_flags(idx(h)).1) * crate::data::COAST_MOVES,
            );
            match faults.iter().find(|f| !waiting(idx(**f))) {
                None => return Some((path, !faults.is_empty())),
                Some(&first) => {
                    *used_walls = true;
                    walls.push(idx(first));
                }
            }
        }
        None
    };
    let walk = |p: &[Hex], waits: bool| {
        let mut prev_hex = from;
        let mut prev = idx(from);
        path_turns(
            p,
            |h| {
                let hi = idx(h);
                let c = prev_hex
                    .direction_to(h)
                    .and_then(|dir| cost.edge_cost(prev, hi, dir))
                    .unwrap_or(1);
                prev_hex = h;
                prev = hi;
                c
            },
            (from, moves_left, max_moves),
            |h| {
                let (road, coast) = tile_flags(idx(h));
                road || coast
            },
            // Waiting behind a friend is plain steps: it clears before the unit gets there.
            |h| !waits && passable(idx(h)),
        )
    };

    let mut cross = true;
    let mut used_walls = false;
    let mut found = around(true, false, false, false, i32::MAX, &mut used_walls);
    // Only retry without friend crossings if `around(true, ...)` actually hit crossing-fault
    // walls (so `around(false, ...)` can route around all friends in one shot). If the initial
    // search with zero extra walls found no path, adding more walls cannot find one either.
    if found.is_none() && used_walls {
        found = around(false, false, false, false, i32::MAX, &mut false);
        cross = false;
    }
    // Passing through friends that stay usually wins; walking round them only when that
    // arrives in fewer turns (a hop that does not fit the moves left waits a turn), or, for a
    // friend waited for, in no more turns than waiting behind it.
    let mut cached_turns: Option<i32> = None;
    if cross
        && let Some((through, waits)) = &found
        && interior(through).iter().any(|h| passable(idx(*h)))
    {
        let through_turns = walk(through, *waits);
        cached_turns = Some(through_turns);
        let target_turns = if *waits {
            through_turns
        } else {
            through_turns - 1
        };
        if target_turns >= 1
            && let Some((round, _)) = around(
                false,
                false,
                false,
                false,
                max_cost_for_turns(target_turns),
                &mut false,
            )
        {
            let round_turns = walk(&round, false);
            if round_turns <= target_turns {
                found = Some((round, false));
                cross = false;
                cached_turns = Some(round_turns);
            }
        }
    }
    let Some((mut path, mut waits)) = found else {
        return pruned
            .get()
            .then(|| {
                let plain = PlainScaledCost {
                    cost,
                    tile_flags: &tile_flags,
                };
                find_path_on_grid_scaled_dir_within_cost(
                    width,
                    height,
                    has_roads,
                    from,
                    to,
                    i32::MAX,
                    &plain,
                )
            })
            .flatten();
    };
    // A claim is temporary. The first claim can be deferred, but it consumes no movement
    // budget and the next round can follow the friend through the pass. The comparison is
    // in turns; a one-round pause only matters if it makes arrival a later turn.
    if interior(&path).iter().any(|h| reserved(idx(*h))) {
        let cur_turns = *cached_turns.get_or_insert_with(|| walk(&path, waits));
        if cur_turns > 1
            && let Some((free, free_waits)) = around(
                cross,
                false,
                true,
                false,
                max_cost_for_turns(cur_turns - 1),
                &mut false,
            )
        {
            let free_turns = walk(&free, free_waits);
            if free_turns < cur_turns {
                path = free;
                waits = free_waits;
                cached_turns = Some(free_turns);
            }
        }
    }
    let mut avoided_risky = false;
    if interior(&path).iter().any(|h| risky(idx(*h))) {
        let cur_turns = *cached_turns.get_or_insert_with(|| walk(&path, waits));
        if let Some((free, free_waits)) = around(
            cross,
            true,
            false,
            false,
            max_cost_for_turns(cur_turns),
            &mut false,
        ) {
            let free_turns = walk(&free, free_waits);
            if free_turns <= cur_turns {
                path = free;
                waits = free_waits;
                cached_turns = Some(free_turns);
                avoided_risky = true;
            }
        }
    }
    // Stay on land whenever a land-only route arrives in the same or fewer turns (#967).
    if !tile_flags(to_idx).1 && interior(&path).iter().any(|h| tile_flags(idx(*h)).1) {
        let cur_turns = *cached_turns.get_or_insert_with(|| walk(&path, waits));
        if let Some((land, land_waits)) = around(
            cross,
            avoided_risky,
            false,
            true,
            max_cost_for_turns(cur_turns),
            &mut false,
        ) && walk(&land, land_waits) <= cur_turns
        {
            return Some(land);
        }
    }
    Some(path)
}

/// A route without its goal.
fn interior(path: &[Hex]) -> &[Hex] {
    &path[..path.len().saturating_sub(1)]
}

/// The first tile of every crossing that `path` cannot make: a run of friends with no landing
/// (it reaches the goal), a landing on a blocked goal (an attack cannot start from two tiles
/// away), or a hop that costs more than a unit's full moves. A friend that is the goal on its
/// own is no crossing: the unit waits beside it.
pub fn crossing_faults(
    path: &[Hex],
    from: Hex,
    cost: impl Fn(Hex, Hex) -> Option<i32>,
    blocked: impl Fn(Hex) -> bool,
    crossable: impl Fn(Hex) -> bool,
    max_moves: i32,
) -> Vec<Hex> {
    crossing_faults_with_bonus(path, from, cost, blocked, crossable, max_moves, |_| 0)
}

/// Like [`crossing_faults`], adding `start_bonus(hop_start)` (e.g. `data::COAST_MOVES` on
/// `Terrain::Coast`) to the full-turn movement budget for each crossing.
pub fn crossing_faults_with_bonus(
    path: &[Hex],
    from: Hex,
    cost: impl Fn(Hex, Hex) -> Option<i32>,
    blocked: impl Fn(Hex) -> bool,
    crossable: impl Fn(Hex) -> bool,
    max_moves: i32,
    start_bonus: impl Fn(Hex) -> i32,
) -> Vec<Hex> {
    let mut faults = Vec::new();
    let Some(last) = path.len().checked_sub(1) else {
        return faults;
    };
    let mut i = 0;
    while i < path.len() {
        if !crossable(path[i]) || i == last {
            i += 1;
            continue;
        }
        let Some(end) = crossing_end(&path[i..], &crossable).map(|k| i + k) else {
            faults.push(path[i]);
            break;
        };
        let hop_start = if i == 0 { from } else { path[i - 1] };
        let mut prev = hop_start;
        let mut total = 0;
        for &h in &path[i..=end] {
            total += cost(prev, h).unwrap_or(1);
            prev = h;
        }
        if (end == last && blocked(path[end])) || total > max_moves + start_bonus(hop_start) {
            faults.push(path[i]);
        }
        i = end + 1;
    }
    faults
}

/// Standard land-unit movement costs from terrain.
pub fn land_path(map: &Map, from: Hex, to: Hex) -> Option<Vec<Hex>> {
    find_path_by_index(map, from, to, |ai, bi| map.step_cost_at(ai, bi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Terrain;

    #[test]
    fn impossible_goal_returns_before_searching_the_map() {
        let map = Map::new(100, 100, Terrain::Grassland);
        let calls = std::cell::Cell::new(0);
        let goal = Hex::from_offset(80, 80);
        assert!(
            find_path(&map, Hex::from_offset(1, 1), goal, |h| {
                calls.set(calls.get() + 1);
                (h != goal).then_some(1)
            })
            .is_none()
        );
        assert_eq!(calls.get(), 1);
        calls.set(0);
        assert!(
            find_path_by_step(&map, Hex::from_offset(1, 1), goal, |_, h| {
                calls.set(calls.get() + 1);
                (h != goal).then_some(1)
            })
            .is_none()
        );
        assert_eq!(calls.get(), 6);
    }

    #[test]
    fn edge_dependent_goal_uses_its_neighbors_not_the_start() {
        let map = Map::new(6, 6, Terrain::Grassland);
        let from = Hex::from_offset(1, 1);
        let goal = Hex::from_offset(4, 1);
        let permitted = Hex::from_offset(3, 1);
        let path = find_path_by_step(&map, from, goal, |a, b| {
            (b != goal || a == permitted).then_some(1)
        })
        .unwrap();
        assert_eq!(path[path.len() - 2], permitted);
        assert_eq!(path.last(), Some(&goal));
    }

    #[test]
    fn friends_shape_routes_blocked_risky_and_choke() {
        let map = Map::new(10, 10, Terrain::Grassland);
        // Two tiles apart off-axis: two equally short routes, through either common neighbor.
        let to = Hex::from_offset(5, 5);
        let (m, f) = (to.neighbor(0), to.neighbor(1));
        let from = Hex::new(m.q + f.q - to.q, m.r + f.r - to.r);
        let terrain = |_: Hex, b: Hex| map.move_cost(b);
        let direct = land_path(&map, from, to).unwrap();
        assert_eq!(direct.len(), 2);
        let mid = direct[0];
        let route = |blocked: &dyn Fn(Hex) -> bool,
                     passable: &dyn Fn(Hex) -> bool,
                     risky: &dyn Fn(Hex) -> bool| {
            route_around_friends(
                &map,
                from,
                to,
                terrain,
                blocked,
                passable,
                |_| false,
                risky,
                (2, 2),
                |_| false,
            )
        };
        // A wall (an enemy): routed around, with an equally short free tile.
        let around = route(&|h| h == mid, &|_| false, &|_| false).unwrap();
        assert_eq!(around.len(), 2);
        assert_ne!(around[0], mid);
        // A friend that stays is crossed, not circled: the straight route wins the tie.
        let through = route(&|_| false, &|h| h == mid, &|_| false).unwrap();
        assert_eq!(through, direct);
        // A friend that leaves: the free route arrives in as few turns, so it wins.
        let free = route(&|_| false, &|_| false, &|h| h == mid).unwrap();
        assert_eq!(free, around);
        // The goal itself is never avoided.
        let onto = route_around_friends(
            &map,
            from,
            mid,
            terrain,
            |h| h == mid,
            |h| h == mid,
            |_| false,
            |h| h == mid,
            (2, 2),
            |_| false,
        );
        assert_eq!(onto, Some(vec![mid]));
        // A one-tile corridor keeps the plain route through a wall (it waits there).
        let mut corridor = Map::new(10, 10, Terrain::Mountains);
        for col in 0..10 {
            corridor.get_mut(Hex::from_offset(col, 4)).unwrap().terrain = Terrain::Grassland;
        }
        let cost = |_: Hex, b: Hex| corridor.move_cost(b);
        let (start, through, end) = (
            Hex::from_offset(2, 4),
            Hex::from_offset(3, 4),
            Hex::from_offset(4, 4),
        );
        let choke = route_around_friends(
            &corridor,
            start,
            end,
            cost,
            |h| h == through,
            |_| false,
            |_| false,
            |_| false,
            (2, 2),
            |_| false,
        );
        assert_eq!(choke, Some(vec![through, end]));
        // A risky route is kept when the only free one takes an extra turn.
        let mut detour = Map::new(10, 10, Terrain::Grassland);
        for nb in from.neighbors() {
            if nb != mid {
                detour.get_mut(nb).unwrap().terrain = Terrain::Forest;
            }
        }
        let cost = |_: Hex, b: Hex| detour.move_cost(b);
        let kept = route_around_friends(
            &detour,
            from,
            to,
            cost,
            |_| false,
            |_| false,
            |_| false,
            |h| h == mid,
            (2, 2),
            |_| false,
        );
        assert_eq!(kept, Some(vec![mid, to]));
        assert_eq!(
            path_turns(
                &[mid, to, Hex::from_offset(5, 4)],
                |_| 1,
                (from, 2, 2),
                |_| false,
                |_| false
            ),
            2
        );
        assert_eq!(
            path_turns(&[mid], |_| 3, (from, 2, 2), |_| false, |_| false),
            1,
            "first step is always allowed"
        );
    }

    /// A one-tile pass along row 4 with a way round through row 8, a friend in the pass.
    fn pass_with_way_round() -> (Map, Hex, Hex, Hex) {
        let mut map = Map::new(12, 10, Terrain::Mountains);
        for col in 1..=10 {
            for row in [4, 8] {
                map.get_mut(Hex::from_offset(col, row)).unwrap().terrain = Terrain::Grassland;
            }
        }
        for row in 5..=7 {
            for col in [1, 10] {
                map.get_mut(Hex::from_offset(col, row)).unwrap().terrain = Terrain::Grassland;
            }
        }
        (
            map,
            Hex::from_offset(4, 4),
            Hex::from_offset(5, 4),
            Hex::from_offset(10, 4),
        )
    }

    #[test]
    fn a_friend_that_stays_in_a_pass_is_crossed_not_circled() {
        let (map, from, friend, to) = pass_with_way_round();
        let cost = |_: Hex, b: Hex| map.move_cost(b);
        let route = route_around_friends(
            &map,
            from,
            to,
            cost,
            |_| false,
            |h| h == friend,
            |_| false,
            |_| false,
            (2, 2),
            |_| false,
        )
        .unwrap();
        assert_eq!(route, land_path(&map, from, to).unwrap());
        assert_eq!(route[0], friend);
        // As a wall (an enemy) it is walked round the long way.
        let round = route_around_friends(
            &map,
            from,
            to,
            cost,
            |h| h == friend,
            |_| false,
            |_| false,
            |_| false,
            (2, 2),
            |_| false,
        )
        .unwrap();
        assert!(round.len() > 12, "{round:?}");
        // The hop over it: landed beyond, both tiles paid.
        assert_eq!(
            hop(&route, from, cost, |h| h == friend),
            Some((route[1], 2))
        );
        assert_eq!(hop(&route[1..], friend, cost, |h| h == friend), None);
    }

    #[test]
    fn a_round_reservation_is_followed_through_a_pass() {
        let (map, from, reserved, to) = pass_with_way_round();
        let cost = |_: Hex, b: Hex| map.move_cost(b);
        let route = route_around_friends(
            &map,
            from,
            to,
            cost,
            |_| false,
            |_| false,
            |_| false,
            |_| false,
            (2, 2),
            |h| h == reserved,
        )
        .unwrap();
        assert_eq!(route, land_path(&map, from, to).unwrap());
        assert_eq!(route[0], reserved);
        let round = route_around_friends(
            &map,
            from,
            to,
            cost,
            |h| h == reserved,
            |_| false,
            |_| false,
            |_| false,
            (2, 2),
            |_| false,
        )
        .unwrap();
        assert!(round.len() > 12);
    }

    #[test]
    fn a_crossing_that_cannot_land_or_be_paid_for_is_walled() {
        let (map, from, friend, to) = pass_with_way_round();
        let cost = |_: Hex, b: Hex| map.move_cost(b);
        // The goal itself is a friend that stays: it cannot be ended on, so the route still
        // comes up beside it (a run that reaches the goal is no crossing).
        let beside = Hex::from_offset(9, 4);
        assert_eq!(
            crossing_faults(&[beside, to], beside, cost, |_| false, |_| true, 2),
            vec![beside]
        );
        assert!(
            crossing_faults(&[to], beside, cost, |_| false, |h| h == to, 2).is_empty(),
            "the goal alone: the unit waits beside it"
        );
        // A hostile goal beyond the friend: an attack cannot start two tiles away.
        let two = [friend, Hex::from_offset(6, 4)];
        let at_goal = |h: Hex| h == two[1];
        assert_eq!(
            crossing_faults(&two, from, cost, at_goal, |h| h == friend, 2),
            vec![friend]
        );
        assert!(crossing_faults(&two, from, cost, |_| false, |h| h == friend, 2).is_empty());
        // A hop dearer than a unit's full moves can never be paid: walled, so the route goes
        // round, or, for a friend that moves on later, waits behind it when that is no slower.
        let mut hills = map.clone();
        hills.get_mut(two[1]).unwrap().terrain = Terrain::Hills;
        let hill = |_: Hex, b: Hex| hills.move_cost(b);
        assert_eq!(
            crossing_faults(&two, from, hill, |_| false, |h| h == friend, 2),
            vec![friend]
        );
        assert!(crossing_faults(&two, from, hill, |_| false, |h| h == friend, 3).is_empty());
        let route = |waiting: bool| {
            route_around_friends(
                &hills,
                from,
                to,
                hill,
                |_| false,
                |h| h == friend,
                |h| waiting && h == friend,
                |_| false,
                (2, 2),
                |_| false,
            )
            .unwrap()
        };
        assert!(route(false).len() > 12, "walks round: {:?}", route(false));
        // Playtest 8.6: the way round takes more turns than waiting behind a friend that
        // moves on later, so the unit waits.
        assert_eq!(route(true), land_path(&hills, from, to).unwrap());
    }

    #[test]
    fn a_hop_that_does_not_fit_the_moves_left_waits_a_turn() {
        let (map, from, friend, to) = pass_with_way_round();
        let route = land_path(&map, from, to).unwrap();
        let cost = |h: Hex| map.move_cost(h).unwrap();
        let turns = |moves: i32| {
            path_turns(
                &route[..2],
                cost,
                (from, moves, 2),
                |_| false,
                |h| h == friend,
            )
        };
        assert_eq!(turns(2), 1, "both tiles paid in one move");
        assert_eq!(turns(1), 2, "one move left: the hop waits for next turn");
    }

    #[test]
    fn straight_path_on_open_ground() {
        let map = Map::new(10, 10, Terrain::Grassland);
        let from = Hex::from_offset(1, 1);
        let to = Hex::from_offset(5, 1);
        let p = land_path(&map, from, to).unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(*p.last().unwrap(), to);
    }

    #[test]
    fn routes_around_mountains_and_fails_when_walled() {
        let mut map = Map::new(10, 10, Terrain::Grassland);
        let from = Hex::from_offset(1, 5);
        let to = Hex::from_offset(8, 5);
        for row in 0..9 {
            map.get_mut(Hex::from_offset(4, row)).unwrap().terrain = Terrain::Mountains;
        }
        assert!(land_path(&map, from, to).unwrap().len() > 7);
        map.get_mut(Hex::from_offset(4, 9)).unwrap().terrain = Terrain::Mountains;
        assert!(land_path(&map, from, to).is_none());
    }

    #[test]
    fn find_path_by_index_within_and_alternating_map_sizes_match_unbounded() {
        let mut big = Map::new(16, 12, Terrain::Grassland);
        let small = Map::new(7, 6, Terrain::Grassland);
        for row in 0..8 {
            big.get_mut(Hex::from_offset(5, row)).unwrap().terrain = Terrain::Mountains;
        }
        big.get_mut(Hex::from_offset(2, 3)).unwrap().terrain = Terrain::Hills;
        let from = Hex::from_offset(1, 3);
        let to = Hex::from_offset(7, 3);
        let full = find_path_by_index(&big, from, to, |ai, bi| big.step_cost_at(ai, bi))
            .expect("detour path exists");
        let total_cost: i32 = std::iter::once(from)
            .chain(full.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| big.step_cost(w[0], w[1]).unwrap())
            .sum();
        assert_eq!(
            find_path_by_index_within(&big, from, to, total_cost, |ai, bi| {
                big.step_cost_at(ai, bi)
            }),
            Some(full.clone()),
            "exact cost budget must return the identical path"
        );
        assert_eq!(
            find_path_by_index_within(&big, from, to, total_cost - 1, |ai, bi| {
                big.step_cost_at(ai, bi)
            }),
            None,
            "budget strictly below optimal cost must prune"
        );
        // Alternating between two map dimensions exercises the 2-slot ScratchCache.
        let s_from = Hex::from_offset(1, 1);
        let s_to = Hex::from_offset(5, 4);
        let s_expected = find_path(&small, s_from, s_to, |h| small.move_cost(h)).unwrap();
        for _ in 0..3 {
            assert_eq!(
                find_path_by_index(&big, from, to, |ai, bi| big.step_cost_at(ai, bi)),
                Some(full.clone())
            );
            assert_eq!(
                find_path_by_index(&small, s_from, s_to, |ai, bi| small.step_cost_at(ai, bi)),
                Some(s_expected.clone())
            );
        }
    }

    #[test]
    fn dir_and_scaled_path_search_match_step_across_rivers_roads_and_coast() {
        let mut map = Map::new(10, 8, Terrain::Grassland);
        let from = Hex::from_offset(1, 3);
        let to = Hex::from_offset(7, 3);
        // Put rough terrain, a Coast shortcut, a river barrier, and a bridged road crossing.
        for row in 0..8 {
            let h = Hex::from_offset(4, row);
            if row == 2 {
                map.get_mut(h).unwrap().terrain = Terrain::Hills;
            } else if row == 5 {
                map.get_mut(h).unwrap().terrain = Terrain::Coast;
            }
            for (dir, nb) in h.neighbors().into_iter().enumerate() {
                if nb.to_offset().0 == 5
                    && let Some(t) = map.get_mut(h)
                {
                    t.river |= 1u8 << dir;
                }
            }
            for nb in h.neighbors() {
                if nb.to_offset().0 == 5
                    && let Some(back) = nb.direction_to(h)
                    && let Some(t) = map.get_mut(nb)
                {
                    t.river |= 1u8 << back;
                }
            }
        }
        // Bridge the river on row 3 with roads on both banks.
        let left_bank = Hex::from_offset(4, 3);
        let right_bank = Hex::from_offset(5, 3);
        map.get_mut(left_bank).unwrap().road = 1;
        map.get_mut(right_bank).unwrap().road = 1;
        map.roaded = true;

        let expected = find_path_by_step(&map, from, to, |a, b| map.step_cost(a, b))
            .expect("path across bridged river exists");
        let dir_path = find_path_by_index_dir_within(&map, from, to, i32::MAX, |ai, bi, dir| {
            map.step_cost_dir(ai, bi, dir)
        });
        assert_eq!(dir_path, Some(expected.clone()));

        let scaled_path =
            find_path_by_scaled_dir_within(&map, from, to, i32::MAX, |ai, bi, dir| {
                let raw = map.step_cost_dir(ai, bi, dir)?;
                let step = if map.tiles[ai].is_road() && map.tiles[bi].is_road() {
                    raw * STEP_SCALE - 1
                } else {
                    raw * STEP_SCALE
                };
                Some(step)
            });
        assert_eq!(scaled_path, Some(expected));
    }

    #[test]
    fn terrain_regions_matches_find_path_by_index() {
        let mut map = Map::new(10, 8, Terrain::Grassland);
        for y in 0..8 {
            map.get_mut(Hex::from_offset(4, y)).unwrap().terrain = Terrain::Mountains;
        }
        // Coastal bridge at y = 3 linking the two halves only when embarked.
        map.get_mut(Hex::from_offset(4, 3)).unwrap().terrain = Terrain::Coast;
        let coast_tile = Hex::from_offset(4, 3);
        let left = Hex::from_offset(1, 2);
        let left2 = Hex::from_offset(2, 6);
        let right = Hex::from_offset(8, 5);
        let mountain = Hex::from_offset(4, 1);

        let mut regions = TerrainRegions::new(&map);
        for can_embark in [false, true] {
            for from in [left, left2, right, coast_tile, mountain] {
                for to in [left, left2, right, coast_tile, mountain] {
                    let expected = find_path_by_index(&map, from, to, |_, bi| {
                        let t = map.tiles[bi].terrain;
                        if t == Terrain::Coast && can_embark {
                            Some(1)
                        } else {
                            t.move_cost()
                        }
                    })
                    .is_some();
                    assert_eq!(
                        regions.connected(&map, from, to, can_embark),
                        expected,
                        "mismatch for {from:?}->{to:?} can_embark={can_embark}"
                    );
                }
            }
        }
    }

    #[test]
    fn min_heap_u64_matches_binary_heap() {
        let mut custom = MinHeapU64::default();
        let mut std_heap: BinaryHeap<Reverse<u64>> = BinaryHeap::new();
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        for step in 0..10_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            if step % 3 != 0 {
                // Mix duplicate and distinct keys to exercise ties and Floyd sift edge cases.
                let val = if step % 5 == 0 { x % 32 } else { x };
                custom.push(val);
                std_heap.push(Reverse(val));
            } else {
                assert_eq!(custom.peek(), std_heap.peek().map(|r| r.0));
                assert_eq!(custom.pop(), std_heap.pop().map(|r| r.0));
            }
            if step == 5_000 {
                custom.clear();
                std_heap.clear();
                assert_eq!(custom.peek(), None);
                assert_eq!(custom.pop(), None);
            }
        }
        while let Some(Reverse(expected)) = std_heap.pop() {
            assert_eq!(custom.pop(), Some(expected));
        }
        assert_eq!(custom.pop(), None);
    }
}
