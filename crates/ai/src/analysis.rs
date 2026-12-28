//! Facts derived once per turn from a PlayerView: who is hostile, where threats are, which tiles
//! are frontier, which sites are worth settling, and cheapest-path distance fields.
//!
//! Everything here iterates in a defined order (view vectors sorted by id, tiles by index).

use legatum_core::kind_set::KindSet;
use legatum_core::state::ThreatObservation;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{Hex, PlayerId, Terrain, UnitKind};
use legatum_core::{combat, data};
use std::collections::BTreeMap;

/// Enemy military within this distance of an own city threatens it.
pub const THREAT_RADIUS: i32 = 3;

pub const UNREACHABLE: i32 = i32::MAX;

/// Unit movement follows the public faction stats.
pub(crate) fn forecast_moves(view: &PlayerView, owner: PlayerId, kind: UnitKind) -> i32 {
    let faction = view.faction_of(owner);
    view.rule_experiments.unit_moves_for(faction, kind)
}

/// `Ctx::site_score`: the settling score of every tile, computed from the view on first read.
/// Reads and writes behave like the plain vector.
const SITE_UNCOMPUTED: i32 = i32::MIN;
const SITE_NONE: i32 = i32::MIN + 1;

pub struct LazySites<'a> {
    view: &'a PlayerView,
    scores: std::cell::OnceCell<Vec<Option<i32>>>,
    /// Per-tile sparse cache used by `get(i)` when full `scores` hasn't been materialized.
    sparse: std::cell::RefCell<Vec<i32>>,
    /// The view's settlement facts, shared with settler planning (`settlement_candidates_with`).
    basics: std::cell::OnceCell<legatum_core::settlement::SiteBasics>,
}

impl<'a> LazySites<'a> {
    fn new(view: &'a PlayerView) -> Self {
        Self {
            view,
            scores: std::cell::OnceCell::new(),
            sparse: std::cell::RefCell::new(Vec::new()),
            basics: std::cell::OnceCell::new(),
        }
    }

    /// This view's settlement facts (`SiteBasics`), built on first use.
    pub fn basics(&self) -> &legatum_core::settlement::SiteBasics {
        self.basics
            .get_or_init(|| legatum_core::settlement::SiteBasics::new(self.view))
    }

    /// Score of a single tile `i`, computing and memoizing only that tile unless the full
    /// `scores` vector was already materialized.
    #[inline]
    pub fn get(&self, i: usize) -> Option<i32> {
        if let Some(scores) = self.scores.get() {
            return scores[i];
        }
        if let Some(&cached) = self.sparse.borrow().get(i)
            && cached != SITE_UNCOMPUTED
        {
            return (cached != SITE_NONE).then_some(cached);
        }
        let val = self.basics().base_score(self.view, i);
        let mut sparse = self.sparse.borrow_mut();
        if sparse.is_empty() {
            sparse.resize(self.view.tiles.len(), SITE_UNCOMPUTED);
        }
        sparse[i] = val.unwrap_or(SITE_NONE);
        val
    }

    fn compute(&self) -> Vec<Option<i32>> {
        let basics = self.basics();
        let sparse = self.sparse.borrow();
        (0..self.view.tiles.len())
            .map(|i| {
                if let Some(&cached) = sparse.get(i)
                    && cached != SITE_UNCOMPUTED
                {
                    (cached != SITE_NONE).then_some(cached)
                } else {
                    basics.base_score(self.view, i)
                }
            })
            .collect()
    }
}

impl std::ops::Deref for LazySites<'_> {
    type Target = Vec<Option<i32>>;

    fn deref(&self) -> &Self::Target {
        self.scores.get_or_init(|| self.compute())
    }
}

impl std::ops::DerefMut for LazySites<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        if self.scores.get().is_none() {
            let scores = self.compute();
            self.scores = std::cell::OnceCell::from(scores);
        }
        self.scores.get_mut().expect("initialized")
    }
}

pub struct Ctx<'a> {
    pub view: &'a PlayerView,
    pub me: PlayerId,
    /// Own units, sorted by id.
    pub own_units: Vec<&'a UnitView>,
    /// Own cities (with detail), sorted by id.
    pub own_cities: Vec<&'a CityView>,
    /// Visible units of other teams, sorted by id.
    pub enemy_units: Vec<&'a UnitView>,
    /// The part of `enemy_units` that threatens us (`PlayerView::is_threat`): all of it, except
    /// that a Celtic viewer drops barbarians, who never attack the Celts. `enemy_units` stays
    /// the list of attack targets; anything that reasons about danger, escorts, garrisons or
    /// retreat reads this one.
    pub threat_units: Vec<&'a UnitView>,
    /// Visible military of non-allied empires at Peace. Settlement prices the possibility
    /// of a declaration; wartime danger and every other threat consumer stay unchanged.
    pub peace_armies: Vec<&'a UnitView>,
    /// Recent unseen sightings, deduplicated against live units. Planning uncertainty only:
    /// these are not targets, current positions, health or combat forecasts.
    pub remembered_threats: Vec<&'a ThreatObservation>,
    /// Known cities of other teams, sorted by id.
    pub enemy_cities: Vec<&'a CityView>,
    /// Enemy military power within THREAT_RADIUS of each own city (same order as own_cities).
    pub threat: Vec<i32>,
    /// The barbarian part of `threat`. Barbarians never assault cities (a public rule), so a
    /// raid moves the army but doesn't change what a city builds.
    pub barbarian_threat: Vec<i32>,
    /// Tiles currently holding a friendly (own or teammate) military unit.
    pub friendly_military_at: Vec<bool>,
    /// Tiles with an enemy unit or city (index-aligned with the map).
    pub hostile_at: Vec<bool>,
    pub neutral_at: Vec<bool>,
    /// Any of `friendly_military_at`, `hostile_at` or `neutral_at`.
    pub occupied: Vec<bool>,
    /// Tiles within 2 of a visible enemy military unit or a known, live hostile city.
    pub danger: Vec<bool>,
    /// Conservative settler avoidance from visible military and recent observations.
    /// Separate from live danger: memories must not become targets or army-strength facts.
    pub settler_danger: Vec<bool>,
    /// Explored passable tiles next to unexplored ones, plus known ruins. Sorted by hex index.
    pub frontier: Vec<Hex>,
    /// Settling score per tile index, None where a city may not (or should not) be founded.
    /// Computed on first use: many planning passes (prospective planners) never read it.
    pub site_score: LazySites<'a>,
    /// Connected components of explored, passable land (lazy when embarked; identical to
    /// `move_region` before Currency). Encoded as `0 = None`, `root + 1 = Some(root)`.
    land_region: std::cell::OnceCell<Vec<u32>>,
    /// Same border and embarkation assumptions, but with the opposite Mountain access.
    other_peak_regions: std::cell::OnceCell<Vec<u32>>,
    /// Connected components of explored tiles passable to our units (`move_costs != 0`):
    /// matches `land_region` before Currency and includes Coast crossings once embarked.
    /// Encoded as `0 = None`, `root + 1 = Some(root)`.
    pub(crate) move_region: Vec<u32>,
    /// `move_cost` per tile (`0` = impassable, else step cost).
    pub(crate) move_costs: Vec<u8>,
    /// Known landmarks with their tile owner (typically 0-9 per map), avoiding full-map scans.
    pub landmarks: Vec<(Option<PlayerId>, legatum_core::landmarks::Landmark)>,
    /// `view.passage_allowed(me, Spearman, owner)` for every owner (the view is fixed for this
    /// context): where our armed units may stand.
    entry: legatum_core::view::EntryTable,
}

impl<'a> Ctx<'a> {
    pub fn new(view: &'a PlayerView) -> Self {
        Self::build(view, None)
    }

    /// A context for a prospective view of `parent`'s (the same tiles, only diplomatic
    /// relations changed): the frontier is the parent's, and so are the land regions
    /// wherever passability came out the same.
    pub(crate) fn prospective(view: &'a PlayerView, parent: &Ctx<'_>) -> Self {
        Self::build(view, Some(parent))
    }

    fn build(view: &'a PlayerView, parent: Option<&Ctx<'_>>) -> Self {
        let me = view.me;
        let mut hostile = [true; 256];
        let mut friendly_rel = [false; 256];
        for p in &view.players {
            let idx = p.id.0 as usize;
            hostile[idx] = view.at_war(me, p.id);
            friendly_rel[idx] = view.same_team(me, p.id) || view.allied(me, p.id);
        }
        hostile[me.0 as usize] = false;
        friendly_rel[me.0 as usize] = true;

        let spared = view.barbarians_spare_me();
        let n = view.tiles.len();
        let mut own_units: Vec<&UnitView> = Vec::new();
        let mut enemy_units: Vec<&UnitView> = Vec::new();
        let mut threat_units: Vec<&UnitView> = Vec::new();
        let mut peace_armies: Vec<&UnitView> = Vec::new();
        let mut friendly_military_at = vec![false; n];
        let mut hostile_at = vec![false; n];
        let mut neutral_at = vec![false; n];
        let mut occupied = vec![false; n];
        let mut danger = vec![false; n];

        let w = view.width;
        let h = view.height;
        for u in &view.units {
            let owner_idx = u.owner.0 as usize;
            let is_hostile = hostile[owner_idx];
            if u.owner == me {
                own_units.push(u);
            }
            if is_hostile {
                enemy_units.push(u);
                if !(spared && u.owner.is_barbarian()) {
                    threat_units.push(u);
                }
            } else if u.military
                && u.kind != UnitKind::Scout
                && !u.owner.is_barbarian()
                && !friendly_rel[owner_idx]
            {
                peace_armies.push(u);
            }
            let Some(i) = view.index(u.pos) else { continue };
            if is_hostile {
                hostile_at[i] = true;
                occupied[i] = true;
                // Barbarians never attack the Celts: their camps' units are targets, not danger.
                if u.military && u.kind != UnitKind::Scout && !(u.owner.is_barbarian() && spared) {
                    legatum_core::settlement::for_each_within(w, h, i, 2, |j| {
                        danger[j] = true;
                    });
                }
            } else if !friendly_rel[owner_idx] {
                neutral_at[i] = true;
                occupied[i] = true;
            } else if u.military {
                friendly_military_at[i] = true;
                occupied[i] = true;
            }
        }
        own_units.sort_by_key(|u| u.id);
        enemy_units.sort_by_key(|u| u.id);
        threat_units.sort_by_key(|u| u.id);
        peace_armies.sort_by_key(|u| u.id);

        let mut own_cities: Vec<&CityView> = Vec::new();
        let mut enemy_cities: Vec<&CityView> = Vec::new();
        for c in &view.cities {
            if c.owner == me && c.detail.is_some() {
                own_cities.push(c);
            }
            if hostile[c.owner.0 as usize] {
                enemy_cities.push(c);
            }
        }
        own_cities.sort_by_key(|c| c.id);
        enemy_cities.sort_by_key(|c| c.id);

        let mut remembered = BTreeMap::<_, &ThreatObservation>::new();
        for o in &view.observed_threats {
            if hostile[o.owner.0 as usize]
                && !(spared && o.owner.is_barbarian())
                && data::unit_stats(o.kind).military
                && o.seen_turn <= view.turn
                && view.turn - o.seen_turn < legatum_core::visibility::THREAT_MEMORY_TURNS
                && view.tile(o.pos).is_some_and(|t| !t.visible)
                && !view.units.iter().any(|u| u.id == o.unit)
                && remembered
                    .get(&o.unit)
                    .is_none_or(|old| old.seen_turn < o.seen_turn)
            {
                remembered.insert(o.unit, o);
            }
        }

        for c in &enemy_cities {
            if let Some(i) = view.index(c.pos) {
                hostile_at[i] = true;
                occupied[i] = true;
                if legatum_core::city_fires(c) {
                    legatum_core::settlement::for_each_within(w, h, i, 2, |j| {
                        danger[j] = true;
                    });
                }
            }
        }

        let mut threat = Vec::with_capacity(own_cities.len());
        let mut barbarian_threat = Vec::with_capacity(own_cities.len());
        for c in &own_cities {
            let mut total = 0;
            let mut barb = 0;
            for u in &enemy_units {
                // Scouts are too weak to count; the standing garrison handles them.
                if u.military
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(c.pos) <= THREAT_RADIUS
                    && !(u.owner.is_barbarian() && spared)
                {
                    let p = threat_power(view, u);
                    total += p;
                    if u.owner.is_barbarian() {
                        barb += p;
                    }
                }
            }
            threat.push(total);
            barbarian_threat.push(barb);
        }
        let landmarks = match parent {
            Some(p) => p.landmarks.clone(),
            None => view
                .tiles
                .iter()
                .filter_map(|t| t.landmark.map(|s| (t.owner, s)))
                .collect(),
        };

        let mut ctx = Ctx {
            view,
            me,
            own_units,
            own_cities,
            enemy_units,
            threat_units,
            peace_armies,
            remembered_threats: remembered.into_values().collect(),
            enemy_cities,
            threat,
            barbarian_threat,
            occupied,
            friendly_military_at,
            hostile_at,
            neutral_at,
            danger,
            settler_danger: Vec::new(),
            frontier: Vec::new(),
            site_score: LazySites::new(view),
            land_region: std::cell::OnceCell::new(),
            other_peak_regions: std::cell::OnceCell::new(),
            move_region: Vec::new(),
            move_costs: Vec::new(),
            landmarks,
            entry: view.entry_table(me, legatum_core::UnitKind::Spearman),
        };
        ctx.compute_move_regions(parent);
        // A sighting is an uncertainty to route around, not an omniscient moving threat.
        let threats = view
            .observed_threats
            .iter()
            .filter(|o| {
                o.seen_turn <= view.turn
                    && view.turn - o.seen_turn < legatum_core::visibility::THREAT_MEMORY_TURNS
            })
            .map(|o| (o.owner, o.kind, o.pos, None))
            .chain(
                ctx.threat_units
                    .iter()
                    .filter(|u| u.military)
                    .map(|u| (u.owner, u.kind, u.pos, Some(u.max_moves))),
            );
        let mut settler_danger = vec![false; n];
        for (owner, kind, pos, visible_moves) in threats {
            if !hostile[owner.0 as usize] || (spared && owner.is_barbarian()) {
                continue;
            }
            let Some(pi) = view.index(pos) else { continue };
            let stats = view
                .rule_experiments
                .unit_stats_for(view.faction_of(owner), kind);
            let ranged_reach = if stats.ranged > 0 { stats.range } else { 0 };
            let moves = visible_moves.unwrap_or_else(|| forecast_moves(view, owner, kind));
            let regions = ctx.regions_for(owner);
            let pos_reg = regions[pi];
            if ranged_reach > 0 {
                legatum_core::settlement::for_each_within(w, h, pi, ranged_reach, |j| {
                    settler_danger[j] = true;
                });
            }
            if moves > 0 && pos_reg != 0 {
                legatum_core::settlement::for_each_within(w, h, pi, moves, |j| {
                    if regions[j] == pos_reg {
                        settler_danger[j] = true;
                    }
                });
            }
            if moves >= 0 && ranged_reach == 0 && (pos_reg == 0 || moves == 0) {
                // `ctx.reachable(pos, pos)` is always true when `moves >= 0`.
                settler_danger[pi] = true;
            }
        }
        ctx.settler_danger = settler_danger;
        ctx.frontier = match parent {
            Some(p) => p.frontier.clone(),
            None => ctx.compute_frontier(),
        };
        ctx
    }

    pub fn hex_at(&self, i: usize) -> Hex {
        let w = self.view.width as usize;
        Hex::from_offset((i % w) as i32, (i / w) as i32)
    }

    /// Movement cost of tile `i` (`None` when impassable/unexplored/closed).
    #[inline]
    pub(crate) fn move_cost_at(&self, i: usize) -> Option<i32> {
        let c = self.move_costs[i];
        (c != 0).then_some(i32::from(c))
    }

    /// Whether tile `i` is explored, enterable, passable land (excluding Coast even after embark).
    #[inline]
    pub(crate) fn is_passable_land(&self, i: usize) -> bool {
        self.move_costs[i] != 0 && self.view.tiles[i].terrain != Some(Terrain::Coast)
    }

    /// Connected land-only component id of tile `i` (lazy after embark; reuses `move_region`
    /// before embark).
    pub(crate) fn land_region_of(&self, i: usize) -> Option<usize> {
        let r = if !self.view.can_embark_coast(self.view.me) {
            self.move_region[i]
        } else {
            self.land_region
                .get_or_init(|| self.compute_land_only_regions())[i]
        };
        (r != 0).then(|| (r - 1) as usize)
    }

    /// Movement cost on known land. Scouts reveal more land by visiting the known frontier.
    pub fn move_cost(&self, h: Hex) -> Option<i32> {
        self.view.index(h).and_then(|i| self.move_cost_at(i))
    }

    pub fn move_cost_light(&self, h: Hex) -> Option<i32> {
        self.move_cost(h)
    }

    fn compute_move_regions(&mut self, parent: Option<&Ctx<'_>>) {
        // Passability once per tile; `move_region` includes Coast (cost 1) once embarked, while
        // strictly land-only `land_region` is computed lazily if queried after embark.
        let n = self.view.tiles.len();
        let can_embark = self.view.can_embark_coast(self.view.me);
        if let Some(p) = parent
            && std::ptr::eq(self.view.tiles.as_ptr(), p.view.tiles.as_ptr())
            && self.entry == p.entry
            && can_embark == p.view.can_embark_coast(p.view.me)
            && self.view.can_cross_mountains(self.view.me) == p.view.can_cross_mountains(p.view.me)
        {
            if let Some(lr) = p.land_region.get() {
                let _ = self.land_region.set(lr.clone());
            }
            self.move_region = p.move_region.clone();
            self.move_costs = p.move_costs.clone();
            return;
        }
        let mut open_owner = [false; 256];
        for p in &self.view.players {
            open_owner[p.id.0 as usize] = self.entry.can_enter(self.view, Some(p.id));
        }
        open_owner[PlayerId::BARBARIAN.0 as usize] =
            self.entry.can_enter(self.view, Some(PlayerId::BARBARIAN));
        let (packed, _) = self.view.packed_tiles_for(self.view.me);
        let tiles = self.view.tiles.as_slice();
        let mut move_costs = vec![0u8; n];
        for i in 0..n {
            let info = packed[i];
            if (info & legatum_core::view::PACKED_EXPLORED) == 0 {
                continue;
            }
            if tiles[i].owner.is_some_and(|o| !open_owner[o.0 as usize]) {
                continue;
            }
            let cost = (info >> legatum_core::view::PACKED_COST_SHIFT) as u8;
            if cost != 0 {
                move_costs[i] = cost;
            } else if can_embark && (info & legatum_core::view::PACKED_COAST) != 0 {
                move_costs[i] = 1;
            }
        }
        // Same passability as the parent's: the same components, so the same labels.
        if let Some(p) = parent
            && p.move_costs == move_costs
        {
            if let Some(lr) = p.land_region.get() {
                let _ = self.land_region.set(lr.clone());
            }
            self.move_region = p.move_region.clone();
            self.move_costs = move_costs;
            return;
        }
        let mut move_region = vec![0u32; n];
        let table = neighbor_table(self.view.width, self.view.height);
        thread_local! {
            static STACK: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        STACK.with(|cell| {
            let mut stack = cell.borrow_mut();
            for start in 0..n {
                if move_region[start] != 0 || move_costs[start] == 0 {
                    continue;
                }
                let label = (start as u32) + 1;
                move_region[start] = label;
                stack.clear();
                stack.push(start);
                while let Some(i) = stack.pop() {
                    for &j in &table[i] {
                        let j = j as usize;
                        if j != OFF_MAP && move_region[j] == 0 && move_costs[j] != 0 {
                            move_region[j] = label;
                            stack.push(j);
                        }
                    }
                }
            }
        });
        self.move_region = move_region;
        self.move_costs = move_costs;
    }

    fn compute_land_only_regions(&self) -> Vec<u32> {
        self.components(|i| self.is_passable_land(i))
    }

    fn components(&self, is_land_passable: impl Fn(usize) -> bool) -> Vec<u32> {
        let n = self.view.tiles.len();
        let mut regions = vec![0u32; n];
        let table = neighbor_table(self.view.width, self.view.height);
        let mut stack = Vec::with_capacity(64);
        for start in 0..n {
            if regions[start] != 0 || !is_land_passable(start) {
                continue;
            }
            let label = (start as u32) + 1;
            regions[start] = label;
            stack.push(start);
            while let Some(i) = stack.pop() {
                for &j in &table[i] {
                    let j = j as usize;
                    if j != OFF_MAP && regions[j] == 0 && is_land_passable(j) {
                        regions[j] = label;
                        stack.push(j);
                    }
                }
            }
        }
        regions
    }

    /// The land region of `h` (None off the map or off known passable land).
    #[cfg(test)]
    pub fn region(&self, h: Hex) -> Option<usize> {
        self.view.index(h).and_then(|i| self.land_region_of(i))
    }

    /// Whether `to` is reachable from `from` over explored passable tiles (including Coast once
    /// `Currency` is known).
    #[inline]
    pub fn reachable(&self, from: Hex, to: Hex) -> bool {
        let Some(b) = self.view.index(to) else {
            return false;
        };
        self.reachable_to_index(from, b)
    }

    #[inline]
    pub fn reachable_to_index(&self, from: Hex, to_idx: usize) -> bool {
        let Some(a) = self.view.index(from) else {
            return false;
        };
        let ra = self.move_region[a];
        ra != 0 && self.move_region[to_idx] == ra
    }

    pub(crate) fn regions_for(&self, owner: PlayerId) -> &[u32] {
        let crosses = self.view.can_cross_mountains(owner);
        if crosses == self.view.can_cross_mountains(self.view.me) {
            return &self.move_region;
        }
        self.other_peak_regions.get_or_init(|| {
            self.components(|i| {
                let tile = &self.view.tiles[i];
                if tile.terrain == Some(Terrain::Mountains) {
                    crosses && tile.explored && self.entry.can_enter(self.view, tile.owner)
                } else {
                    self.move_costs[i] != 0
                }
            })
        })
    }

    /// A rival Swiss force can cross a ridge even when our own defenders cannot.
    pub(crate) fn enemy_reachable(&self, unit: &UnitView, to: Hex) -> bool {
        let (Some(a), Some(b)) = (self.view.index(unit.pos), self.view.index(to)) else {
            return false;
        };
        let regions = self.regions_for(unit.owner);
        regions[a] != 0 && regions[a] == regions[b]
    }

    pub fn in_danger(&self, h: Hex) -> bool {
        self.view.index(h).is_some_and(|i| self.danger[i])
    }

    /// Distance from `h` to the nearest own city, or None with no cities.
    pub fn nearest_own_city(&self, h: Hex) -> Option<&'a CityView> {
        self.own_cities
            .iter()
            .copied()
            .min_by_key(|c| (c.pos.distance(h), c.id))
    }

    pub fn capital(&self) -> Option<&'a CityView> {
        self.own_cities
            .iter()
            .copied()
            .find(|c| c.is_capital)
            .or_else(|| self.own_cities.first().copied())
    }

    fn compute_frontier(&self) -> Vec<Hex> {
        let v = self.view;
        let table = neighbor_table(v.width, v.height);
        let (packed, _) = v.packed_tiles_for(v.me);
        let tiles = v.tiles.as_slice();
        let mut out = Vec::new();
        for (i, &p) in packed.iter().enumerate() {
            if (p & legatum_core::view::PACKED_EXPLORED) == 0
                || (p >> legatum_core::view::PACKED_COST_SHIFT) == 0
            {
                continue;
            }
            let edge = table[i].iter().any(|&j| {
                let ju = j as usize;
                ju != OFF_MAP && (packed[ju] & legatum_core::view::PACKED_EXPLORED) == 0
            });
            if edge || tiles[i].ruin {
                out.push(self.hex_at(i));
            }
        }
        out
    }

    /// How many unexplored tiles lie within 2 of `h` (what a scout would reveal there).
    pub fn unexplored_near(&self, h: Hex) -> i32 {
        let Some(ci) = self.view.index(h) else {
            return h
                .within_iter(2)
                .filter(|n| self.view.tile(*n).is_some_and(|t| !t.explored))
                .count() as i32;
        };
        let (packed, _) = self.view.packed_tiles_for(self.view.me);
        let mut count = 0;
        legatum_core::settlement::for_each_within(self.view.width, self.view.height, ci, 2, |j| {
            if (packed[j] & legatum_core::view::PACKED_EXPLORED) == 0 {
                count += 1;
            }
        });
        count
    }

    /// Cheapest movement cost from `from` to every known land tile (Dijkstra).
    /// `avoid_hostile` treats enemy-held tiles as impassable and adds a penalty near danger.
    pub fn distance_field(&self, from: Hex, avoid_hostile: bool) -> Vec<i32> {
        self.distance_field_avoiding(from, avoid_hostile, None)
    }

    /// Civilians need a route that avoids hazards, not a score penalty that still sends
    /// the engine's ordinary shortest path through the same rejected approach.
    pub fn settler_distance_field(&self, from: Hex) -> Vec<i32> {
        self.distance_field_avoiding(from, true, Some(&self.settler_danger))
    }

    pub(crate) fn distance_field_avoiding(
        &self,
        from: Hex,
        avoid_hostile: bool,
        blocked: Option<&[bool]>,
    ) -> Vec<i32> {
        let n = self.view.tiles.len();
        let mut dist = vec![UNREACHABLE; n];
        let Some(start) = self.view.index(from) else {
            return dist;
        };
        dist[start] = 0;
        let table = neighbor_table(self.view.width, self.view.height);
        const BUCKETS: usize = 16;
        struct DialScratch {
            buckets: [Vec<usize>; BUCKETS],
        }
        thread_local! {
            static DIAL: std::cell::RefCell<DialScratch> = const {
                std::cell::RefCell::new(DialScratch {
                    buckets: [const { Vec::new() }; BUCKETS],
                })
            };
        }
        DIAL.with(|cell| {
            let mut s = cell.borrow_mut();
            for b in &mut s.buckets {
                b.clear();
            }
            s.buckets[0].push(start);
            let mut cur_dist = 0usize;
            let mut pending = 1usize;
            while pending > 0 {
                while s.buckets[cur_dist & (BUCKETS - 1)].is_empty() {
                    cur_dist += 1;
                }
                let d = cur_dist as i32;
                let bucket_idx = cur_dist & (BUCKETS - 1);
                while let Some(i) = s.buckets[bucket_idx].pop() {
                    pending -= 1;
                    if d > dist[i] {
                        continue;
                    }
                    for &j in &table[i] {
                        let j = j as usize;
                        if j == OFF_MAP {
                            continue;
                        }
                        if blocked.is_some_and(|tiles| tiles[j]) {
                            continue;
                        }
                        let raw_cost = self.move_costs[j];
                        if raw_cost == 0 || self.neutral_at[j] {
                            continue;
                        }
                        let mut step = i32::from(raw_cost);
                        if avoid_hostile {
                            if self.hostile_at[j] {
                                continue;
                            }
                            if self.danger[j] {
                                step += 4;
                            }
                        }
                        debug_assert!(step > 0 && (step as usize) < BUCKETS);
                        let nd = d + step;
                        if nd < dist[j] {
                            dist[j] = nd;
                            s.buckets[(nd as usize) & (BUCKETS - 1)].push(j);
                            pending += 1;
                        }
                    }
                }
            }
        });
        dist
    }
}

/// Strength scaled by health: a unit's weight in local strength comparisons.
fn scaled(strength: i32, hp: i32, max_hp: i32) -> i32 {
    strength.max(0) * hp.max(0) / max_hp.max(1)
}

/// How dangerous an enemy unit is to things near it (its best attack, scaled by HP).
pub fn threat_power(view: &PlayerView, u: &UnitView) -> i32 {
    let melee = crate::supply::attack_total(view.faction_of(u.owner), u, u.hp);
    let ranged = if u.ranged > 0 {
        crate::supply::ranged_total(view.faction_of(u.owner), u, u.hp)
    } else {
        0
    };
    scaled(melee.max(ranged), u.hp, data::UNIT_HP)
}

/// A unit's melee attack weight.
pub fn attack_power(view: &PlayerView, u: &UnitView) -> i32 {
    scaled(
        crate::supply::attack_total(view.faction_of(u.owner), u, u.hp),
        u.hp,
        data::UNIT_HP,
    )
}

/// A unit's weight when attacking: its ranged strength for ranged units, else melee, and the
/// stronger of the two for a unit with both (the Keshig charges or shoots).
pub fn offense_power(view: &PlayerView, u: &UnitView) -> i32 {
    if u.ranged > 0 {
        let ranged = scaled(
            crate::supply::ranged_total(view.faction_of(u.owner), u, u.hp),
            u.hp,
            data::UNIT_HP,
        );
        if crate::composition::dual(u.kind, u.ranged) {
            ranged.max(attack_power(view, u))
        } else {
            ranged
        }
    } else {
        attack_power(view, u)
    }
}

/// A unit's weight when defending its tile (terrain and fortification included).
pub fn defense_power(view: &PlayerView, u: &UnitView) -> i32 {
    let terrain = view
        .tile(u.pos)
        .and_then(|t| t.terrain)
        .unwrap_or(legatum_core::Terrain::Grassland);
    scaled(
        crate::supply::defense_total(view.faction_of(u.owner), u, u.hp, terrain, u.fortify),
        u.hp,
        data::UNIT_HP,
    )
}

/// One projected hit in a combat stage, preserving the pre-Walls raw damage and Walls
/// effectiveness so multi-hit volleys and melee stages can drain `CityView::walls_hp`
/// hit-by-hit via core `combat::city_hit` (matching `rules::battle`).
#[derive(Clone, Copy, Debug)]
pub struct ProjectedCityHit {
    pub raw_damage: i32,
    pub wall_percent: i32,
    pub expected_damage: i32,
}

impl ProjectedCityHit {
    pub fn from_forecast(f: &legatum_core::BattleForecast) -> Self {
        let base = combat::damage(
            f.attacker_strength.total,
            f.defender_strength.total,
            combat::ROLL_MIN,
        );
        let raw_damage = combat::damage_to_city_hp(f.city_hp_percent.unwrap_or(100), base);
        let wall_percent = f.walls.map_or(100, |w| w.percent);
        Self {
            raw_damage,
            wall_percent,
            expected_damage: f.expected_damage_to_defender,
        }
    }
}

/// Clear a projected city's destroyed Walls fields after a positive Walls bar breaks,
/// matching `rules::battle::destroy_walls` while preserving Constantinople's identity.
pub fn clear_projected_walls(city: &mut legatum_core::view::CityView) {
    city.walls = false;
    city.walls_level = 0;
    city.walls_upgrades = 0;
    city.walls_hp = 0;
    city.walls_max_hp = 0;
    city.citadel = false;
    city.star_fort = false;
}

/// Apply one combat stage's ordered `hits` aimed at `target` to a projected view.
///
/// When the target is an enemy city with a positive Walls bar (`city.walls_hp > 0`), applies
/// each hit sequentially via core `combat::city_hit` (matching `rules::battle`), tracks garrison
/// carry strictly from post-breach `hit.past` on stage-start snapshot defenses, and optionally
/// destroys Walls at the stage boundary when `destroy_walls_on_breach` is true.
///
/// When the target is unwalled (`walls_hp <= 0`) or a field unit/garrison, delegates to
/// `damage_tile_defender` with the summed expected damage so unwalled behavior is bit-identical.
pub fn damage_tile_defender_hits(
    view: &mut PlayerView,
    target: Hex,
    hits: &[ProjectedCityHit],
    destroy_walls_on_breach: bool,
) {
    if hits.is_empty() {
        return;
    }
    let me = view.me;
    let city_idx = view
        .cities
        .iter()
        .position(|c| c.pos == target && view.at_war(me, c.owner));
    let Some(i) = city_idx.filter(|&idx| {
        view.cities[idx].walls_hp > 0
            && legatum_core::city_attack_target(view, target)
                == Some(combat::CityTileDefender::City)
    }) else {
        let total: i32 = hits.iter().map(|h| h.expected_damage).sum();
        damage_tile_defender(view, target, total);
        return;
    };

    let unit = view
        .units
        .iter()
        .filter(|u| u.pos == target && u.military && view.at_war(me, u.owner))
        .min_by_key(|u| u.id)
        .map(|u| u.id);
    let city = &view.cities[i];
    let had_walls = city.walls_hp > 0;
    let start_hp = city.hp.max(0);
    let mut front_walls = city.walls_hp;
    let mut front_hp = start_hp;
    let city_defense = combat::city_defense_vs(
        view.rule_experiments,
        view.faction_of(city.owner),
        city.population,
        u8::from(city.walls) + city.fort_tier(),
        viewer_siege_cover(view),
        city.hp,
        view.era_of(city.owner),
    )
    .total;
    let garrison_defense = unit
        .and_then(|id| view.units.iter().find(|u| u.id == id))
        .map(|u| {
            let terrain = view
                .tile(target)
                .and_then(|t| t.terrain)
                .unwrap_or(Terrain::Plains);
            crate::supply::defense_total(view.faction_of(u.owner), u, u.hp, terrain, u.fortify)
                .max(1)
        });

    let mut garrison_damage = 0;
    for h in hits {
        let raw = h.raw_damage.max(0);
        if raw == 0 {
            continue;
        }
        let res = combat::city_hit(front_walls, front_hp, raw, h.wall_percent);
        front_walls = (front_walls - res.walls).max(0);
        front_hp = (front_hp - res.hp).max(0);
        if res.past > 0
            && let Some(g_def) = garrison_defense
        {
            garrison_damage += combat::carried_share(raw * city_defense / g_def, res.past, raw);
        }
    }

    view.cities[i].walls_hp = front_walls;
    view.cities[i].hp = front_hp;
    if destroy_walls_on_breach && had_walls && front_walls == 0 {
        clear_projected_walls(&mut view.cities[i]);
    }
    debug_assert!(start_hp == 0 || view.cities[i].hp > 0 || view.cities[i].walls_hp == 0);
    if let Some(id) = unit
        && garrison_damage > 0
    {
        if let Some(u) = view.units.iter_mut().find(|u| u.id == id) {
            u.hp -= garrison_damage;
        }
        view.units.retain(|u| u.id != id || u.hp > 0);
    }
}

/// Apply one combat stage's `damage` aimed at `target` to a projected view, the way core
/// resolves it (`combat::city_tile_defender`): city HP absorbs the stage's pooled damage first,
/// and excess reaches the garrison at the snapshot defense ratio.
pub fn damage_tile_defender(view: &mut PlayerView, target: Hex, damage: i32) {
    let me = view.me;
    let unit = view
        .units
        .iter()
        .filter(|u| u.pos == target && u.military && view.at_war(me, u.owner))
        .min_by_key(|u| u.id)
        .map(|u| u.id);
    let city = view
        .cities
        .iter()
        .position(|c| c.pos == target && view.at_war(me, c.owner));
    match city {
        Some(i)
            if legatum_core::city_attack_target(view, target)
                == Some(combat::CityTileDefender::City) =>
        {
            let city = &view.cities[i];
            let excess = damage - city.hp.max(0);
            let city_defense = combat::city_defense_vs(
                view.rule_experiments,
                view.faction_of(city.owner),
                city.population,
                u8::from(city.walls) + city.fort_tier(),
                viewer_siege_cover(view),
                city.hp,
                view.era_of(city.owner),
            )
            .total;
            let garrison_damage = unit
                .and_then(|id| view.units.iter().find(|u| u.id == id))
                .map(|u| {
                    let terrain = view
                        .tile(target)
                        .and_then(|t| t.terrain)
                        .unwrap_or(Terrain::Plains);
                    let defense = crate::supply::defense_total(
                        view.faction_of(u.owner),
                        u,
                        u.hp,
                        terrain,
                        u.fortify,
                    );
                    // The hit's direct damage on the garrison is estimated by the defence ratio.
                    combat::carried_share(damage * city_defense / defense.max(1), excess, damage)
                })
                .unwrap_or(0);
            view.cities[i].hp = (view.cities[i].hp - damage).max(0);
            if let Some(id) = unit {
                if let Some(u) = view.units.iter_mut().find(|u| u.id == id) {
                    u.hp -= garrison_damage;
                }
                view.units.retain(|u| u.id != id || u.hp > 0);
            }
        }
        _ => {
            if let Some(id) = unit {
                let u = view.units.iter_mut().find(|u| u.id == id).expect("unit");
                u.hp -= damage;
                view.units.retain(|u| u.id != id || u.hp > 0);
            }
        }
    }
}

/// The Walls level the viewer's own attacks can expect to cover (`data::siege_cover`): its
/// newest land units' built-in Siege from the Industrial era, else the Siege tier it can buy.
/// Walls levels (rules 58) reach IX, so pricing a rival city at its full level would make every
/// late city look unbreakable; the viewer's Siege leaves the covered levels out.
pub fn viewer_siege_cover(view: &PlayerView) -> u8 {
    let era = view.era_of(view.me);
    if era >= data::BUILT_IN_SIEGE_ERA {
        era
    } else {
        let known: KindSet<_> = view.research.known.iter().copied().collect();
        data::siege_tier(&known)
    }
}

/// A rival city's strength against the viewer's attacks: its shown strength less the Walls levels
/// the viewer's Siege covers (`viewer_siege_cover`). Own and allied cities keep their full strength.
pub fn city_strength_vs_viewer(view: &PlayerView, c: &CityView) -> i32 {
    if view.team_of(c.owner) == view.team {
        return c.strength;
    }
    let defense = |covered| {
        combat::city_defense_vs(
            view.rule_experiments,
            view.faction_of(c.owner),
            c.population,
            u8::from(c.walls) + c.fort_tier(),
            covered,
            c.hp,
            view.era_of(c.owner),
        )
        .total
    };
    let cover = viewer_siege_cover(view);
    if cover == 0 {
        return c.strength;
    }
    (c.strength - (defense(0) - defense(cover))).max(0)
}

/// A city's own defensive weight (walls included), scaled by its HP on the unit HP scale: a
/// full-health city (200 HP) weighs twice its strength, since it takes twice the damage to break.
/// A rival city's Walls levels that the viewer's Siege covers are left out (`viewer_siege_cover`).
pub fn city_power(view: &PlayerView, c: &CityView) -> i32 {
    let covered = if view.team_of(c.owner) == view.team {
        0
    } else {
        viewer_siege_cover(view)
    };
    scaled(
        combat::city_defense_vs(
            view.rule_experiments,
            view.faction_of(c.owner),
            c.population,
            u8::from(c.walls) + c.fort_tier(),
            covered,
            c.hp,
            view.era_of(c.owner),
        )
        .total,
        c.hp,
        data::UNIT_HP,
    )
}

/// A set of hexes with O(1) membership on the map (a bitmap beside the ordered set, which
/// keeps any iteration order identical to `BTreeSet<Hex>`).
#[derive(Clone, Debug, Default)]
pub struct HexSet {
    set: std::collections::BTreeSet<Hex>,
    bits: Vec<bool>,
    width: i32,
    height: i32,
}

impl HexSet {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            set: Default::default(),
            bits: vec![false; (width.max(0) * height.max(0)) as usize],
            width,
            height,
        }
    }

    fn index(&self, h: Hex) -> Option<usize> {
        let (c, r) = h.to_offset();
        (c >= 0 && r >= 0 && c < self.width && r < self.height)
            .then(|| (r * self.width + c) as usize)
    }

    pub fn insert(&mut self, h: Hex) -> bool {
        if let Some(i) = self.index(h) {
            self.bits[i] = true;
        }
        self.set.insert(h)
    }

    pub fn contains(&self, h: &Hex) -> bool {
        match self.index(*h) {
            Some(i) => self.bits[i],
            None => self.set.contains(h),
        }
    }

    #[inline]
    pub fn contains_index(&self, i: usize) -> bool {
        self.bits.get(i).copied().unwrap_or(false)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }
}

/// `neighbor_table` entry for a neighbour off the map.
pub(crate) const OFF_MAP: usize = u32::MAX as usize;

/// Map indices of every tile's six neighbours (`Hex::neighbors` order, `OFF_MAP` where off
/// the map), built once per map size and thread.
type NeighborTable = std::rc::Rc<Vec<[u32; 6]>>;

pub(crate) fn neighbor_table(width: i32, height: i32) -> NeighborTable {
    type NeighborSlot = Option<((i32, i32), NeighborTable)>;
    thread_local! {
        static TABLE: std::cell::RefCell<[NeighborSlot; 2]> =
            const { std::cell::RefCell::new([None, None]) };
    }
    TABLE.with(|cell| {
        {
            let mut slots = cell.borrow_mut();
            if let Some((dims, t)) = slots[0].as_ref()
                && *dims == (width, height)
            {
                return t.clone();
            }
            if let Some((dims, t)) = slots[1].as_ref()
                && *dims == (width, height)
            {
                let hit = t.clone();
                slots.swap(0, 1);
                return hit;
            }
        }
        let index = |h: Hex| -> u32 {
            let (c, r) = h.to_offset();
            if c < 0 || r < 0 || c >= width || r >= height {
                u32::MAX
            } else {
                (r * width + c) as u32
            }
        };
        let n = (width.max(0) * height.max(0)) as usize;
        let t: Vec<[u32; 6]> = (0..n)
            .map(|i| {
                let h = Hex::from_offset((i as i32) % width, (i as i32) / width);
                h.neighbors().map(index)
            })
            .collect();
        let t = std::rc::Rc::new(t);
        let mut slots = cell.borrow_mut();
        slots.swap(0, 1);
        slots[0] = Some(((width, height), t.clone()));
        t
    })
}

#[cfg(test)]
mod barbarian_peace_tests {
    //! Barbarians never attack the Celts (`PlayerView::is_threat`): they stay attack targets
    //! (`enemy_units`) but are no threat, danger or Settler risk for a Celtic viewer.
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::{Faction, UnitKind};

    #[test]
    fn a_barbarian_is_a_target_but_no_threat_to_the_celts() {
        for (faction, threatens) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
            let v = ViewBuilder::new(14, 10)
                .faction(faction)
                .city_with_detail(1, ME, off(4, 5), 3)
                .unit(2, PlayerId::BARBARIAN, UnitKind::Spearman, off(6, 5))
                .build();
            let ctx = Ctx::new(&v);
            assert_eq!(ctx.enemy_units.len(), 1, "{faction:?}: still a target");
            assert_eq!(
                ctx.threat_units.len(),
                usize::from(threatens),
                "{faction:?}"
            );
            assert_eq!(ctx.threat[0] > 0, threatens, "{faction:?}: city threat");
            let at = v.index(off(6, 5)).unwrap();
            assert_eq!(
                ctx.settler_danger[at], threatens,
                "{faction:?}: Settler danger"
            );
        }
    }
}

#[cfg(test)]
mod embarkation_tests {
    use super::*;
    use legatum_core::game::{new_game, spawn_unit};
    use legatum_core::*;

    #[test]
    fn ai_ctx_coast_cost_and_land_only_regions_agree_with_core() {
        let setup = GameSetup::standard(1, [Faction::Germany, Faction::India]);
        let mut s = new_game(&setup);
        let start = Hex::new(13, 24);
        let coast = Hex::new(12, 25);
        let dest = Hex::new(12, 26);

        for hex in s.map.hexes().collect::<Vec<_>>() {
            let i = s.map.index(hex).unwrap();
            s.players[0].explored.set(i);
        }
        let _u = spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, start);

        let v_before = player_view(&s, PlayerId(0));
        let ctx_before = Ctx::new(&v_before);
        assert_eq!(ctx_before.move_cost(coast), None);
        assert_eq!(ctx_before.region(coast), None);
        assert!(ctx_before.region(start).is_some());
        assert!(ctx_before.region(dest).is_some());

        s.player_mut(PlayerId(0)).techs.insert(TechId::Sailing);
        let v_after = player_view(&s, PlayerId(0));
        let ctx_after = Ctx::new(&v_after);
        assert_eq!(ctx_after.move_cost(coast), Some(1));
        assert_eq!(
            ctx_after.region(coast),
            None,
            "land_region must remain strictly land-only even after Currency"
        );

        // PlayerId(2) is an enemy/rival team (in standard co-op setup, PlayerId(0) and PlayerId(1) share Team 0).
        let rival = PlayerId(2);
        assert_ne!(s.team_of(rival), s.team_of(PlayerId(0)));
        s.map.get_mut(coast).unwrap().owner = Some(rival);
        let v_closed = player_view(&s, PlayerId(0));
        let ctx_closed = Ctx::new(&v_closed);
        assert_eq!(
            ctx_closed.move_cost(coast),
            None,
            "AI Ctx must respect closed foreign Coast borders at Peace"
        );
    }

    #[test]
    fn hard_planner_moves_and_lands_embarked_unit_across_coast() {
        let setup = GameSetup::standard(1, [Faction::Germany, Faction::India]);
        let mut s = new_game(&setup);
        let me = PlayerId(0);
        let foe = PlayerId(2);
        s.player_mut(me).techs.insert(TechId::Sailing);
        // Put Germany at war with PlayerId(2) so the Hard planner actively deploys our embarked unit.
        let my_team = s.team_of(me);
        let foe_team = s.team_of(foe);
        if let Some(dip) = s.diplomacy.as_mut() {
            for r in &mut dip.relations {
                if (r.a == my_team && r.b == foe_team) || (r.b == my_team && r.a == foe_team) {
                    r.state = legatum_core::diplomacy::RelationState::War;
                }
            }
        }
        // Build a small disconnected island separated by Coast from a Coast-embarked unit.
        let coast = Hex::new(12, 25);
        let shore = Hex::new(12, 26);
        let start = Hex::new(13, 24);
        assert_eq!(s.map.get(coast).unwrap().terrain, Terrain::Coast);
        assert!(s.map.get(shore).unwrap().terrain.is_land());
        assert!(s.map.get(start).unwrap().terrain.is_land());

        for hex in s.map.hexes().collect::<Vec<_>>() {
            let i = s.map.index(hex).unwrap();
            s.players[0].explored.set(i);
        }
        let embarked = spawn_unit(&mut s, me, UnitKind::Spearman, coast);
        let view = player_view(&s, me);
        let ctx = Ctx::new(&view);

        // Ctx::land_region stays strictly land-only, while Ctx::reachable connects Coast <-> land after Currency.
        assert_eq!(ctx.region(coast), None);
        assert!(
            ctx.reachable(coast, shore),
            "embarked unit on Coast must reach adjacent land via Ctx::reachable"
        );
        assert!(
            ctx.reachable(start, shore),
            "land regions connected by Coast must be reachable after Currency"
        );

        // Run the actual Hard AI planner on this view and verify it issues a valid move/landing order for the embarked unit.
        use crate::Brain;
        let orders =
            crate::ScriptedBrain::with_difficulty(Faction::Germany, 1, me, AiDifficulty::Hard)
                .orders(&view);
        let moved = orders.iter().any(|o| match *o {
            Order::MoveUnit { unit, to } => unit == embarked && to != coast,
            Order::MoveUnitPath { unit, to, .. } => unit == embarked && to != coast,
            _ => false,
        });
        assert!(
            moved,
            "Hard AI planner must move/land an embarked unit instead of trapping it on Coast; orders={orders:?}"
        );
        assert!(
            validate_orders(&s, me, &orders).is_empty(),
            "Hard AI orders for embarked unit must validate cleanly"
        );
    }
}

#[cfg(test)]
mod walls_hp_projection_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
    use legatum_core::game::{new_game, spawn_unit};
    use legatum_core::{
        AttackMode, BuildingKind, Faction, GameSetup, Order, PlayerId, UnitId, UnitKind, combat,
        data, forecast_attack_mode_quiet, forecast_city_strike_quiet, player_view,
    };
    use std::collections::BTreeMap;

    #[test]
    fn per_hit_walls_projection_matches_core_astra_claude_and_mixed_cover() {
        // 1. Astra counterexample: 2x40 raw on 30 walls_hp @ 50% -> core gives walls_hp=0, hp=180
        //    (pooled subtraction would wrongly give hp=190).
        let mut view = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 2)
            .walled_bar(1, 1)
            .build();
        view.cities[0].walls_hp = 30;
        let hits = [
            ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 50,
                expected_damage: 20,
            },
            ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 50,
                expected_damage: 20,
            },
        ];
        damage_tile_defender_hits(&mut view, off(6, 4), &hits, true);
        let c = &view.cities[0];
        assert_eq!(c.walls_hp, 0);
        assert_eq!(c.hp, 180);
        assert!(!c.walls);
        assert_eq!(c.walls_level, 0);
        assert_eq!(c.walls_upgrades, 0);
        assert_eq!(c.walls_max_hp, 0);

        // 2. Claude counterexample: 8x30 raw on 100 walls_hp @ 50% -> core gives walls_hp=0, hp=160
        //    (pooled subtraction gives 180; baseline damage_tile_defender gives 80).
        let mut view2 = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 2)
            .walled_bar(1, 1)
            .build();
        view2.cities[0].walls_hp = 100;
        let hits8 = [ProjectedCityHit {
            raw_damage: 30,
            wall_percent: 50,
            expected_damage: 15,
        }; 8];
        damage_tile_defender_hits(&mut view2, off(6, 4), &hits8, true);
        assert_eq!(view2.cities[0].walls_hp, 0);
        assert_eq!(view2.cities[0].hp, 160);
        assert!(!view2.cities[0].walls);

        // 3. Mixed cover in one stage (50%, 75%, 100%) matches sequential combat::city_hit exactly.
        let mut view3 = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 2)
            .walled_bar(1, 1)
            .build();
        view3.cities[0].walls_hp = 60;
        let mixed = [
            ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 50,
                expected_damage: 20,
            },
            ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 75,
                expected_damage: 30,
            },
            ProjectedCityHit {
                raw_damage: 50,
                wall_percent: 100,
                expected_damage: 50,
            },
        ];
        let mut exp_w = 60;
        let mut exp_hp = 200;
        for h in &mixed {
            let r = combat::city_hit(exp_w, exp_hp, h.raw_damage, h.wall_percent);
            exp_w -= r.walls;
            exp_hp -= r.hp;
        }
        damage_tile_defender_hits(&mut view3, off(6, 4), &mixed, true);
        assert_eq!(view3.cities[0].walls_hp, exp_w);
        assert_eq!(view3.cities[0].hp, exp_hp);
        assert!(!view3.cities[0].walls);
    }

    #[test]
    fn walls_breach_destroys_walls_stops_city_fire_preserves_constantinople_and_garrison_bleed() {
        // 1. Constantinople breach clears walls/level/upgrades/forts, preserves constantinople_walls,
        //    and removes phantom post-breach city strike and wall defense.
        let mut view = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 3)
            .walled_bar(1, 1)
            .unit(10, ME, UnitKind::Archer, off(4, 4))
            .unit(11, ME, UnitKind::Spearman, off(5, 4))
            .build();
        {
            let c = &mut view.cities[0];
            c.walls_level = 5;
            c.walls_upgrades = 2;
            c.citadel = true;
            c.star_fort = true;
            c.constantinople_walls = true;
            c.walls_max_hp = combat::walls_max_hp_upgraded(5, 2, true);
            c.walls_hp = 25;
        }
        assert!(
            forecast_city_strike_quiet(&view, &view.cities[0], &view.units[1], off(5, 4)).is_some()
        );
        let def_before =
            forecast_attack_mode_quiet(&view, UnitId(11), off(6, 4), AttackMode::Melee)
                .unwrap()
                .defender_strength
                .total;
        damage_tile_defender_hits(
            &mut view,
            off(6, 4),
            &[ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 100,
                expected_damage: 40,
            }],
            true,
        );
        let c = &view.cities[0];
        assert_eq!(c.walls_hp, 0);
        assert_eq!(c.hp, 185);
        assert!(!c.walls);
        assert_eq!(c.walls_level, 0);
        assert_eq!(c.walls_upgrades, 0);
        assert_eq!(c.walls_max_hp, 0);
        assert!(!c.citadel);
        assert!(!c.star_fort);
        assert!(c.constantinople_walls);
        assert!(
            forecast_city_strike_quiet(&view, &view.cities[0], &view.units[1], off(5, 4)).is_none(),
            "breached city must not fire phantom post-breach city strike"
        );
        let def_after = forecast_attack_mode_quiet(&view, UnitId(11), off(6, 4), AttackMode::Melee)
            .unwrap()
            .defender_strength
            .total;
        assert!(
            def_after < def_before,
            "breached city must lose Walls defense bonus ({def_before} -> {def_after})"
        );

        // 2. Garrison bleed is strictly 0 while walls absorb the hit, and carries after breach+overkill.
        let mut gview = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 2)
            .walled_bar(1, 1)
            .unit(20, ENEMY, UnitKind::Spearman, off(6, 4))
            .build();
        gview.cities[0].hp = 10;
        gview.cities[0].walls_hp = 50;
        damage_tile_defender_hits(
            &mut gview,
            off(6, 4),
            &[ProjectedCityHit {
                raw_damage: 40,
                wall_percent: 50,
                expected_damage: 20,
            }],
            true,
        );
        assert_eq!(gview.cities[0].walls_hp, 30);
        assert_eq!(gview.cities[0].hp, 10);
        assert_eq!(
            gview.units.iter().find(|u| u.id == UnitId(20)).unwrap().hp,
            100,
            "garrison must take 0 bleed while walls hold"
        );
        // Second hit breaches remaining 30 walls, empties 10 city HP, and spills past into garrison.
        damage_tile_defender_hits(
            &mut gview,
            off(6, 4),
            &[ProjectedCityHit {
                raw_damage: 90,
                wall_percent: 100,
                expected_damage: 40,
            }],
            true,
        );
        assert_eq!(gview.cities[0].walls_hp, 0);
        assert_eq!(gview.cities[0].hp, 0);
        assert!(!gview.cities[0].walls);
        let gar_hp = gview
            .units
            .iter()
            .find(|u| u.id == UnitId(20))
            .map_or(0, |u| u.hp);
        assert!(
            gar_hp < 100,
            "overkill past breached city must bleed garrison (got hp={gar_hp})"
        );

        // 3. Unwalled control is bit-identical to legacy damage_tile_defender.
        let mut u1 = ViewBuilder::new(12, 8)
            .city(1, ENEMY, off(6, 4), 2)
            .unit(20, ENEMY, UnitKind::Spearman, off(6, 4))
            .build();
        u1.cities[0].hp = 120;
        let mut u2 = u1.clone();
        damage_tile_defender(&mut u1, off(6, 4), 150);
        damage_tile_defender_hits(
            &mut u2,
            off(6, 4),
            &[
                ProjectedCityHit {
                    raw_damage: 70,
                    wall_percent: 100,
                    expected_damage: 70,
                },
                ProjectedCityHit {
                    raw_damage: 80,
                    wall_percent: 100,
                    expected_damage: 80,
                },
            ],
            true,
        );
        assert_eq!(u1.cities[0].hp, u2.cities[0].hp);
        assert_eq!(
            u1.units.iter().find(|u| u.id == UnitId(20)).map(|u| u.hp),
            u2.units.iter().find(|u| u.id == UnitId(20)).map(|u| u.hp)
        );
    }

    #[test]
    fn melee_forecast_siege_rounds_and_city_assault_honor_walls_bar() {
        // 1. Real core GameState vs ProjectedCityHit + military::melee_forecast wall_pct check.
        let setup = GameSetup::standard(7, [Faction::Germany, Faction::Rome]);
        let mut st = new_game(&setup);
        let me = PlayerId(0);
        let foe = PlayerId(2);
        st.setup.legacy_all_war = true;
        st.diplomacy = None; // all-war for clean tactical shot forecast
        let (&c1, c1_pos) = st
            .cities
            .iter()
            .find(|(_, c)| c.owner == foe)
            .map(|(id, c)| (id, c.pos))
            .expect("foe city");
        {
            let city = st.cities.get_mut(&c1).unwrap();
            city.buildings.insert(BuildingKind::Walls);
            city.walls_level = 1;
            city.walls_damage = city.walls_max_hp() - 20; // 20 walls HP left
            city.hp = data::CITY_HP;
        }
        // Flatten surrounding tiles to clear Plains so Archer LOS to c1_pos is unobstructed.
        for h in c1_pos.within(2) {
            if let Some(t) = st.map.get_mut(h) {
                t.terrain = Terrain::Plains;
            }
        }
        let land_adj: Vec<Hex> = c1_pos
            .neighbors()
            .into_iter()
            .filter(|&h| st.map.get(h).is_some_and(|t| t.terrain.is_land()))
            .collect();
        let spear_pos = land_adj[0];
        let archer_pos = spear_pos
            .neighbors()
            .into_iter()
            .find(|&h| {
                h.distance(c1_pos) == 2
                    && st.map.get(h).is_some_and(|t| t.terrain.is_land())
                    && !st.units.values().any(|u| u.pos == h)
            })
            .expect("land hex at dist 2");
        st.units
            .retain(|_, u| u.pos != c1_pos && u.pos != spear_pos && u.pos != archer_pos);
        let archer = spawn_unit(&mut st, me, UnitKind::Archer, archer_pos);
        let spear = spawn_unit(&mut st, me, UnitKind::Spearman, spear_pos);
        for hex in st.map.hexes().collect::<Vec<_>>() {
            let i = st.map.index(hex).unwrap();
            st.players[0].explored.set(i);
        }
        let view = player_view(&st, me);

        let shot = forecast_attack_mode_quiet(&view, archer, c1_pos, AttackMode::Ranged)
            .expect("archer shot");
        assert_eq!(shot.walls.expect("walled forecast").percent, 50);

        let mut projected = view.clone_for_combat_sim();
        let hit = ProjectedCityHit::from_forecast(&shot);
        damage_tile_defender_hits(&mut projected, c1_pos, &[hit], true);
        let mut orders = BTreeMap::new();
        orders.insert(
            me,
            vec![Order::RangedAttack {
                unit: archer,
                target: c1_pos,
            }],
        );
        let mut after = st.clone();
        legatum_core::rules::play_tactical_turn(&mut after, &orders);
        let core_c = &after.cities[&c1];
        let proj_c = projected.cities.iter().find(|c| c.pos == c1_pos).unwrap();
        assert_eq!(proj_c.walls_hp, core_c.walls_hp());
        assert_eq!(proj_c.hp, core_c.hp);
        assert_eq!(
            proj_c.walls,
            core_c.buildings.contains(&BuildingKind::Walls)
        );

        // military::melee_forecast with queued uncovered Archer matches core wall_percent drain
        // (legacy raw drain would consume raw >= 20 and falsely breach walls!).
        let mut p = planner(&view, 7);
        p.orders.push(Order::RangedAttack {
            unit: archer,
            target: c1_pos,
        });
        let mf = p
            .melee_forecast(view.units.iter().find(|u| u.id == spear).unwrap(), c1_pos)
            .expect("melee forecast");
        let expected_after =
            forecast_attack_mode_quiet(&projected, spear, c1_pos, AttackMode::Melee).unwrap();
        assert_eq!(mf.walls.map(|w| w.hp), expected_after.walls.map(|w| w.hp));
        assert_eq!(mf.defender_hp, expected_after.defender_hp);

        // 2. opportunity::forecast_siege & city_assault: a walled city with 500 walls_hp + 10 hp
        //    cannot fall in 1 turn to a single Archer + Spearman (legacy damage_tile_defender
        //    ignores walls_hp and falsely projects a 1-turn capture!).
        let mut v_bar = ViewBuilder::new(16, 10)
            .city(9, ENEMY, off(8, 5), 2)
            .walled_bar(9, 9)
            .unit(1, ME, UnitKind::Archer, off(6, 5))
            .unit(2, ME, UnitKind::Spearman, off(7, 5))
            .build();
        v_bar.cities[0].hp = 10;
        let mut pb = planner(&v_bar, 7);
        pb.difficulty = legatum_core::AiDifficulty::Hard;
        let city_view = v_bar.cities[0].clone();
        let u1 = v_bar.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        let u2 = v_bar.units.iter().find(|u| u.id == UnitId(2)).unwrap();
        let force = vec![(u1, off(6, 5), 0), (u2, off(7, 5), 0)];
        assert!(
            pb.forecast_siege_rounds(&v_bar, &city_view, &force, &[], Some(1))
                .is_none(),
            "500 walls_hp + 10 hp city must never forecast 1-turn capture"
        );
        pb.plan_military();
        assert!(
            !pb.orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit: UnitId(2), to } if *to == off(8, 5))),
            "Hard military planner must not storm into intact 500 walls_hp bar (orders={:?})",
            pb.orders
        );
    }
}
