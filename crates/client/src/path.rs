//! Route search primitives over what the viewer knows. Mirrors `app/src/path.ts` (`viewCost`,
//! `standingBonus`, `turnStartBonus`, `findPath`, `pathTurns`, `crossingFaults`,
//! `routeAroundFriends`) on top of the core's `path::find_path_by_step`, `path::crossing_end`
//! and `PlayerView::unit_step_cost_from`.
//!
//! The core's own `path::route_around_friends` is the resolver's costing. The client keeps its
//! own copy of the friend logic because the preview prices a turn start the way
//! `rules::units::reset_turn` pays it: a road gives `RAILWAY_MOVES` once the mover's empire knows
//! Railways, and a hop that starts on a road may use the road's extra move. The core search gives
//! +1 for a road or Coast start and no road bonus to a hop.

use crate::rel::{BorderSteps, neutral_tiles};
use legatum_core::data::{COAST_MOVES, RAILWAY_MOVES, ROAD_MOVES};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, TechId, Terrain};
use serde::Serialize;

/// What a step costs the mover: `(entered, from)`. None when it cannot enter.
pub type Cost<'c> = dyn Fn(Hex, Option<Hex>) -> Option<i32> + 'c;

/// TS `viewCost`: what `mover` pays to enter explored tile `h` from `from` (the core's
/// `unit_step_cost_from`, which prices rivers, Coast, the Chariot Archer and Inca rough ground),
/// None for unexplored tiles and tiles a neutral unit holds. With no `from`, the tile's own
/// cost (no river).
pub struct ViewCost<'a> {
    view: &'a PlayerView,
    mover: &'a UnitView,
    neutral: Vec<bool>,
}

impl<'a> ViewCost<'a> {
    pub fn new(view: &'a PlayerView, mover: &'a UnitView) -> Self {
        Self {
            view,
            mover,
            neutral: neutral_tiles(view),
        }
    }

    /// The same costs for another unit, sharing the neutral-tile table.
    pub fn for_unit<'b>(&'b self, mover: &'b UnitView) -> ViewCost<'b>
    where
        'a: 'b,
    {
        ViewCost {
            view: self.view,
            mover,
            neutral: self.neutral.clone(),
        }
    }

    /// A hostile military unit on a peak can be attacked as the final step only.
    pub fn route_cost(&self, h: Hex, from: Option<Hex>, goal: Option<Hex>) -> Option<i32> {
        self.cost(h, from).or_else(|| {
            if Some(h) == goal
                && self
                    .view
                    .can_attack_peak(self.mover.owner, self.mover.kind, h)
            {
                self.view
                    .mountain_attack_cost(self.mover, from.unwrap_or(h), h)
            } else {
                None
            }
        })
    }

    pub fn cost(&self, h: Hex, from: Option<Hex>) -> Option<i32> {
        let i = self.view.index(h)?;
        if !self.view.tiles[i].explored || self.neutral[i] {
            return None;
        }
        self.view
            .unit_step_cost_from(self.mover, from.unwrap_or(h), h)
    }
}

/// TS `knowsRailways`: whether `owner`'s empire knows Railways, or `None` when the viewer can't tell.
/// Another empire's technologies are hidden, but how many know each one is public
/// (`TechOption::known_by`): none or all of them settles it. Barbarians never do.
fn knows_railways(view: &PlayerView, owner: legatum_core::PlayerId) -> Option<bool> {
    if owner == view.me {
        return Some(view.research.known.contains(&TechId::Railways));
    }
    if !view.players.iter().any(|p| p.id == owner) {
        return Some(false);
    }
    let catalog = &view.research.catalog;
    let known_by = catalog
        .iter()
        .find(|t| t.tech == TechId::Railways)
        .map_or(0, |t| t.known_by);
    let others = view
        .players
        .iter()
        .filter(|p| p.alive && p.id != view.me)
        .count() as i32;
    match known_by {
        0 => Some(false),
        n if n >= others => Some(true),
        _ => None,
    }
}

/// The turn-start bonus inputs of a view for one mover (TS `viewRoads`, `viewCoast`, `roadMoves`).
#[derive(Clone, Copy)]
pub struct TurnStart<'a> {
    view: &'a PlayerView,
    /// The view has any road (TS `viewRoads` is undefined without one).
    roads: bool,
    /// The mover can embark (TS `viewCoast` is undefined otherwise).
    coast: bool,
    /// Whether the mover's empire knows Railways; `None` when the viewer can't tell.
    pub railways: Option<bool>,
}

impl<'a> TurnStart<'a> {
    pub fn new(view: &'a PlayerView, owner: legatum_core::PlayerId) -> Self {
        Self {
            view,
            roads: view.tiles.iter().any(|t| t.road != 0),
            coast: view.can_embark_coast(owner),
            railways: knows_railways(view, owner),
        }
    }

    pub fn road(&self, h: Hex) -> bool {
        self.roads && self.view.tile(h).is_some_and(|t| t.road != 0)
    }

    pub fn coast(&self, h: Hex) -> bool {
        self.coast
            && self
                .view
                .tile(h)
                .is_some_and(|t| matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean)))
    }

    /// Whether the mover's search may prefer land over Coast (TS `coast` predicate present).
    pub fn has_coast(&self) -> bool {
        self.coast
    }

    /// The extra moves the mover surely gets for starting a turn on a road: 1, 2 with Railways.
    fn road_bonus(&self) -> i32 {
        if self.railways == Some(true) {
            RAILWAY_MOVES
        } else {
            ROAD_MOVES
        }
    }

    /// TS `standingBonus`: road first, then Coast. Only an embarked unit stands on Coast, so that
    /// needs no tech check.
    pub fn bonus(&self, at: Hex) -> i32 {
        if self.road(at) {
            self.road_bonus()
        } else if self
            .view
            .tile(at)
            .is_some_and(|t| matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean)))
        {
            COAST_MOVES
        } else {
            0
        }
    }
}

/// TS `findPath`: the cheapest route from `from` to `to` (excluding `from`), stepping only where
/// `border` allows from this start. The core search breaks ties on hex order and prefers roads,
/// then land over Coast, exactly as the TS heap does.
pub fn find_path(
    view: &PlayerView,
    border: &BorderSteps,
    from: Hex,
    to: Hex,
    cost: &Cost,
) -> Option<Vec<Hex>> {
    if from == to {
        return Some(Vec::new());
    }
    view.index(from)?;
    view.index(to)?;
    cost(to, None)?;
    let map = view.tiles.terrain_map(view.width, view.height);
    legatum_core::path::find_path_by_step(map, from, to, |a, b| {
        let c = cost(b, Some(a))?;
        border.step(from, a, b).then_some(c)
    })
}

/// One tile of a route and the turn the unit enters it (TS `PathStep`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PathStep {
    pub hex: Hex,
    /// 1-based turn in which the unit enters this hex.
    pub turn: i32,
    /// The last hex reached in its turn (where a turn marker goes).
    pub ends_turn: bool,
}

/// TS `pathTurns`: split `path` into turns under the core's step rule (`can_step`: a unit at
/// full moves may always take one step). A hop across `crossable` friends is one move that needs
/// moves for its whole cost. A later turn starts with full moves plus the road or Coast bonus of
/// the tile it starts on.
pub fn path_turns(
    path: &[Hex],
    cost: &Cost,
    (max_moves, moves_left, from): (i32, i32, Hex),
    start: &TurnStart,
    crossable: Option<&dyn Fn(Hex) -> bool>,
) -> Vec<PathStep> {
    let mut out: Vec<PathStep> = Vec::with_capacity(path.len());
    let mut turn = 1;
    let mut moves = moves_left;
    let mut at = from;
    let mut i = 0;
    while i < path.len() {
        let end = crossable
            .and_then(|c| legatum_core::path::crossing_end(&path[i..], c))
            .map_or(i, |k| i + k);
        let mut prev = at;
        let mut c = 0;
        for &h in &path[i..=end] {
            c += cost(h, Some(prev)).unwrap_or(1);
            prev = h;
        }
        let affordable = if end == i {
            legatum_core::rules::movement::can_step(moves, max_moves, c)
        } else {
            moves >= c
        };
        if !affordable {
            if let Some(last) = out.last_mut() {
                last.ends_turn = true;
            }
            turn += 1;
            moves = max_moves + start.bonus(at);
        }
        moves = (moves - c).max(0);
        out.extend(path[i..=end].iter().map(|&hex| PathStep {
            hex,
            turn,
            ends_turn: false,
        }));
        at = path[end];
        i = end + 1;
    }
    if let Some(last) = out.last_mut() {
        last.ends_turn = true;
    }
    out
}

/// The arrival turn of `path_turns` (1 for an empty route).
pub fn arrival_turn(steps: &[PathStep]) -> i32 {
    steps.last().map_or(1, |s| s.turn)
}

/// TS `crossingFaults`: the first tile of every crossing `path` cannot make: a run of friends
/// with no landing, a landing on a blocked goal, or a hop dearer than full moves plus the
/// turn-start bonus of the tile it starts from.
pub fn crossing_faults(
    path: &[Hex],
    cost: &Cost,
    blocked: &dyn Fn(Hex) -> bool,
    crossable: &dyn Fn(Hex) -> bool,
    max_moves: i32,
    from: Hex,
    start: &TurnStart,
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
        let Some(end) = legatum_core::path::crossing_end(&path[i..], crossable).map(|k| i + k)
        else {
            faults.push(path[i]);
            break;
        };
        let hop_start = if i == 0 { from } else { path[i - 1] };
        let mut prev = hop_start;
        let mut total = 0;
        for &h in &path[i..=end] {
            total += cost(h, Some(prev)).unwrap_or(1);
            prev = h;
        }
        if (end == last && blocked(path[end])) || total > max_moves + start.bonus(hop_start) {
            faults.push(path[i]);
        }
        i = end + 1;
    }
    faults
}

/// The tile predicates of `route_around_friends` (TS `routeAroundFriends` arguments).
pub struct Occupancy<'p> {
    pub blocked: &'p dyn Fn(Hex) -> bool,
    pub passable: &'p dyn Fn(Hex) -> bool,
    pub waiting: &'p dyn Fn(Hex) -> bool,
    pub risky: &'p dyn Fn(Hex) -> bool,
    pub reserved: &'p dyn Fn(Hex) -> bool,
}

/// TS `routeAroundFriends` with `fallback = false` (the only way the preview calls it): never
/// pass a blocked tile; cross friends that stay in one hop when the crossing can be made;
/// walk round a waiting friend only when that is faster; prefer routes that avoid risky
/// friends, reserved first steps and Coast when they arrive no later. None with no route.
#[allow(clippy::too_many_arguments)]
pub fn route_around_friends(
    view: &PlayerView,
    border: &BorderSteps,
    from: Hex,
    to: Hex,
    cost: &Cost,
    occ: &Occupancy,
    (moves_left, max_moves): (i32, i32),
    start: &TurnStart,
) -> Option<Vec<Hex>> {
    let around = |cross: bool,
                  avoid_risky: bool,
                  avoid_reserved: bool,
                  avoid_coast: bool|
     -> Option<(Vec<Hex>, bool)> {
        let mut walls: Vec<Hex> = Vec::new();
        for _ in 0..6 {
            let walled = walls.clone();
            let search = move |h: Hex, prev: Option<Hex>| -> Option<i32> {
                if avoid_coast && h != to && start.coast(h) {
                    return None;
                }
                let avoid = h != to
                    && ((occ.blocked)(h)
                        || (!cross && (occ.passable)(h))
                        || walled.contains(&h)
                        || (avoid_risky && (occ.risky)(h))
                        || (avoid_reserved && (occ.reserved)(h)));
                if avoid { None } else { cost(h, prev) }
            };
            let path = find_path(view, border, from, to, &search)?;
            let faults = crossing_faults(
                &path,
                cost,
                occ.blocked,
                occ.passable,
                max_moves,
                from,
                start,
            );
            match faults.iter().find(|f| !(occ.waiting)(**f)) {
                None => {
                    let waits = !faults.is_empty();
                    return Some((path, waits));
                }
                Some(&first) => walls.push(first),
            }
        }
        None
    };
    let turns = |p: &[Hex], waits: bool| {
        let crossable: Option<&dyn Fn(Hex) -> bool> = if waits { None } else { Some(occ.passable) };
        arrival_turn(&path_turns(
            p,
            cost,
            (max_moves, moves_left, from),
            start,
            crossable,
        ))
    };
    let interior = |p: &[Hex]| p[..p.len().saturating_sub(1)].to_vec();
    let mut cross = true;
    let mut found = around(true, false, false, false);
    if found.is_none() {
        found = around(false, false, false, false);
        cross = false;
    }
    if cross
        && let Some((path, waits)) = &found
        && interior(path).iter().any(|h| (occ.passable)(*h))
        && let Some((round, _)) = around(false, false, false, false)
    {
        let better = if *waits {
            turns(&round, false) <= turns(path, true)
        } else {
            turns(&round, false) < turns(path, false)
        };
        if better {
            found = Some((round, false));
            cross = false;
        }
    }
    let (mut path, mut waits) = found?;
    if interior(&path).iter().any(|h| (occ.reserved)(*h))
        && let Some((free, free_waits)) = around(cross, false, true, false)
        && turns(&free, free_waits) < turns(&path, waits)
    {
        path = free;
        waits = free_waits;
    }
    let mut avoided_risky = false;
    if interior(&path).iter().any(|h| (occ.risky)(*h))
        && let Some((free, free_waits)) = around(cross, true, false, false)
        && turns(&free, free_waits) <= turns(&path, waits)
    {
        path = free;
        waits = free_waits;
        avoided_risky = true;
    }
    // Stay on land whenever a land-only route arrives in the same or fewer turns (#967).
    if start.has_coast()
        && !start.coast(to)
        && interior(&path).iter().any(|h| start.coast(*h))
        && let Some((land, land_waits)) = around(cross, avoided_risky, false, true)
        && turns(&land, land_waits) <= turns(&path, waits)
    {
        return Some(land);
    }
    Some(path)
}
