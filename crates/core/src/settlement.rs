//! Settlement advice from PlayerView alone. Shared by the AI and the map, including every
//! integer scoring step. The view carries only an anonymous real-city spacing mask for explored
//! tiles; no state, validation oracle, hidden terrain or unseen unit is read here.
use crate::data::{
    self, CITY_WORK_RADIUS, INDIA_CAPITAL_RADIUS, INDIA_NETWORK_PERCENT_PER_CITY,
    INDIA_NETWORK_RADIUS, india_distance_loss_percent,
};
use crate::economy::tile_score;
use crate::experiments::FactionRule;
use crate::resources;
use crate::resources::Resource;
use crate::view::{PlayerView, UnitView};
use crate::wonders::Wonder;
use crate::{CityFocus, Faction, Hex, PlayerId, Terrain, UnitKind, Yields};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const RECOMMEND_TRAVEL_TURNS: i32 = 6;
pub const MIN_SITE_SCORE: i32 = 60;
pub const MAX_SITE_DISTANCE: i32 = 10;

/// "1 turn", "2 turns".
fn counted(n: i32, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// The same predicate used by founding resolution; callers supply only the cities they know.
pub fn legal_site(
    owner: PlayerId,
    gap: i32,
    terrain: Terrain,
    tile_owner: Option<PlayerId>,
    pos: Hex,
    cities: impl IntoIterator<Item = Hex>,
) -> bool {
    terrain.is_land()
        && terrain.move_cost().is_some()
        && tile_owner.is_none_or(|o| o == owner)
        && cities.into_iter().all(|h| h.distance(pos) > gap)
}

pub fn known_legal_site(view: &PlayerView, pos: Hex) -> bool {
    view.tile(pos).is_some_and(|t| {
        t.explored
            && t.wonder.is_none()
            && t.terrain.is_some_and(|terrain| {
                legal_site(
                    view.me,
                    view.rule_experiments.min_city_gap(view.faction_of(view.me)),
                    terrain,
                    t.owner,
                    pos,
                    view.cities.iter().map(|c| c.pos),
                )
            })
    }) && !view.city_gap_blocked.contains(&pos)
        && !view.failed_city_sites.contains(&pos)
}

/// Why a tile the viewer knows is not a legal city site, in the order `check_found_city`
/// reports it. `None` exactly when `known_legal_site` holds, so the Settle lens can tint every
/// legal tile and explain every other one from the same rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteBlocker {
    Unexplored,
    Water(Terrain),
    Impassable(Terrain),
    Wonder(Wonder),
    /// Inside another team's border.
    Foreign(PlayerId),
    /// Within the viewer's founding distance of a city (or on it, distance 0).
    TooClose {
        city: String,
        owner: PlayerId,
        distance: i32,
    },
    /// A real city is within the founding gap, but its identity is not in this view.
    CityTooClose,
    /// A founding here already failed: an unseen city must stand nearby.
    FailedBefore,
}

pub fn site_blocker(view: &PlayerView, pos: Hex) -> Option<SiteBlocker> {
    let t = view.tile(pos)?;
    let Some(terrain) = t.terrain.filter(|_| t.explored) else {
        return Some(SiteBlocker::Unexplored);
    };
    if let Some(wonder) = t.wonder {
        return Some(SiteBlocker::Wonder(wonder));
    }
    if !terrain.is_land() {
        return Some(SiteBlocker::Water(terrain));
    }
    if terrain.move_cost().is_none() {
        return Some(SiteBlocker::Impassable(terrain));
    }
    if let Some(owner) = t.owner.filter(|&o| o != view.me) {
        return Some(SiteBlocker::Foreign(owner));
    }
    if let Some(near) = view
        .cities
        .iter()
        .filter(|c| {
            c.pos.distance(pos) <= view.rule_experiments.min_city_gap(view.faction_of(view.me))
        })
        .min_by_key(|c| (c.pos.distance(pos), c.id))
    {
        return Some(SiteBlocker::TooClose {
            city: near.name.clone(),
            owner: near.owner,
            distance: near.pos.distance(pos),
        });
    }
    if view.city_gap_blocked.contains(&pos) {
        return Some(SiteBlocker::CityTooClose);
    }
    view.failed_city_sites
        .contains(&pos)
        .then_some(SiteBlocker::FailedBefore)
}

/// `site_blocker` for every tile of the view, in tile-index order. The app asks once per view and looks
/// tiles up, instead of sending the whole view across for each hovered tile.
pub fn site_blockers(view: &PlayerView) -> Vec<Option<SiteBlocker>> {
    (0..view.tiles.len())
        .map(|i| site_blocker(view, hex_at(view, i)))
        .collect()
}

/// How good a site is on a fixed scale that means the same on every map and in every game.
/// The measure is `SettlementSite::quality` (`base_site_score`): the city's Food, Production and Gold
/// over its three-hex work radius (the outer ring at half weight), known resources, nearby
/// natural wonders, less foreign land. It ignores where the Settler stands, travel, threats and
/// the viewer's other cities, so the same tile reads the same for everyone who knows the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SiteBand {
    Poor,
    Fair,
    Good,
    Great,
    Exceptional,
}

impl SiteBand {
    pub const ALL: [SiteBand; 5] = [
        Self::Poor,
        Self::Fair,
        Self::Good,
        Self::Great,
        Self::Exceptional,
    ];

    /// The band a quality value falls in (`SITE_BAND_FLOORS`).
    pub fn of(quality: i32) -> Self {
        Self::ALL[SITE_BAND_FLOORS
            .iter()
            .filter(|&&floor| quality >= floor)
            .count()]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Poor => "Poor",
            Self::Fair => "Fair",
            Self::Good => "Good",
            Self::Great => "Great",
            Self::Exceptional => "Exceptional",
        }
    }
}

/// Lowest quality of Fair, Good, Great and Exceptional. Recalibrated (2026-12-06, #932) after
/// `site_potential` began counting water yields (`Coast`/`Ocean`) and `Fish`, from 385,566 legal
/// sites across generated standard maps (11 factions, fully explored, no borders): the median site
/// scores 222, the 10th percentile 153, the 90th 311 and the 99th 384. These floors keep the
/// original target split (~15% Poor, ~20% Fair, ~37% Good, ~19% Great, ~9% Exceptional).
/// `site_band_floors_split_generated_maps` pins the shape. Change them only with a new
/// calibration; the app reads them from `rules.generated.json` (`ui_rules` test).
pub const SITE_BAND_FLOORS: [i32; 4] = [165, 200, 260, 315];

/// Visit every in-bounds tile index within hex `radius` of `center_idx` by contiguous odd-r row
/// slices, avoiding per-tile `hex_at` div/mod and `view.index` bounds checks.
#[inline]
pub fn for_each_within(
    width: i32,
    height: i32,
    center_idx: usize,
    radius: i32,
    mut f: impl FnMut(usize),
) {
    if radius < 0 || width <= 0 || height <= 0 {
        return;
    }
    let c0 = (center_idx as i32) % width;
    let r0 = (center_idx as i32) / width;
    let parity = r0 & 1;
    let dr_lo = (-radius).max(-r0);
    let dr_hi = radius.min(height - 1 - r0);
    for dr in dr_lo..=dr_hi {
        let r = r0 + dr;
        let lo = (-radius).max(-dr - radius);
        let hi = radius.min(-dr + radius);
        let shift = (dr + parity - ((parity + dr) & 1)) >> 1;
        let c_lo = (c0 + lo + shift).max(0);
        let c_hi = (c0 + hi + shift).min(width - 1);
        if c_lo <= c_hi {
            let row_base = (r * width) as usize;
            for j in (row_base + c_lo as usize)..=(row_base + c_hi as usize) {
                f(j);
            }
        }
    }
}

/// Like [`for_each_within`], passing `is_outer = (distance == radius)` to `f`.
#[inline]
fn for_each_within_ring(
    width: i32,
    height: i32,
    center_idx: usize,
    radius: i32,
    mut f: impl FnMut(usize, bool),
) {
    if radius < 0 || width <= 0 || height <= 0 {
        return;
    }
    let c0 = (center_idx as i32) % width;
    let r0 = (center_idx as i32) / width;
    let parity = r0 & 1;
    let dr_lo = (-radius).max(-r0);
    let dr_hi = radius.min(height - 1 - r0);
    for dr in dr_lo..=dr_hi {
        let r = r0 + dr;
        let lo = (-radius).max(-dr - radius);
        let hi = radius.min(-dr + radius);
        let shift = (dr + parity - ((parity + dr) & 1)) >> 1;
        let left = c0 + lo + shift;
        let right = c0 + hi + shift;
        let c_lo = left.max(0);
        let c_hi = right.min(width - 1);
        if c_lo > c_hi {
            continue;
        }
        let row_base = (r * width) as usize;
        if dr.abs() == radius {
            for j in (row_base + c_lo as usize)..=(row_base + c_hi as usize) {
                f(j, true);
            }
        } else {
            let mut inner_lo = c_lo;
            let mut inner_hi = c_hi;
            if c_lo == left {
                f(row_base + c_lo as usize, true);
                inner_lo += 1;
            }
            if c_hi == right && c_hi >= inner_lo {
                f(row_base + c_hi as usize, true);
                inner_hi -= 1;
            }
            if inner_lo <= inner_hi {
                for j in (row_base + inner_lo as usize)..=(row_base + inner_hi as usize) {
                    f(j, false);
                }
            }
        }
    }
}

/// Odd-r `(dc, dr)` neighbor offsets matching `crate::hex::DIRECTIONS` (`0..6`) for even and odd rows.
const ODD_R_NEIGHBORS: [[(i32, i32); 6]; 2] = [
    [(1, 0), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1)],
    [(1, 0), (1, -1), (0, -1), (-1, 0), (0, 1), (1, 1)],
];

/// A visible foreign border is evidence of a city within the work radius (claims can reach
/// farther, but most land a city claims lies within the radius it works). Mark sites that
/// could violate spacing around an unseen center consistent with that evidence. Visible
/// empty land, impassable known terrain and spacing from known cities rule centers out.
/// This is conservative advice, not a change to founding legality or a hidden-state query.
pub fn border_city_risks(view: &PlayerView) -> Vec<bool> {
    let n = view.tiles.len();
    let w = view.width;
    let h = view.height;
    let mut near_city: Vec<bool> = Vec::new();
    let mut centers: Vec<bool> = Vec::new();
    let mut center_indices: Vec<usize> = Vec::new();
    let mut gap = 0;
    for (i, tile) in view.tiles.iter().enumerate() {
        if !tile.visible || !tile.owner.is_some_and(|owner| owner != view.me) {
            continue;
        }
        if centers.is_empty() {
            gap = view.rule_experiments.min_city_gap(view.faction_of(view.me));
            near_city = vec![false; n];
            for c in &view.cities {
                if let Some(ci) = view.index(c.pos) {
                    for_each_within(w, h, ci, gap, |j| near_city[j] = true);
                }
            }
            centers = vec![false; n];
        }
        for_each_within(w, h, i, CITY_WORK_RADIUS, |j| {
            if centers[j] || near_city[j] {
                return;
            }
            let possible = &view.tiles[j];
            if !possible.visible
                && possible
                    .terrain
                    .is_none_or(|t| t.is_land() && t.move_cost().is_some())
            {
                centers[j] = true;
                center_indices.push(j);
            }
        });
    }
    let mut risks = vec![false; n];
    if center_indices.is_empty() {
        return risks;
    }
    for i in center_indices {
        for_each_within(w, h, i, gap, |j| risks[j] = true);
    }
    risks
}

#[inline]
fn hex_at(view: &PlayerView, i: usize) -> Hex {
    Hex::from_offset(i as i32 % view.width, i as i32 / view.width)
}

/// Start-of-turn bonus moves when a unit begins its turn on tile `i` (`rules::units::reset_turn`):
/// +1 on a road (+2 once `view.me` knows Railways), or +1 on Coast when able to embark.
#[inline]
fn turn_start_bonus_packed(p: u16, has_railways: bool, can_embark: bool) -> i32 {
    if (p & crate::view::PACKED_ROAD) != 0 {
        if has_railways {
            data::RAILWAY_MOVES
        } else {
            data::ROAD_MOVES
        }
    } else if (p & crate::view::PACKED_COAST) != 0 && can_embark {
        data::COAST_MOVES
    } else {
        0
    }
}

#[cfg(test)]
fn turn_start_bonus(view: &PlayerView, unit: &UnitView, i: usize) -> i32 {
    let has_railways = view.research.known.contains(&crate::TechId::Railways);
    let can_embark = view.can_embark_coast(unit.owner);
    let t = &view.tiles[i];
    if t.road != 0 {
        if has_railways {
            data::RAILWAY_MOVES
        } else {
            data::ROAD_MOVES
        }
    } else if t
        .terrain
        .is_some_and(|t| view.rule_experiments.embarked_on(t))
        && can_embark
    {
        data::COAST_MOVES
    } else {
        0
    }
}

const TRAVEL_BLOCKED: u8 = 1 << 0;
const TRAVEL_NEUTRAL: u8 = 1 << 1;
const TRAVEL_OFF_MAP: u16 = u16::MAX;

/// Reusable scratch buffers for `travel_field_into` so `travel_field` and `known_threats` avoid
/// O(map_size) allocations and per-pop div/mod coordinate arithmetic.
struct TravelScratch {
    best: Vec<u32>,
    stamp: Vec<u32>,
    epoch: u32,
    occ: Vec<u8>,
    occ_dirty: Vec<usize>,
    open: BinaryHeap<Reverse<u64>>,
    nb_w: i32,
    nb_h: i32,
    neighbors: Vec<[u16; 6]>,
}

impl TravelScratch {
    fn empty() -> Self {
        Self {
            best: Vec::new(),
            stamp: Vec::new(),
            epoch: 0,
            occ: Vec::new(),
            occ_dirty: Vec::with_capacity(64),
            open: BinaryHeap::with_capacity(128),
            nb_w: 0,
            nb_h: 0,
            neighbors: Vec::new(),
        }
    }

    #[inline]
    fn get_best(&self, i: usize) -> u32 {
        if self.stamp[i] == self.epoch {
            self.best[i]
        } else {
            u32::MAX
        }
    }

    #[inline]
    fn set_best(&mut self, i: usize, key: u32) {
        self.stamp[i] = self.epoch;
        self.best[i] = key;
    }

    fn prepare(&mut self, n: usize, w: i32, h: i32) {
        if self.best.len() < n {
            self.best.resize(n, u32::MAX);
            self.stamp.resize(n, 0);
            self.occ.resize(n, 0);
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.stamp.fill(0);
            self.epoch = 1;
        }
        for i in self.occ_dirty.drain(..) {
            self.occ[i] = 0;
        }
        self.open.clear();
        if (self.nb_w != w || self.nb_h != h) && n < usize::from(TRAVEL_OFF_MAP) {
            self.neighbors.clear();
            self.neighbors.reserve(n);
            for row in 0..h {
                let offsets = &ODD_R_NEIGHBORS[(row & 1) as usize];
                for col in 0..w {
                    let mut entry = [TRAVEL_OFF_MAP; 6];
                    for (dir, &(dc, dr)) in offsets.iter().enumerate() {
                        let nc = col + dc;
                        let nr = row + dr;
                        if nc >= 0 && nc < w && nr >= 0 && nr < h {
                            entry[dir] = (nr * w + nc) as u16;
                        }
                    }
                    self.neighbors.push(entry);
                }
            }
            self.nb_w = w;
            self.nb_h = h;
        }
    }
}

thread_local! {
    static TRAVEL_SCRATCH: std::cell::RefCell<TravelScratch> =
        std::cell::RefCell::new(TravelScratch::empty());
}

#[inline]
fn travel_key(turns: i32, rem: i32) -> u32 {
    ((turns as u32) << 16) | (0xFFFFu32.saturating_sub(rem as u32))
}

/// Core Dijkstra for `travel_field` writing into `scratch` (readable via `scratch.get_best(i)`).
fn travel_field_into(
    view: &PlayerView,
    unit: &UnitView,
    civilian: bool,
    max_turns: i32,
    melee_target: Option<usize>,
    scratch: &mut TravelScratch,
) {
    let n = view.tiles.len();
    let w = view.width;
    let h = view.height;
    scratch.prepare(n, w, h);
    let Some(start) = view.index(unit.pos) else {
        return;
    };
    let max_moves = unit.max_moves.max(1);
    scratch.set_best(start, 0);
    scratch.open.push(Reverse(start as u64));

    let reach_bound = max_turns.saturating_mul(max_moves.saturating_add(data::RAILWAY_MOVES));
    let unit_team = view.team_of(unit.owner);
    for (owner, pos) in view
        .units
        .iter()
        .map(|u| (u.owner, u.pos))
        .chain(view.cities.iter().map(|c| (c.owner, c.pos)))
    {
        if pos.distance(unit.pos) > reach_bound || view.team_of(owner) == unit_team {
            continue;
        }
        if let Some(i) = view.index(pos) {
            if scratch.occ[i] == 0 {
                scratch.occ_dirty.push(i);
            }
            scratch.occ[i] |= TRAVEL_BLOCKED;
            if !view.at_war(unit.owner, owner) {
                scratch.occ[i] |= TRAVEL_NEUTRAL;
            }
        }
    }

    // Match the mover's border permissions, including mandatory progress toward an
    // exit for units stranded by a treaty. Only known owners/terrain constrain advice.
    let (packed, _) = view.packed_tiles_for(unit.owner);
    let owners = view.tiles.packed_owners();
    let entry = view.entry_table(unit.owner, unit.kind);
    let mut open_owner = [false; 257];
    open_owner[usize::from(crate::view::PACKED_NO_OWNER)] = true;
    for p in &view.players {
        open_owner[usize::from(p.id.0)] = entry.can_enter(view, Some(p.id));
    }
    open_owner[usize::from(PlayerId::BARBARIAN.0)] =
        entry.can_enter(view, Some(PlayerId::BARBARIAN));
    let egress = (!open_owner[usize::from(owners[start])]).then(|| {
        let terrain_map = view.tiles.terrain_map(w, h);
        let enterable = |pos| {
            view.index(pos)
                .is_some_and(|idx| open_owner[usize::from(owners[idx])])
        };
        view.exit_distances_for(terrain_map, unit.owner, enterable)
    });
    let can_embark = view.can_embark_coast(unit.owner);
    let has_railways =
        unit.owner == view.me && view.research.known.contains(&crate::TechId::Railways);
    let off = view.rule_experiments.faction_rules_off;
    let (is_chariot, ignores_rough) = if unit.owner.is_barbarian() {
        (false, false)
    } else {
        let faction = view.faction_of(unit.owner);
        (
            data::is_chariot_archer_rules(off, faction, unit.kind),
            data::ignores_rough_terrain_rules(off, faction, unit.kind),
        )
    };
    let use_nb_table = scratch.nb_w == w && scratch.nb_h == h && scratch.neighbors.len() == n;
    while let Some(Reverse(packed_state)) = scratch.open.pop() {
        let key = (packed_state >> 32) as u32;
        let i = (packed_state & 0xFFFF_FFFF) as usize;
        if key != scratch.get_best(i) || (i != start && (scratch.occ[i] & TRAVEL_BLOCKED) != 0) {
            continue;
        }
        let turns = (key >> 16) as i32;
        let p_from = packed[i];
        let from_open = open_owner[usize::from(owners[i])];
        let from_coast = (p_from & crate::view::PACKED_COAST) != 0;
        let from_bonus = turn_start_bonus_packed(p_from, has_railways, can_embark);
        let (cur_turn, rem) = if turns == 0 {
            (1, max_moves + from_bonus)
        } else {
            (turns, (0xFFFFu32 - (key & 0xFFFF)) as i32)
        };
        let nb_entry = if use_nb_table {
            scratch.neighbors[i]
        } else {
            let col = (i as i32) % w;
            let row = (i as i32) / w;
            let offsets = &ODD_R_NEIGHBORS[(row & 1) as usize];
            let mut arr = [TRAVEL_OFF_MAP; 6];
            for (dir, &(dc, dr)) in offsets.iter().enumerate() {
                let nc = col + dc;
                let nr = row + dr;
                if nc >= 0 && nc < w && nr >= 0 && nr < h {
                    arr[dir] = (nr * w + nc) as u16;
                }
            }
            arr
        };
        for (dir, &nb) in nb_entry.iter().enumerate() {
            if nb == TRAVEL_OFF_MAP {
                continue;
            }
            let j = usize::from(nb);
            let p_to = packed[j];
            let occ_j = scratch.occ[j];
            if (p_to & crate::view::PACKED_EXPLORED) == 0
                || (occ_j & TRAVEL_NEUTRAL) != 0
                || (civilian && (occ_j & TRAVEL_BLOCKED) != 0)
            {
                continue;
            }
            let to_open = open_owner[usize::from(owners[j])];
            let border_allowed = if to_open {
                true
            } else if from_open {
                false
            } else {
                egress.as_ref().is_some_and(|exits| exits[j] < exits[i])
            };
            if !border_allowed {
                continue;
            }
            let to_coast = (p_to & crate::view::PACKED_COAST) != 0;
            let base = if to_coast && can_embark {
                1
            } else {
                let b = i32::from(p_to >> crate::view::PACKED_COST_SHIFT);
                if b == 0 {
                    // A hypothetical military defender can be struck from below.
                    // Never expand this edge or count it as a Settler capture.
                    if melee_target == Some(j)
                        && let Some(cost) =
                            view.mountain_attack_cost(unit, hex_at(view, i), hex_at(view, j))
                        && crate::rules::movement::can_step(rem, max_moves, cost)
                    {
                        scratch.set_best(j, travel_key(cur_turn, 0));
                        return;
                    }
                    continue;
                }
                b
            };
            let cost = if to_coast || from_coast {
                1
            } else {
                let river = if ((p_from | p_to) & 0x3f) != 0
                    && (((p_from & (1u16 << dir)) != 0)
                        || ((p_to & (1u16 << ((dir + 3) % 6))) != 0))
                    && !((p_from & crate::view::PACKED_ROAD) != 0
                        && (p_to & crate::view::PACKED_ROAD) != 0)
                {
                    1
                } else {
                    0
                };
                if is_chariot {
                    data::chariot_step_cost(base, unit.max_moves) + river
                } else if ignores_rough && (p_to & crate::view::PACKED_ROUGH) != 0 {
                    1 + river
                } else {
                    base + river
                }
            };
            let (next_turn, next_rem) =
                if turns == 0 || crate::rules::movement::can_step(rem, max_moves, cost) {
                    (cur_turn, (rem - cost).max(0))
                } else {
                    let fresh = max_moves + from_bonus;
                    (cur_turn + 1, (fresh - cost).max(0))
                };
            if next_turn <= max_turns {
                let next_key = travel_key(next_turn, next_rem);
                if next_key < scratch.get_best(j) {
                    scratch.set_best(j, next_key);
                    scratch
                        .open
                        .push(Reverse(((next_key as u64) << 32) | (j as u64)));
                }
            }
        }
    }
}

/// Travel turns to reach each explored tile from `unit.pos` under continuous movement (`0` at
/// `unit.pos`, `i32::MAX` when unreachable or beyond `max_turns`). Matches actual turn resolution
/// (`view.unit_step_cost_from`, `rules::movement::can_step`, and `rules::units::reset_turn` +1
/// road / +2 Railways / +1 embarked Coast start-of-turn bonuses) without strategic mid-turn stops
/// on road/Railway tiles. (Note: `path::path_turns_by_step` only models +1 road and no Coast bonus.)
fn travel_field(view: &PlayerView, unit: &UnitView, civilian: bool, max_turns: i32) -> Vec<i32> {
    let n = view.tiles.len();
    TRAVEL_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        travel_field_into(view, unit, civilian, max_turns, None, &mut scratch);
        (0..n)
            .map(|i| {
                let k = scratch.get_best(i);
                if k == u32::MAX {
                    i32::MAX
                } else {
                    (k >> 16) as i32
                }
            })
            .collect()
    })
}

/// Could this visible enemy strike a military unit at the forecast destination next turn?
pub fn melee_threat_at(view: &PlayerView, unit: &UnitView, target: Hex) -> bool {
    let Some(i) = view.index(target) else {
        return false;
    };
    if !unit.military
        || !view.is_threat(view.me, unit.owner)
        || !view.tiles[i].explored
        || view.index(unit.pos).is_none()
    {
        return false;
    }
    TRAVEL_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        travel_field_into(view, unit, false, 1, Some(i), &mut scratch);
        scratch.get_best(i) != u32::MAX
    })
}

/// Potential attack reach next turn, only from known enemy military. Ranged orders fire
/// before movement, so range is measured from the current tile, never from every move endpoint.
pub fn known_threats(view: &PlayerView) -> Vec<u32> {
    let n = view.tiles.len();
    let mut threats = vec![0; n];
    let w = view.width;
    let h = view.height;
    TRAVEL_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        for unit in view
            .units
            .iter()
            .filter(|u| u.military && view.is_threat(view.me, u.owner))
        {
            let Some(ui) = view.index(unit.pos) else {
                continue;
            };
            travel_field_into(view, unit, false, 1, None, &mut scratch);
            let radius = (unit.max_moves.max(1) + data::RAILWAY_MOVES).max(if unit.ranged > 0 {
                unit.range
            } else {
                0
            });
            let has_ranged = unit.ranged > 0;
            let range = unit.range;
            for_each_within(w, h, ui, radius, |i| {
                if view.tiles[i].explored
                    && (scratch.get_best(i) != u32::MAX
                        || (has_ranged && unit.pos.distance(hex_at(view, i)) <= range))
                {
                    threats[i] += 1;
                }
            });
        }
    });
    threats
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorePart {
    pub label: String,
    /// Additive change after integer rounding. These always sum to the displayed score.
    pub value: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedTile {
    pub pos: Hex,
    pub terrain: Terrain,
    pub yields: Yields,
}

/// A known resource a city here could work or claim: within the work radius, not foreign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteResource {
    pub resource: Resource,
    pub distance: i32,
    /// What a strategic deposit adds to the quality (`resources::site_value`). 0 for a bonus resource.
    #[serde(default)]
    pub value: i32,
}

/// A natural wonder no one owns within the work radius, with the points it adds to the quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteWonder {
    pub wonder: Wonder,
    pub distance: i32,
    pub value: i32,
}

/// What cities close by, or corruption, change in a city founded here, in its yields on its first turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundingChange {
    /// Cities that link to this one (the network), or tiles from the capital (corruption).
    pub count: i32,
    /// `count` as a percentage of the city's yields.
    pub percent: i32,
    /// Yields gained (the network) or lost (corruption). Zero is a known zero; None is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yields: Option<Yields>,
}

/// What a city founded here would gain or lose on its first turn, from what the viewer knows today.
/// The client works it out for one site at a time (`legatum_client::founding`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteFounding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<FoundingChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corruption: Option<FoundingChange>,
    /// Natural wonders the city would own from its first turn, with what each adds where that is known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wonders: Vec<(Wonder, Yields)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementSite {
    pub pos: Hex,
    pub score: i32,
    /// The absolute value of the site (`site_quality`) and its band.
    pub quality: i32,
    pub band: SiteBand,
    /// A visible foreign border makes an unseen city within spacing range possible.
    pub border_risk: bool,
    /// Rome only: this founder, founding here, founds the Colonia Victrix (`goals`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonia: bool,
    /// What the quality is made of, for the hover (explained sites only).
    pub resources: Vec<SiteResource>,
    pub wonders: Vec<SiteWonder>,
    pub breakdown: Vec<ScorePart>,
    pub potential_yields: Yields,
    /// Terrain yields only; city/faction/building income is not a tile yield.
    pub center_yields: Yields,
    /// Ring-one tiles a city founded here would own and work from the start (population is
    /// territory: all of them, in hex order). Foreign-owned and unexplored tiles are left out.
    pub ring_one: Vec<WorkedTile>,
    pub terrain_bonus: Yields,
    pub defense_bonus: i32,
    pub nearest_city: Option<i32>,
    pub foreign_tiles: i32,
    pub own_border_tiles: i32,
    pub unknown_tiles: i32,
    pub travel_turns: Option<i32>,
    pub threats: u32,
    pub rank: Option<u8>,
    /// Set by the client for the one site a player points at; None when there is nothing to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founding: Option<SiteFounding>,
}

/// Work-radius potential, also used when the AI decides whether to build another settler.
/// Population is territory: a city owns and works ring one from the start, claims ring two as
/// it grows to about population 7 and ring three after that, so ring-three tiles count at half
/// weight (each yield rounded down). Foreign borders lose their yields and another eight
/// points; existing own borders are reported separately (founding can reassign the initial
/// ring). Resources the viewer knows (the view already hides unrevealed ones) add their tile
/// bonus.
pub fn site_potential(view: &PlayerView, pos: Hex) -> (Yields, i32) {
    let faction = view.faction_of(view.me);
    let mut yields = Yields::ZERO;
    let mut foreign = 0;
    for h in pos.within_iter(CITY_WORK_RADIUS) {
        let Some(t) = view.tile(h).filter(|t| t.explored) else {
            continue;
        };
        if t.owner.is_some_and(|o| o != view.me) {
            foreign += 1;
            continue;
        }
        if let Some(terrain) = t.terrain {
            let tile =
                site_tile_yields(view, faction, terrain, t.resource, t.has_river(), h == pos);
            yields += if h.distance(pos) >= CITY_WORK_RADIUS {
                Yields::new(
                    tile.food / 2,
                    tile.production / 2,
                    tile.gold / 2,
                    tile.science / 2,
                )
            } else {
                tile
            };
        }
    }
    (yields, foreign)
}

/// One workable tile's part in a site's potential: the faction's terrain yields, river bonus on
/// passable land (`RIVER_CITY_FOOD` for a city center, `RIVER_TILE_FOOD` for a worked tile), plus
/// a known resource's bonus. Under the Nile (`economy::nile`) Egypt's Food gains 50% (applied once
/// to the full tile + river Food, matching `economy.rs`) and it has no Production, so an Egyptian
/// Settler values tiles by their Food (designer, 2026-11-22: Egypt doesn't see Production).
fn site_tile_yields(
    view: &PlayerView,
    faction: Faction,
    terrain: Terrain,
    resource: Option<resources::Resource>,
    has_river: bool,
    city_center: bool,
) -> Yields {
    let river = if has_river && terrain.is_land() && terrain.move_cost().is_some() {
        let bonus = if city_center {
            crate::rivers::RIVER_CITY_FOOD
        } else {
            crate::rivers::RIVER_TILE_FOOD
        };
        Yields::new(bonus, 0, 0, 0)
    } else {
        Yields::ZERO
    };
    let y = data::terrain_yields(faction, terrain)
        + river
        + resource.map_or(Yields::ZERO, |r| resources::stats(r).bonus);
    if faction == Faction::Egypt && view.rule_experiments.egypt_nile() {
        let pct = view.rule_experiments.egypt_nile_food_percent();
        Yields::new(y.food * pct / 100, 0, y.gold, y.science)
    } else if faction == Faction::Inca && view.rule_experiments.inca_mita() {
        Yields::new(
            y.food,
            y.production + y.production * data::INCA_MITA_PRODUCTION_PERCENT / 100,
            0,
            y.science,
        )
    } else {
        y
    }
}

/// What the known strategic deposits a city here could claim are worth (`resources::site_value`):
/// within the work radius, not foreign.
pub fn site_strategic(view: &PlayerView, pos: Hex) -> i32 {
    pos.within_iter(CITY_WORK_RADIUS)
        .filter_map(|h| view.tile(h))
        .map(|t| tile_strategic(view, t))
        .sum()
}

fn tile_strategic(view: &PlayerView, t: &crate::view::TileView) -> i32 {
    t.deposit()
        .filter(|_| t.owner.is_none_or(|o| o == view.me))
        .map_or(0, |(_, g)| resources::site_value(g.left))
}

/// A nearby unclaimed landmark is a compounding city asset; ring one is claimed at founding.
pub fn site_wonders(view: &PlayerView, pos: Hex) -> i32 {
    pos.within_iter(CITY_WORK_RADIUS)
        .filter_map(|h| view.tile(h).map(|t| (h, t)))
        .filter(|(_, t)| t.wonder.is_some() && t.owner.is_none())
        .map(|(h, _)| match h.distance(pos) {
            0 | 1 => 80,
            2 => 50,
            _ => 25,
        })
        .sum()
}

/// The unowned natural wonders within the work radius, nearest first, each with the points
/// `site_wonders` gives it.
pub fn site_wonders_near(view: &PlayerView, pos: Hex) -> Vec<SiteWonder> {
    let mut found: Vec<SiteWonder> = pos
        .within_iter(CITY_WORK_RADIUS)
        .filter_map(|h| view.tile(h).map(|t| (h, t)))
        .filter_map(|(h, t)| {
            let wonder = t.wonder.filter(|_| t.owner.is_none())?;
            let distance = h.distance(pos);
            let value = match distance {
                0 | 1 => 80,
                2 => 50,
                _ => 25,
            };
            Some(SiteWonder {
                wonder,
                distance,
                value,
            })
        })
        .collect();
    found.sort_by_key(|w| (w.distance, w.wonder));
    found
}

/// Known resources within the work radius that a city here could claim (not foreign-owned),
/// nearest first. Only the viewer's known resources appear: a hidden strategic deposit does not.
pub fn site_resources(view: &PlayerView, pos: Hex) -> Vec<SiteResource> {
    let mut found: Vec<SiteResource> = pos
        .within_iter(CITY_WORK_RADIUS)
        .filter_map(|h| view.tile(h).map(|t| (h, t)))
        .filter(|(_, t)| t.explored && t.owner.is_none_or(|o| o == view.me))
        .filter_map(|(h, t)| {
            Some(SiteResource {
                resource: t.resource?,
                distance: h.distance(pos),
                value: tile_strategic(view, t),
            })
        })
        .collect();
    found.sort_by_key(|r| (r.distance, r.resource));
    found
}

pub fn base_site_score(view: &PlayerView, pos: Hex) -> i32 {
    let (yields, foreign) = site_potential(view, pos);
    tile_score(yields, CityFocus::Balanced) - foreign * 8
        + site_strategic(view, pos)
        + site_wonders(view, pos)
}

/// The viewer-level settlement facts every settler's analysis and the planner's site scores
/// share, worked out once per view (each on first use): border risks, known enemy reach and,
/// per tile, whether it's a site and its potential. Use one per view; a view edited after
/// first use needs a new one.
pub struct SiteBasics {
    border_risks: std::cell::OnceCell<Vec<bool>>,
    /// What each tile adds to a site's potential and strategic count, per tile index.
    inputs: std::cell::OnceCell<Vec<TileInput>>,
    /// The `SiteMemo` generation this view last synced with (0 = not yet).
    synced: std::cell::Cell<u64>,
    /// Tiles disqualified by known-city spacing, `city_gap_blocked`, or `failed_city_sites`.
    blocked_site: std::cell::OnceCell<Vec<bool>>,
    threats: std::cell::OnceCell<Vec<u32>>,
    /// Unowned natural wonders on the map, gathered once instead of scanning 37 tiles per site.
    unowned_wonders: std::cell::OnceCell<Vec<Hex>>,
    facts: Vec<std::cell::OnceCell<Option<SiteFacts>>>,
}

/// One tile's part in `site_potential`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Contribution {
    /// Unexplored or unknown terrain: nothing.
    None,
    /// Explored and foreign-owned: counted, yields excluded.
    Foreign,
    /// Explored own or unowned tile (land or water): its yields with known resources.
    Tile(Yields),
}

#[derive(Clone, Copy)]
struct SiteFacts {
    /// A foreign border makes an unseen city within spacing range possible (`border_city_risks`).
    risk: bool,
    potential: Yields,
    foreign: i32,
    strategic: i32,
}

/// Everything a tile adds to the sites around it: its `site_potential` contribution and
/// what it adds to `site_strategic` (a known strategic deposit, not foreign).
#[derive(Clone, Copy, PartialEq, Eq)]
struct TileInput {
    contribution: Contribution,
    strategic: i32,
    /// Exact extra Food when this tile is the city center rather than a worked river tile
    /// (computed after applying any faction Food multiplier once to the full center yield).
    river_center_extra: i32,
}

/// A site's potential, foreign tile count and strategic worth: a function of the
/// `TileInput`s within `CITY_WORK_RADIUS` of it and nothing else.
type SiteSums = (Yields, i32, i32);

/// Site sums carried from one view to the next (across turns, seats' planners and search
/// rollouts on this thread). Each entry holds the tile inputs its sums were computed from;
/// a view syncs by comparing its inputs tile by tile and forgetting the sums of every site
/// within `CITY_WORK_RADIUS` of a changed tile. Exact for any view, so entries are kept per
/// viewer only so seats don't evict each other.
struct SiteMemo {
    viewer: PlayerId,
    width: i32,
    height: i32,
    inputs: Vec<TileInput>,
    sums: Vec<Option<SiteSums>>,
    /// Bumped by every sync; a view whose generation is stale syncs again before reading.
    generation: u64,
}

thread_local! {
    static SITE_MEMOS: std::cell::RefCell<Vec<SiteMemo>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Memo entries kept per thread (one per recent viewer).
const SITE_MEMO_VIEWERS: usize = 9;
static SITE_MEMO_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl SiteBasics {
    pub fn new(view: &PlayerView) -> Self {
        Self {
            border_risks: std::cell::OnceCell::new(),
            inputs: std::cell::OnceCell::new(),
            synced: std::cell::Cell::new(0),
            blocked_site: std::cell::OnceCell::new(),
            threats: std::cell::OnceCell::new(),
            unowned_wonders: std::cell::OnceCell::new(),
            facts: (0..view.tiles.len())
                .map(|_| std::cell::OnceCell::new())
                .collect(),
        }
    }

    fn site_wonders(&self, view: &PlayerView, pos: Hex) -> i32 {
        let wonders = self.unowned_wonders.get_or_init(|| {
            view.tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.wonder.is_some() && t.owner.is_none())
                .map(|(i, _)| hex_at(view, i))
                .collect()
        });
        let mut total = 0;
        for &w in wonders {
            let d = w.distance(pos);
            if d <= CITY_WORK_RADIUS {
                total += match d {
                    0 | 1 => 80,
                    2 => 50,
                    _ => 25,
                };
            }
        }
        debug_assert_eq!(total, site_wonders(view, pos), "cached site wonders");
        total
    }

    fn threats(&self, view: &PlayerView) -> &[u32] {
        self.threats.get_or_init(|| known_threats(view))
    }

    /// Tile `i` when it's a known legal site clear of border risk (else None): the sites the
    /// planner may send a Settler to.
    fn facts(&self, view: &PlayerView, i: usize) -> Option<SiteFacts> {
        self.legal_facts(view, i).filter(|f| !f.risk)
    }

    /// Tile `i` when it's a known legal site, flagged when a foreign border makes an unseen
    /// city nearby possible. The map shows these too (a risky site is still legal).
    fn legal_facts(&self, view: &PlayerView, i: usize) -> Option<SiteFacts> {
        *self.facts[i].get_or_init(|| {
            if !self.known_legal_site(view, i) {
                return None;
            }
            let (potential, foreign, strategic) = self.site_sums(view, i);
            let border_risks = self.border_risks.get_or_init(|| border_city_risks(view));
            Some(SiteFacts {
                risk: border_risks[i],
                potential,
                foreign,
                strategic,
            })
        })
    }

    /// `known_legal_site(view, pos)` for tile `i`, with spacing and blocked sets precomputed.
    fn known_legal_site(&self, view: &PlayerView, i: usize) -> bool {
        let t = &view.tiles[i];
        let basic = t.explored
            && t.wonder.is_none()
            && t.owner.is_none_or(|o| o == view.me)
            && t.terrain
                .is_some_and(|terrain| terrain.is_land() && terrain.move_cost().is_some());
        if !basic {
            debug_assert!(
                !known_legal_site(view, hex_at(view, i)),
                "cached legal site"
            );
            return false;
        }
        let blocked = self.blocked_site.get_or_init(|| {
            let w = view.width;
            let h = view.height;
            let gap = view.rule_experiments.min_city_gap(view.faction_of(view.me));
            let mut mask = vec![false; view.tiles.len()];
            for c in view.cities.iter() {
                if let Some(ci) = view.index(c.pos) {
                    for_each_within(w, h, ci, gap, |j| mask[j] = true);
                }
            }
            for &pos in view.city_gap_blocked.iter() {
                if let Some(j) = view.index(pos) {
                    mask[j] = true;
                }
            }
            for &pos in &view.failed_city_sites {
                if let Some(j) = view.index(pos) {
                    mask[j] = true;
                }
            }
            mask
        });
        let legal = !blocked[i];
        debug_assert_eq!(
            legal,
            known_legal_site(view, hex_at(view, i)),
            "cached legal site"
        );
        legal
    }

    /// Each tile's `TileInput` for this view.
    fn inputs(&self, view: &PlayerView) -> &[TileInput] {
        self.inputs.get_or_init(|| {
            let faction = view.faction_of(view.me);
            view.tiles
                .iter()
                .map(|t| {
                    let (contribution, river_center_extra) = if !t.explored {
                        (Contribution::None, 0)
                    } else if t.owner.is_some_and(|o| o != view.me) {
                        (Contribution::Foreign, 0)
                    } else if let Some(terrain) = t.terrain {
                        let worked = site_tile_yields(
                            view,
                            faction,
                            terrain,
                            t.resource,
                            t.has_river(),
                            false,
                        );
                        let extra = if t.has_river() {
                            site_tile_yields(view, faction, terrain, t.resource, true, true).food
                                - worked.food
                        } else {
                            0
                        };
                        (Contribution::Tile(worked), extra)
                    } else {
                        (Contribution::None, 0)
                    };
                    TileInput {
                        contribution,
                        strategic: tile_strategic(view, t),
                        river_center_extra,
                    }
                })
                .collect()
        })
    }

    /// Bring this thread's memo entry for the viewer in line with this view's inputs:
    /// forget the sums of every site within `CITY_WORK_RADIUS` of a tile whose input changed.
    fn sync<'m>(&self, view: &PlayerView, memos: &'m mut Vec<SiteMemo>) -> &'m mut SiteMemo {
        let inputs = self.inputs(view);
        let k = match memos.iter().position(|m| m.viewer == view.me) {
            Some(k) => k,
            None => {
                if memos.len() >= SITE_MEMO_VIEWERS {
                    memos.remove(0);
                }
                memos.push(SiteMemo {
                    viewer: view.me,
                    width: 0,
                    height: 0,
                    inputs: Vec::new(),
                    sums: Vec::new(),
                    // Never a view's generation: the first read syncs.
                    generation: u64::MAX,
                });
                memos.len() - 1
            }
        };
        let memo = &mut memos[k];
        if memo.generation != self.synced.get() {
            if memo.width != view.width
                || memo.height != view.height
                || memo.inputs.len() != inputs.len()
            {
                memo.width = view.width;
                memo.height = view.height;
                memo.inputs = inputs.to_vec();
                memo.sums = vec![None; inputs.len()];
            } else {
                let w = view.width;
                let h = view.height;
                for (i, (old, new)) in memo.inputs.iter_mut().zip(inputs).enumerate() {
                    if old != new {
                        *old = *new;
                        for_each_within(w, h, i, CITY_WORK_RADIUS, |j| memo.sums[j] = None);
                    }
                }
            }
            memo.generation =
                SITE_MEMO_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.synced.set(memo.generation);
        }
        memo
    }

    /// `(site_potential(view, pos), site_strategic(view, pos))` for tile `i`, reused from
    /// earlier views while every tile input within `CITY_WORK_RADIUS` is unchanged.
    fn site_sums(&self, view: &PlayerView, i: usize) -> SiteSums {
        let sums = SITE_MEMOS.with(|memos| {
            let mut memos = memos.borrow_mut();
            let memo = self.sync(view, &mut memos);
            if let Some(sums) = memo.sums[i] {
                return sums;
            }
            let sums = Self::sum_inputs(view, &memo.inputs, i);
            memo.sums[i] = Some(sums);
            sums
        });
        debug_assert_eq!(
            sums,
            {
                let pos = hex_at(view, i);
                let (potential, foreign) = site_potential(view, pos);
                (potential, foreign, site_strategic(view, pos))
            },
            "cached site sums at {:?}",
            hex_at(view, i)
        );
        sums
    }

    fn sum_inputs(view: &PlayerView, inputs: &[TileInput], center_idx: usize) -> SiteSums {
        let mut yields = Yields::ZERO;
        let mut foreign = 0;
        let mut strategic = 0;
        for_each_within_ring(
            view.width,
            view.height,
            center_idx,
            CITY_WORK_RADIUS,
            |j, outer| {
                let input = inputs[j];
                strategic += input.strategic;
                match input.contribution {
                    Contribution::None => {}
                    Contribution::Foreign => foreign += 1,
                    Contribution::Tile(tile) => {
                        yields += if outer {
                            Yields::new(
                                tile.food / 2,
                                tile.production / 2,
                                tile.gold / 2,
                                tile.science / 2,
                            )
                        } else {
                            tile
                        };
                        if j == center_idx && input.river_center_extra != 0 {
                            yields += Yields::new(input.river_center_extra, 0, 0, 0);
                        }
                    }
                }
            },
        );
        (yields, foreign, strategic)
    }

    /// `base_site_score` of tile `i` when it's a known legal site clear of border risk.
    pub fn base_score(&self, view: &PlayerView, i: usize) -> Option<i32> {
        self.facts(view, i).map(|f| self.score_of(view, i, f))
    }

    /// `base_score`, also for a legal site a foreign border puts at risk.
    pub fn legal_base_score(&self, view: &PlayerView, i: usize) -> Option<i32> {
        self.legal_facts(view, i).map(|f| self.score_of(view, i, f))
    }

    fn score_of(&self, view: &PlayerView, i: usize, f: SiteFacts) -> i32 {
        tile_score(f.potential, CityFocus::Balanced) - f.foreign * 8
            + f.strategic
            + self.site_wonders(view, hex_at(view, i))
    }
}

/// Score all known legal sites. `reserved` is the planner's already chosen settlement sites;
/// it affects the Mongols network preference, not founding legality. Human clients supply
/// other settlers' ordered destinations. Travel is bounded only for top-three markers.
pub fn settlement_sites(
    view: &PlayerView,
    unit: &UnitView,
    reserved: &[Hex],
) -> Vec<SettlementSite> {
    let basics = SiteBasics::new(view);
    let mut sites = analyze_sites(view, &basics, unit, 0..view.tiles.len(), true, true);
    rank_sites(view, reserved, &mut sites);
    sites
}

/// Numeric planning facts only: no explanation strings, worked-tile detail or UI ranking.
pub struct SettlementCandidate {
    pub pos: Hex,
    pub score: i32,
    pub nearest_city: Option<i32>,
    pub travel_turns: Option<i32>,
    pub threats: u32,
    /// A visible foreign border could hide a city within spacing (`border_city_risks`). Only
    /// `settlement_candidates_with_risky` returns such sites.
    pub border_risk: bool,
}

pub fn settlement_candidates(
    view: &PlayerView,
    unit: &UnitView,
    reserved: &[Hex],
) -> Vec<SettlementCandidate> {
    settlement_candidates_with(view, &SiteBasics::new(view), unit, reserved)
}

/// `settlement_candidates` sharing `basics` (`SiteBasics::new(view)`) across settlers.
pub fn settlement_candidates_with(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
    _reserved: &[Hex],
) -> Vec<SettlementCandidate> {
    candidates(view, basics, unit, false)
}

/// `settlement_candidates_with`, also listing the legal sites a foreign border puts at risk
/// (flagged `border_risk`), for a planner that weighs that evidence itself.
pub fn settlement_candidates_with_risky(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
) -> Vec<SettlementCandidate> {
    candidates(view, basics, unit, true)
}

fn candidates(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
    include_risky: bool,
) -> Vec<SettlementCandidate> {
    analyze_sites(
        view,
        basics,
        unit,
        0..view.tiles.len(),
        false,
        include_risky,
    )
    .into_iter()
    .map(|s| SettlementCandidate {
        pos: s.pos,
        score: s.score,
        nearest_city: s.nearest_city,
        travel_turns: s.travel_turns,
        threats: s.threats,
        border_risk: s.border_risk,
    })
    .collect()
}

/// The top three recommendable sites: highest band first, so a marker never sits on a lower band
/// than a later one, then the travel-adjusted score (nearer and safer first), then tile order.
/// For a Colonia Victrix founder with any known Colonia site, only those sites rank (a Colonia
/// site sits by a rival border by definition, so the border-risk filter does not apply to them).
/// UI ranking only: `score` and `quality`, which the AI reads, are unchanged.
fn rank_sites(view: &PlayerView, reserved: &[Hex], sites: &mut [SettlementSite]) {
    let colonia_only = sites.iter().any(|s| s.colonia);
    let mut ranked: Vec<_> = sites
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.score > 0
                && (if colonia_only {
                    s.colonia
                } else {
                    !s.border_risk
                })
                && s.threats == 0
                && s.travel_turns.is_some_and(|t| t <= RECOMMEND_TRAVEL_TURNS)
                && !reserved.iter().any(|h| {
                    h.distance(s.pos)
                        <= view.rule_experiments.min_city_gap(view.faction_of(view.me))
                })
                && !view.units.iter().any(|u| {
                    u.owner != view.me
                        && u.kind == UnitKind::Settler
                        && u.pos.distance(s.pos)
                            <= view.rule_experiments.min_city_gap(view.faction_of(u.owner))
                })
        })
        .map(|(i, s)| (Reverse((s.band, s.score)), i))
        .collect();
    ranked.sort();
    for (rank, (_, i)) in ranked.into_iter().take(3).enumerate() {
        sites[i].rank = Some(rank as u8 + 1);
    }
}

/// The map needs scores, reachability and ranks, not an explanation per tile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementScore {
    pub pos: Hex,
    pub score: i32,
    /// Absolute value and band: the same for any Settler, anywhere, on any map.
    pub quality: i32,
    pub band: SiteBand,
    pub border_risk: bool,
    /// Rome only: this founder, founding here, founds the Colonia Victrix (`goals`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonia: bool,
    pub rank: Option<u8>,
    pub travel_turns: Option<i32>,
}

pub fn settlement_scores(
    view: &PlayerView,
    unit: &UnitView,
    reserved: &[Hex],
) -> Vec<SettlementScore> {
    let basics = SiteBasics::new(view);
    let mut sites = analyze_sites(view, &basics, unit, 0..view.tiles.len(), false, true);
    rank_sites(view, reserved, &mut sites);
    sites
        .into_iter()
        .map(|s| SettlementScore {
            pos: s.pos,
            score: s.score,
            quality: s.quality,
            band: s.band,
            border_risk: s.border_risk,
            colonia: s.colonia,
            rank: s.rank,
            travel_turns: s.travel_turns,
        })
        .collect()
}

/// Explain exactly one hex. The caller already has its rank in the compact map payload.
pub fn settlement_site(
    view: &PlayerView,
    unit: &UnitView,
    _reserved: &[Hex],
    pos: Hex,
) -> Option<SettlementSite> {
    settlement_site_with_basics(view, &SiteBasics::new(view), unit, pos, true)
}

/// Evaluate one hex reusing a shared `SiteBasics`, optionally skipping UI explanation strings
/// and skipping full-map `travel_field` when `pos == unit.pos` (`travel_turns = Some(0)`).
pub fn settlement_site_with_basics(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
    pos: Hex,
    explain: bool,
) -> Option<SettlementSite> {
    let idx = view.index(pos)?;
    if pos == unit.pos {
        analyze_sites_with_travel(
            view,
            basics,
            unit,
            std::iter::once(idx),
            explain,
            true,
            None,
        )
        .pop()
    } else {
        analyze_sites(view, basics, unit, std::iter::once(idx), explain, true).pop()
    }
}

fn analyze_sites(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
    indices: impl IntoIterator<Item = usize>,
    explain: bool,
    // The map lists every legal site; the planner leaves out those a foreign border puts at risk.
    include_risky: bool,
) -> Vec<SettlementSite> {
    let faction = view.faction_of(view.me);
    let roman_founder = faction == Faction::Rome
        && !view
            .rule_experiments
            .rule_off(FactionRule::RomeVeteranCities)
        && data::unit_class(unit.kind) == Some(crate::UnitClass::Melee)
        && unit.level >= 1
        && unit.hp == data::UNIT_HP;
    if unit.owner != view.me || (unit.kind != UnitKind::Settler && !roman_founder) {
        return Vec::new();
    }
    let travel = travel_field(view, unit, true, i32::MAX);
    analyze_sites_with_travel(
        view,
        basics,
        unit,
        indices,
        explain,
        include_risky,
        Some(&travel),
    )
}

fn analyze_sites_with_travel(
    view: &PlayerView,
    basics: &SiteBasics,
    unit: &UnitView,
    indices: impl IntoIterator<Item = usize>,
    explain: bool,
    include_risky: bool,
    travel: Option<&[i32]>,
) -> Vec<SettlementSite> {
    let faction = view.faction_of(view.me);
    let roman_founder = faction == Faction::Rome
        && !view
            .rule_experiments
            .rule_off(FactionRule::RomeVeteranCities)
        && data::unit_class(unit.kind) == Some(crate::UnitClass::Melee)
        && unit.level >= 1
        && unit.hp == data::UNIT_HP;
    if unit.owner != view.me || (unit.kind != UnitKind::Settler && !roman_founder) {
        return Vec::new();
    }
    let colonia_founder = crate::goals::known_colonia_founder(view, unit);
    let own: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let capital = own.iter().find(|c| c.is_capital);
    let threats = basics.threats(view);
    indices
        .into_iter()
        .filter_map(|i| {
            let pos = hex_at(view, i);
            let facts = if include_risky {
                basics.legal_facts(view, i)?
            } else {
                basics.facts(view, i)?
            };
            let terrain = view.tiles[i].terrain.expect("legal terrain");
            let nearest_city = own.iter().map(|c| c.pos.distance(pos)).min();
            let turns = match travel {
                Some(t) => (t[i] != i32::MAX).then_some(t[i]),
                None => Some(0),
            };
            let (potential_yields, foreign_tiles) = (facts.potential, facts.foreign);
            let initial = tile_score(potential_yields, CityFocus::Balanced);
            let mut score = initial;
            let mut breakdown = Vec::new();
            if explain {
                let nile = faction == Faction::Egypt && view.rule_experiments.egypt_nile();
                breakdown.push(ScorePart {
                    label: if nile {
                        format!("Land within 3 tiles, outer ring at half: Food ×4 + Gold ×2 (includes the Nile’s {:+}% Food)", view.rule_experiments.egypt_nile_food_percent() - 100)
                    } else {
                        "Land within 3 tiles, outer ring at half: Food ×4 + Production ×3 + Gold ×2".into()
                    },
                    value: score,
                });
            }
            let mut adjust = |label: &dyn Fn() -> String, next: i32| {
                if explain {
                    breakdown.push(ScorePart {
                        label: label(),
                        value: next - score,
                    });
                }
                score = next;
                next
            };
            let mut value = adjust(
                &|| "Foreign borders: −8 per tile (their yields excluded)".into(),
                initial - foreign_tiles * 8,
            );
            let strategic = facts.strategic;
            if strategic > 0 {
                value = adjust(
                    &|| "Known strategic deposits within 3, by what is left".into(),
                    value + strategic,
                );
            }
            let wonders = basics.site_wonders(view, pos);
            if wonders > 0 {
                value = adjust(&|| "Natural wonder within reach".into(), value + wonders);
            }
            // Everything above is about the land alone: the absolute quality.
            let quality = value;
            if let Some(turns) = turns {
                let rate = if own.is_empty() {
                    if turns > 1 { 60 } else { 25 }
                } else {
                    40
                };
                value = adjust(
                    &|| format!("Travel: ×100 / (100 + {rate} × {})", counted(turns, "turn")),
                    value * 100 / (100 + rate * turns),
                );
            }
            if let Some(home) = nearest_city {
                if home > 6 && faction != Faction::Mongols {
                    value = adjust(
                        &|| format!("Distance: ×100 / (100 + 15 × {} beyond 6)", counted(home - 6, "tile")),
                        value * 100 / (100 + 15 * (home - 6)),
                    );
                }
                if faction == Faction::India {
                    let linked = own.iter().filter(|c| c.occupied_from.is_none() && c.pos.distance(pos) <= INDIA_NETWORK_RADIUS).count() as i32;
                    if linked > 0 && !view.rule_experiments.rule_off(FactionRule::IndiaNetwork) {
                        let percent = linked * INDIA_NETWORK_PERCENT_PER_CITY;
                        let food = (potential_yields.food * percent + 50) / 100;
                        let production = (potential_yields.production * percent + 50) / 100;
                        let bonus = if initial > 0 { value * (food * 4 + production * 3) / initial } else { 0 };
                        value = adjust(
                            &|| format!("India local network: {linked} linked {}, +{}% Food/Production", if linked == 1 { "city" } else { "cities" }, linked * INDIA_NETWORK_PERCENT_PER_CITY),
                            value + bonus,
                        );
                    }
                    if let Some(cap) = capital.filter(|_| !view.rule_experiments.rule_off(FactionRule::IndiaCorruption)) {
                        let beyond = (cap.pos.distance(pos) - INDIA_CAPITAL_RADIUS).max(0);
                        if beyond > 0 {
                            let loss = india_distance_loss_percent(beyond);
                            value = adjust(
                                &|| format!("Corruption: {} tiles from the capital (−{loss}%)", cap.pos.distance(pos)),
                                value * (100 - loss) / 100,
                            );
                        }
                    }
                }            }
            let mut unknown_tiles = 0;
            let mut own_border_tiles = 0;
            let mut terrain_bonus = Yields::ZERO;
            let mut worked = Vec::new();
            if explain {
                for h in pos.within_iter(CITY_WORK_RADIUS) {
                    let Some(t) = view.tile(h) else { continue };
                    if !t.explored {
                        unknown_tiles += 1;
                        continue;
                    }
                    if t.owner == Some(view.me) {
                        own_border_tiles += 1;
                    }
                    let Some(terrain) = t.terrain else { continue };
                    if t.owner.is_some_and(|o| o != view.me) {
                        continue;
                    }
                    terrain_bonus += data::terrain_yields(faction, terrain) - terrain.yields();
                    let yields = site_tile_yields(view, faction, terrain, None, t.has_river(), false);
                    if h != pos && h.distance(pos) <= 1 {
                        worked.push(WorkedTile {
                            pos: h,
                            terrain,
                            yields,
                        });
                    }
                }
            }
            if pos == unit.pos {
                value = adjust(&|| "Found without moving: ×110%".into(), value * 110 / 100);
            }
            if unit.goto == Some(pos) {
                value = adjust(
                    &|| "Continue chosen destination: ×130%".into(),
                    value * 130 / 100,
                );
            }
            if threats[i] > 0 {
                adjust(
                    &|| format!("Known enemy reach: −60 × {}", counted(threats[i] as i32, "unit")),
                    value - 60 * threats[i] as i32,
                );
            }
            worked.sort_by_key(|t| t.pos);
            let center_river = view.tiles[i].has_river();
            let center_yields = site_tile_yields(view, faction, terrain, None, center_river, true);
            Some(SettlementSite {
                pos,
                score,
                quality,
                band: SiteBand::of(quality),
                border_risk: facts.risk,
                colonia: colonia_founder && crate::goals::known_colonia_site(view, pos),
                resources: if explain { site_resources(view, pos) } else { Vec::new() },
                wonders: if explain { site_wonders_near(view, pos) } else { Vec::new() },
                breakdown,
                potential_yields,
                center_yields,
                ring_one: worked,
                terrain_bonus,
                defense_bonus: data::terrain_defense_rules(
                    view.rule_experiments.faction_rules_off,
                    faction,
                    terrain,
                ),
                nearest_city,
                foreign_tiles,
                own_border_tiles,
                unknown_tiles,
                travel_turns: turns,
                threats: threats[i],
                rank: None,
                founding: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
