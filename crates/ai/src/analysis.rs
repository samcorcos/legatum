//! Facts derived once per turn from a PlayerView: who is hostile, where threats are, which tiles
//! are frontier, which sites are worth settling, and cheapest-path distance fields.
//!
//! Everything here iterates in a defined order (view vectors sorted by id, tiles by index).

use legatum_core::kind_set::KindSet;
use legatum_core::rules::barbarians::{RETREAT_HP, SIEGE_TURNS};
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
    /// The barbarian part of `threat`. `raid_threat` is the part that can break into a city.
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
    /// Lazy per-defender land connectivity labels for components touching `own_cities`, under
    /// prospective war against `self.view.team` (explored land only, Mountains iff
    /// `can_cross_mountains(defender)`, borders via `passage_allowed` plus `self.view.team`).
    defender_land_regions: std::cell::RefCell<BTreeMap<PlayerId, Vec<u32>>>,
    /// Connected components of explored tiles passable to our units (`move_costs != 0`):
    /// matches `land_region` before Currency and includes Coast crossings once embarked.
    /// Encoded as `0 = None`, `root + 1 = Some(root)`.
    pub(crate) move_region: Vec<u32>,
    /// `move_cost` per tile (`0` = impassable, else step cost).
    pub(crate) move_costs: Vec<u8>,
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
            defender_land_regions: std::cell::RefCell::new(BTreeMap::new()),
            move_region: Vec::new(),
            move_costs: Vec::new(),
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
        self.move_costs[i] != 0 && self.view.tiles[i].terrain.is_some_and(Terrain::is_land)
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
            && self.view.can_cross_ocean(self.view.me) == p.view.can_cross_ocean(p.view.me)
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

    /// The power of the raiders in sight who can break into `c`, or 0 when they can't. They judge a
    /// city as barbarians do (`rules/barbarians.rs::city_prize`): its Walls can't fire, together
    /// they would take it to 0 HP within `SIEGE_TURNS`, and one of them can walk in. Hurt raiders
    /// go home and a camp's guard never leaves, so neither counts.
    pub(crate) fn raid_threat(&self, c: &CityView) -> i32 {
        if legatum_core::city_fires(c) {
            return 0;
        }
        let view = self.view;
        let defense = combat::city_defense_vs_total(
            view.rule_experiments,
            view.faction_of(c.owner),
            c.population,
            c.wall_defense(),
            0,
            c.hp,
            view.era_of(c.owner),
        );
        let (mut power, mut blows, mut walks_in) = (0, 0, false);
        for u in self.threat_units.iter().filter(|u| {
            u.owner.is_barbarian()
                && u.military
                && u.kind != UnitKind::Scout
                && u.hp >= RETREAT_HP
                && u.pos.distance(c.pos) <= THREAT_RADIUS
                && !view.barbarian_camps.iter().any(|camp| camp.pos == u.pos)
                && self.enemy_reachable(u, c.pos)
        }) {
            let faction = view.faction_of(u.owner);
            // They leave promotions out when they judge a city (`rules/barbarians.rs::attack_of`).
            let rookie = UnitView {
                level: 0,
                ..(*u).clone()
            };
            let attack = if u.ranged > 0 {
                crate::strength::ranged_total(view, faction, &rookie, u.hp)
            } else {
                crate::strength::attack_total(view, faction, &rookie, u.hp)
            };
            blows += combat::damage(attack, defense, 100);
            power += threat_power(view, u);
            walks_in |= crate::composition::charges(u.kind);
        }
        if walks_in && blows * SIEGE_TURNS >= c.hp {
            power
        } else {
            0
        }
    }

    /// Whether `from` owned or occupied by `defender` can reach `to` (one of our own cities) over
    /// explored passable land once `defender` joins a war against our team (`self.view.team`).
    ///
    /// Uses only public/explored `PlayerView` data:
    /// - Explored tiles only; Ocean and Coast are impassable (strictly land-connected).
    /// - Mountains are passable iff `view.can_cross_mountains(defender)` (e.g. Switzerland).
    /// - Borders: unowned tiles, our team's territory (war target), and any owner `defender` may
    ///   legally enter (`passage_allowed`: its own team, allies including the war target, active
    ///   enemies, Open Borders); closed neutral borders block passage.
    pub(crate) fn defender_land_reachable(&self, defender: PlayerId, from: Hex, to: Hex) -> bool {
        let (Some(a), Some(b)) = (self.view.index(from), self.view.index(to)) else {
            return false;
        };
        let mut cache = self.defender_land_regions.borrow_mut();
        let regions = cache.entry(defender).or_insert_with(|| {
            let v = self.view;
            let n = v.tiles.len();
            let crosses_mountains = v.can_cross_mountains(defender);
            let mut open_owner = [false; 256];
            for p in &v.players {
                open_owner[p.id.0 as usize] =
                    p.team == v.team || v.passage_allowed(defender, UnitKind::Spearman, Some(p.id));
            }
            open_owner[PlayerId::BARBARIAN.0 as usize] =
                v.passage_allowed(defender, UnitKind::Spearman, Some(PlayerId::BARBARIAN));
            let passable = |i: usize| -> bool {
                let tile = &v.tiles[i];
                if !tile.explored {
                    return false;
                }
                let terrain_ok = match tile.terrain {
                    Some(Terrain::Mountains) => crosses_mountains,
                    Some(t) => t.is_land(),
                    None => false,
                };
                if !terrain_ok {
                    return false;
                }
                tile.owner.is_none_or(|o| open_owner[o.0 as usize])
            };
            let mut regs = vec![0u32; n];
            let table = neighbor_table(v.width, v.height);
            let mut stack = Vec::with_capacity(64);
            for home in &self.own_cities {
                let Some(start) = v.index(home.pos) else {
                    continue;
                };
                if regs[start] != 0 || !passable(start) {
                    continue;
                }
                let label = (start as u32) + 1;
                regs[start] = label;
                stack.push(start);
                while let Some(i) = stack.pop() {
                    for &j in &table[i] {
                        let j = j as usize;
                        if j != OFF_MAP && regs[j] == 0 && passable(j) {
                            regs[j] = label;
                            stack.push(j);
                        }
                    }
                }
            }
            regs
        });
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
                || ((p >> legatum_core::view::PACKED_COST_SHIFT) == 0
                    && !(v.can_cross_ocean(v.me) && (p & legatum_core::view::PACKED_COAST) != 0))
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

/// Whether `u`, standing in `city`, would defend it against us (`view.me`, the attacker): its
/// owner's team's soldier, or another empire's at War with us. One at Peace with us steps aside,
/// and so does a Celtic one for barbarians (core `rules::occupation::shielded_from`).
pub(crate) fn defends_city(view: &PlayerView, u: &UnitView, city: &CityView) -> bool {
    u.military
        && u.pos == city.pos
        && (view.same_team(u.owner, city.owner) || view.is_threat(u.owner, view.me))
}

/// How dangerous an enemy unit is to things near it (its best attack, scaled by HP).
pub fn threat_power(view: &PlayerView, u: &UnitView) -> i32 {
    let melee = crate::strength::attack_total(view, view.faction_of(u.owner), u, u.hp);
    let ranged = if u.ranged > 0 {
        crate::strength::ranged_total(view, view.faction_of(u.owner), u, u.hp)
    } else {
        0
    };
    scaled(melee.max(ranged), u.hp, data::UNIT_HP)
}

/// A unit's melee attack weight.
pub fn attack_power(view: &PlayerView, u: &UnitView) -> i32 {
    scaled(
        crate::strength::attack_total(view, view.faction_of(u.owner), u, u.hp),
        u.hp,
        data::UNIT_HP,
    )
}

/// A unit's weight when attacking: its ranged strength for ranged units, else melee, and the
/// stronger of the two for a unit with both (the Keshig charges or shoots).
pub fn offense_power(view: &PlayerView, u: &UnitView) -> i32 {
    if u.ranged > 0 {
        let ranged = scaled(
            crate::strength::ranged_total(view, view.faction_of(u.owner), u, u.hp),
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
        crate::strength::defense_total(view, view.faction_of(u.owner), u, u.hp, terrain, u.fortify),
        u.hp,
        data::UNIT_HP,
    )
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
                city.wall_defense(),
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
                    let defense = crate::strength::defense_total(
                        view,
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
            c.wall_defense(),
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
            c.wall_defense(),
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

    pub fn iter(&self) -> impl Iterator<Item = &Hex> {
        self.set.iter()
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
    fn normal_planner_moves_and_lands_embarked_unit_across_coast() {
        let setup = GameSetup::standard(1, [Faction::Germany, Faction::India]);
        let mut s = new_game(&setup);
        let me = PlayerId(0);
        let foe = PlayerId(2);
        s.player_mut(me).techs.insert(TechId::Sailing);
        // Put Germany at war with PlayerId(2) so the Normal planner actively deploys our embarked unit.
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

        // Run the actual Normal AI planner on this view and verify it issues a valid move/landing order for the embarked unit.
        use crate::Brain;
        let orders =
            crate::ScriptedBrain::with_difficulty(Faction::Germany, 1, me, AiDifficulty::Normal)
                .orders(&view);
        let moved = orders.iter().any(|o| match *o {
            Order::MoveUnit { unit, to } => unit == embarked && to != coast,
            Order::MoveUnitPath { unit, to, .. } => unit == embarked && to != coast,
            _ => false,
        });
        assert!(
            moved,
            "Normal AI planner must move/land an embarked unit instead of trapping it on Coast; orders={orders:?}"
        );
        assert!(
            validate_orders(&s, me, &orders).is_empty(),
            "Normal AI orders for embarked unit must validate cleanly"
        );
    }

    /// Barbarians near a city count toward `raid_threat` only when they can break into it.
    #[test]
    fn raid_threat_counts_only_barbarians_who_can_break_in() {
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::view::BarbarianCampView;
        let city = off(8, 8);
        let (left, right) = (off(10, 7), off(10, 9));
        let raid = |spears: &[Hex], archer: bool, faction: Faction| {
            let mut b = ViewBuilder::new(24, 16)
                .faction(faction)
                .city(1, ME, city, 2);
            for (i, pos) in spears.iter().enumerate() {
                b = b.unit(50 + i as u32, PlayerId::BARBARIAN, UnitKind::Spearman, *pos);
            }
            if archer {
                b = b.unit(60, PlayerId::BARBARIAN, UnitKind::Archer, off(10, 8));
            }
            b.build()
        };
        let threat = |v: &PlayerView| {
            let ctx = Ctx::new(v);
            ctx.raid_threat(ctx.own_cities[0])
        };
        let two = raid(&[left, right], false, Faction::Athens);
        assert_eq!(threat(&two), Ctx::new(&two).barbarian_threat[0]);
        assert!(threat(&two) > 0);
        let one = raid(&[left], false, Faction::Athens);
        assert!(Ctx::new(&one).barbarian_threat[0] > 0);
        assert_eq!(threat(&one), 0, "one raider cannot break a healthy city");
        assert_eq!(
            threat(&raid(&[left, right], true, Faction::Celts)),
            0,
            "spared"
        );
        let mut damaged = one.clone();
        damaged.cities[0].hp = 40;
        assert!(threat(&damaged) > 0, "one is enough for a damaged city");
        let mut archer = raid(&[], true, Faction::Athens);
        archer.cities[0].hp = 40;
        assert_eq!(threat(&archer), 0, "an Archer cannot walk in");
        let mut walled = two.clone();
        walled.cities[0].walls = true;
        assert_eq!(threat(&walled), 0, "Walls that fire");
        let mut hurt = two.clone();
        hurt.units.iter_mut().for_each(|u| u.hp = 30);
        assert_eq!(threat(&hurt), 0, "hurt raiders go home");
        let breaks_in_at = |cut: i32, level: u8| {
            let mut v = two.clone();
            v.units.iter_mut().for_each(|u| u.handicap = cut);
            v.units[0].level = level;
            (1..=v.cities[0].max_hp)
                .rev()
                .find(|&hp| {
                    v.cities[0].hp = hp;
                    threat(&v) > 0
                })
                .unwrap()
        };
        assert!(breaks_in_at(20, 0) < breaks_in_at(0, 0), "weaker raiders");
        // The garrison of a fallen Byzantine town keeps its promotions as it turns barbarian.
        assert_eq!(breaks_in_at(20, 1), breaks_in_at(20, 0), "promoted raider");
        let mut guard = two.clone();
        guard.barbarian_camps.push(BarbarianCampView {
            pos: left,
            visible: true,
        });
        assert_eq!(threat(&guard), 0, "a camp's guard never leaves it");
        let mut mixed = ViewBuilder { view: two.clone() }
            .unit(70, PlayerId::BARBARIAN, UnitKind::Spearman, off(8, 10))
            .unit_hp(71, PlayerId::BARBARIAN, UnitKind::Spearman, off(8, 6), 30)
            .build();
        mixed.barbarian_camps.push(BarbarianCampView {
            pos: off(8, 10),
            visible: true,
        });
        assert_eq!(
            threat(&mixed),
            threat(&two),
            "a guard and a hurt raider add nothing to a real raid"
        );
        let mut cut_off = two.clone();
        for h in city.ring(1) {
            let i = cut_off.index(h).unwrap();
            cut_off.tiles[i].terrain = Some(Terrain::Mountains);
        }
        assert_eq!(threat(&cut_off), 0, "raiders with no way in");
    }
}
