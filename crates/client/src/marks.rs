//! What the map marks for the turn being planned: the selection, the selected unit's reach, the route it would take,
//! the lines of the other units' pending orders and standing destinations, the badge each own unit wears for its
//! order, the target of the selected unit's queued shot, how each enemy it could attack measures up, and the tile
//! under the mouse. Mirrors the inputs `app/src/map/MapCanvas.tsx` hands its renderer (`pendingMove`,
//! `previewDestination` in `map/intent.ts`, `pathInfo`, `pendingLines`, `pendingMarks` from `map/orderMarks.ts`, the
//! strength cue of `map/unitEra.ts`, `hover`, `hoverSelect`, the Shift `waypointBase`). The iPhone's session and the
//! web's Rust map (`crates/painted-map-web`) both build their marks here; `crates/render` draws them.

use crate::campaigns::campaign_of;
use crate::intent::{PointerIntent, TapMode, TapOrder, pointer_intent};
use crate::plan::{pending_unit_order, unit_action};
use crate::reach::reach_tiles;
use crate::rel::at_war;
use crate::route::{RouteOptions, RoutePreview, preview_route_with};
use crate::unit_orders::{
    is_exploring, join_route, queued_attack, route_leg, shoots_on_tap, waypoint_route,
};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{CityId, Faction, Hex, Order, Terrain, UnitId};
use serde::{Deserialize, Serialize};

/// A route drawn on the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    /// Where the unit stands.
    pub from: Hex,
    pub steps: Vec<RouteStep>,
    /// In attack ink.
    pub attack: bool,
    /// Waiting for a second tap: the last roundel is inverted with a tap-again ring (`pathConfirm`).
    pub confirm: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteStep {
    pub hex: Hex,
    /// 1-based turn the unit enters it.
    pub turn: i32,
    /// A turn ends here: a roundel.
    pub ends_turn: bool,
}

/// A line from a unit to where its pending order sends it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PendingLine {
    pub from: Hex,
    pub to: Hex,
    pub attack: bool,
}

/// What is selected on the map (the web's `selection`): a unit, a city, or an aircraft in a city's hangar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Picked {
    Unit(UnitId),
    City(CityId),
    /// Its mark is on its base (TS `drawSelection` for `selectedAir`).
    Air(UnitId),
}

/// The badge an own unit wears for the order it was given this turn (TS `PendingMark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderMark {
    /// A campaign's member: its standard, whatever else it was told.
    Campaign,
    Explore,
    Move,
    Sleep,
    Heal,
    Skip,
    Found,
    Disband,
    /// A shot, or a Pillage.
    Ranged,
    Upgrade,
    /// The order will fail: the unit says so instead of drawing its line.
    Invalid,
}

/// One own unit's order badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UnitMark {
    pub unit: UnitId,
    pub mark: OrderMark,
}

/// An enemy the selected military unit could attack this turn, and how it measures up in that fight (the strength
/// cue: base, promotion, wounds and class bonus; no terrain or fortify).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StrengthMark {
    pub unit: UnitId,
    /// The enemy's strength defending against the selected unit.
    pub theirs: i32,
    /// The selected unit's strength attacking it.
    pub yours: i32,
    /// Barbarians, who spare the Celts: in plain ink, not red or green.
    pub neutral: bool,
}

/// How a target tag reads (`TargetTag.tone` in `app/src/forecastModel.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagTone {
    /// Damage dealt: red.
    Hit,
    /// The target is destroyed: ink.
    Kill,
    /// Your unit is lost: paper with a red ▼.
    Loss,
    /// An Air Defence stops the strike: paper with ink.
    Stopped,
}

/// The phone's tag on a target the selected unit can hit: the expected result ("−24", "−40 ✕", "Walls −12").
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetTag {
    pub hex: Hex,
    pub text: String,
    pub tone: TagTone,
}

/// The turn's marks (`legatum_render::Marks` without the air, campaign and lens marks).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TurnMarks {
    /// The selected unit's or city's tile.
    pub selected: Option<Hex>,
    /// Where the selected unit can go this turn, and where it stands (with Shift held over a route of stops, where that
    /// route ends).
    pub reach: Vec<Hex>,
    pub reach_from: Option<Hex>,
    pub route: Option<Route>,
    /// The other units' pending moves and shots, and their standing destinations.
    pub pending: Vec<PendingLine>,
    /// The target of the selected unit's queued shot: outlined in attack ink.
    pub shot: Option<Hex>,
    /// The badge each own unit wears for its order this turn.
    pub badges: Vec<UnitMark>,
    /// The enemies the selected military unit could attack ([`strength_marks`]); none while target tags are shown.
    pub strength: Vec<StrengthMark>,
    /// The phone's target tags, which the caller works out from the forecasts ([`TurnMarks::with_tags`]).
    pub tags: Vec<TargetTag>,
    /// The tile under the mouse: a hex outline (`hover` in `render.ts`).
    pub hover: Option<Hex>,
    /// A click there would select the player's own unit or city: a ring in the player's colour (`hoverSelect`).
    pub hover_select: bool,
}

impl TurnMarks {
    /// Show these target tags: while there are any, they replace the strength marks (`render.ts` `strengthCue`).
    pub fn with_tags(mut self, tags: Vec<TargetTag>) -> TurnMarks {
        if !tags.is_empty() {
            self.strength.clear();
        }
        self.tags = tags;
        self
    }
}

/// What the player is doing on the map: the input to [`turn_marks`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub selected: Option<Picked>,
    /// A tap waiting for its second tap.
    pub tap: Option<TapOrder>,
    /// The tile under the mouse (never on a touch screen).
    pub hover: Option<Hex>,
    pub mode: TapMode,
    /// Where a route dragged from the unit ends (the mouse is still down).
    pub drag: Option<Hex>,
    /// Shift is held: the route and the reach go on from the end of the unit's queued route of stops.
    pub stops: bool,
    /// Ping is armed: the hover marks a tile for the team, so no route and no select ring.
    pub ping: bool,
}

/// The viewer's own unit `id`, while the game goes on.
pub fn own_unit(view: &PlayerView, id: UnitId) -> Option<&UnitView> {
    if view.finished {
        return None;
    }
    view.units.iter().find(|u| u.id == id && u.owner == view.me)
}

/// `orders` without `unit`'s own action: a route is planned as if this order replaced it.
pub fn others(orders: &[Order], unit: UnitId) -> Vec<Order> {
    orders
        .iter()
        .filter(|o| unit_action(o) != Some(unit))
        .cloned()
        .collect()
}

/// TS `previewDestination`: what the route preview leads to. An explicit tap wins; the hovered tile counts when it
/// would be a move or an attack; else the unit's pending destination. Over a tile that selects, only a tap shows.
pub fn preview_destination(
    intent: PointerIntent,
    hover: Option<Hex>,
    active: Option<Hex>,
    pending: Option<Hex>,
) -> Option<Hex> {
    match intent {
        PointerIntent::Select => active,
        PointerIntent::Peaceful => active.or(pending),
        PointerIntent::Move | PointerIntent::Attack => active.or(hover).or(pending),
        PointerIntent::None => active.or(pending),
    }
}

/// The marks for `pointer` with this turn's `orders`, as if every order will succeed ([`turn_marks_with`]).
pub fn turn_marks(
    view: &PlayerView,
    orders: &[Order],
    pointer: &Pointer,
    other: impl Fn(&Order) -> Option<PendingLine>,
) -> TurnMarks {
    turn_marks_with(view, orders, &[], pointer, other)
}

/// The marks for `pointer` with this turn's `orders`, of which those at `errors` (their indices) will fail. `other`
/// draws the orders this does not (an aircraft's, from its base), before the units' lines as the web does.
pub fn turn_marks_with(
    view: &PlayerView,
    orders: &[Order],
    errors: &[usize],
    pointer: &Pointer,
    other: impl Fn(&Order) -> Option<PendingLine>,
) -> TurnMarks {
    let unit = match pointer.selected {
        Some(Picked::Unit(id)) => own_unit(view, id),
        _ => None,
    };
    let selected = match pointer.selected {
        Some(Picked::Unit(_)) => unit.map(|u| u.pos),
        Some(Picked::City(id)) => view.cities.iter().find(|c| c.id == id).map(|c| c.pos),
        Some(Picked::Air(id)) => view
            .aircraft
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| view.cities.iter().find(|c| c.id == a.city))
            .map(|c| c.pos),
        None => None,
    };
    let w = view.width.max(1) as usize;
    let moving = unit.filter(|u| u.max_moves > 0);
    // Shift held over a route of stops: the reach starts where the route ends, with what moves it leaves.
    let base = unit
        .filter(|_| pointer.stops)
        .filter(|u| queued_attack(view, orders, u.id).is_none())
        .and_then(|u| waypoint_route(orders, u))
        .filter(|b| !b.is_empty());
    let reach_start = moving.map(|u| match (base, unit) {
        (Some(b), Some(u)) => {
            let end = *b.last().unwrap();
            (
                UnitView {
                    pos: end,
                    ..u.clone()
                },
                Some(route_moves_left(view, u, &b)),
            )
        }
        _ => (u.clone(), None),
    });
    let reach = reach_start
        .as_ref()
        .map(|(u, left)| {
            reach_tiles(view, u, *left)
                .into_iter()
                .map(|i| Hex::from_offset((i % w) as i32, (i / w) as i32))
                .collect()
        })
        .unwrap_or_default();
    let route = unit.and_then(|u| unit_route(view, orders, pointer, u));
    let failed = |i: usize| errors.contains(&i);
    let mut pending: Vec<PendingLine> = orders
        .iter()
        .enumerate()
        .filter(|&(i, _)| !failed(i))
        .filter_map(|(_, o)| other(o))
        .collect();
    let mut seen = Vec::new();
    for (i, o) in orders.iter().enumerate() {
        let (id, to, ranged) = match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                (*unit, *to, false)
            }
            Order::RangedAttack { unit, target } => (*unit, *target, true),
            _ => continue,
        };
        // An order that will fail never looks accepted: no line, and the unit's badge says it needs fixing. The
        // selected unit's move is its route, and its shot the outline on the target.
        if failed(i) || Some(id) == unit.map(|s| s.id) {
            continue;
        }
        let Some(u) = view.units.iter().find(|u| u.id == id) else {
            continue;
        };
        seen.push(id);
        // A campaign's members march under its arrow, not on lines of their own.
        if campaign_of(u, orders).is_some() {
            continue;
        }
        pending.push(PendingLine {
            from: u.pos,
            to,
            attack: ranged || crate::intent::enemy_at(view, to),
        });
    }
    // The standing destinations of the units given no order this turn.
    if !view.finished {
        for u in &view.units {
            let Some(to) = u.goto else { continue };
            if u.owner != view.me
                || seen.contains(&u.id)
                || Some(u.id) == unit.map(|s| s.id)
                || campaign_of(u, orders).is_some()
                || pending_unit_order(orders, u.id).is_some()
            {
                continue;
            }
            pending.push(PendingLine {
                from: u.pos,
                to,
                attack: u.attack_target.is_some(),
            });
        }
    }
    let shot = unit.and_then(|u| {
        orders.iter().enumerate().find_map(|(i, o)| match o {
            Order::RangedAttack { unit: id, target } if *id == u.id && !failed(i) => Some(*target),
            _ => None,
        })
    });
    let hover = pointer.hover.filter(|h| view.index(*h).is_some());
    // A unit that fights only at range aims at what it can hit (TS `aim`): no select ring then.
    let aim = match (unit, hover) {
        (Some(u), Some(h)) if pointer.mode == TapMode::Normal && shoots_on_tap(view, u, h) => {
            TapMode::Ranged
        }
        _ => pointer.mode,
    };
    let hover_select = !pointer.ping
        && hover.is_some_and(|h| pointer_intent(view, unit, h, aim) == PointerIntent::Select);
    TurnMarks {
        selected,
        reach,
        reach_from: reach_start.map(|(u, _)| u.pos),
        route,
        pending,
        shot,
        badges: if view.finished {
            Vec::new()
        } else {
            order_marks(view, orders, errors)
        },
        strength: unit.map(|u| strength_marks(view, u)).unwrap_or_default(),
        tags: Vec::new(),
        hover,
        hover_select,
    }
}

/// TS `pendingMarksFor`: the badge each own unit wears for this turn's order, an order at `errors` marked as one
/// that will fail; a campaign's members carry its standard (a failing order still shows), and an exploring unit with
/// no other order its scout.
pub fn order_marks(view: &PlayerView, orders: &[Order], errors: &[usize]) -> Vec<UnitMark> {
    let mut marks: Vec<UnitMark> = Vec::new();
    fn put(marks: &mut Vec<UnitMark>, unit: UnitId, mark: OrderMark) {
        match marks.iter_mut().find(|m| m.unit == unit) {
            Some(m) => m.mark = mark,
            None => marks.push(UnitMark { unit, mark }),
        }
    }
    let own = || view.units.iter().filter(|u| u.owner == view.me);
    for u in own().filter(|u| is_exploring(u, orders)) {
        put(&mut marks, u.id, OrderMark::Explore);
    }
    for (i, o) in orders.iter().enumerate() {
        if let Some(u) = unit_action(o)
            && errors.contains(&i)
        {
            put(&mut marks, u, OrderMark::Invalid);
            continue;
        }
        let (u, mark) = match o {
            Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. } => {
                (*unit, OrderMark::Move)
            }
            Order::SleepUnit { unit, until_healed } => (
                *unit,
                if *until_healed {
                    OrderMark::Heal
                } else {
                    OrderMark::Sleep
                },
            ),
            Order::SkipUnit { unit } => (*unit, OrderMark::Skip),
            Order::FoundCity { unit } => (*unit, OrderMark::Found),
            Order::DisbandUnit { unit } => (*unit, OrderMark::Disband),
            Order::RangedAttack { unit, .. } | Order::Pillage { unit, .. } => {
                (*unit, OrderMark::Ranged)
            }
            Order::UpgradeUnit { unit, .. } | Order::UpgradeSiege { unit, .. } => {
                (*unit, OrderMark::Upgrade)
            }
            _ => continue,
        };
        put(&mut marks, u, mark);
    }
    let failing: Vec<UnitId> = marks
        .iter()
        .filter(|m| m.mark == OrderMark::Invalid)
        .map(|m| m.unit)
        .collect();
    for u in own().filter(|u| !failing.contains(&u.id) && campaign_of(u, orders).is_some()) {
        put(&mut marks, u.id, OrderMark::Campaign);
    }
    marks
}

/// A player's faction, the web's `factionOf` (none for barbarians, who fight as India: `matchupStrength`).
fn faction_of(view: &PlayerView, owner: legatum_core::PlayerId) -> Faction {
    view.players
        .iter()
        .find(|p| p.id == owner)
        .map_or(Faction::India, |p| p.faction)
}

/// TS `shoots`: `attacker`'s attack on `target` is a shot (a mounted archer shoots what is in its range and charges
/// the rest).
fn shoots(attacker: &UnitView, target: &UnitView) -> bool {
    attacker.ranged > 0
        && (!legatum_core::data::attacks_in_melee(attacker.kind)
            || attacker.pos.distance(target.pos) <= attacker.range.max(1))
}

/// TS `matchupStrength`: `u`'s strength in a fight against `other` as the forecast's first lines count it (base,
/// promotion, wounds, class bonus), attacking or defending; no terrain or fortify.
pub fn matchup_strength(view: &PlayerView, u: &UnitView, other: &UnitView, attacking: bool) -> i32 {
    use legatum_core::combat;
    let f = faction_of(view, u.owner);
    let shot = if attacking {
        shoots(u, other)
    } else {
        shoots(other, u)
    };
    let mut b = if !attacking {
        combat::unit_defense_strength_for(f, u.kind, u.hp, Terrain::Grassland, 0, u.level)
    } else if shot {
        combat::unit_ranged_strength_for(f, u.kind, u.hp, u.level)
    } else {
        combat::unit_attack_strength_for(f, u.kind, u.hp, u.level)
    };
    let (label, bonus) = combat::fight_class_bonus_for(f, u.kind, other.kind, attacking, shot);
    b.add(label, bonus);
    b.total
}

/// TS `attackableEnemies` with the strength cue: the enemy military units `sel` could attack this turn (in range of
/// a ranged unit, else on a tile it can reach; a Keshig both), and how each measures up.
pub fn strength_marks(view: &PlayerView, sel: &UnitView) -> Vec<StrengthMark> {
    if !sel.military || view.finished {
        return Vec::new();
    }
    let enemies: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| u.military && u.owner != view.me && at_war(view, u.owner))
        .collect();
    if enemies.is_empty() {
        return Vec::new();
    }
    let on_coast = view
        .tile(sel.pos)
        .is_some_and(|t| t.terrain == Some(Terrain::Coast));
    let can_shoot = sel.ranged > 0 && !on_coast;
    let in_range = |u: &UnitView| u.pos.distance(sel.pos) <= sel.range.max(1);
    let targets: Vec<&UnitView> = if sel.ranged > 0
        && !legatum_core::data::attacks_in_melee(sel.kind)
    {
        if can_shoot {
            enemies.into_iter().filter(|u| in_range(u)).collect()
        } else {
            Vec::new()
        }
    } else {
        let reach = reach_tiles(view, sel, None);
        let w = view.width.max(1);
        let reachable = |u: &UnitView| {
            let (c, r) = u.pos.to_offset();
            c >= 0 && r >= 0 && c < w && r < view.height && reach.contains(&((r * w + c) as usize))
        };
        enemies
            .into_iter()
            .filter(|u| (can_shoot && in_range(u)) || reachable(u))
            .collect()
    };
    let celts = view
        .players
        .iter()
        .any(|p| p.id == view.me && p.faction == Faction::Celts);
    targets
        .into_iter()
        .map(|u| StrengthMark {
            unit: u.id,
            theirs: matchup_strength(view, u, sel, false),
            yours: matchup_strength(view, sel, u, true),
            neutral: celts && u.owner.is_barbarian(),
        })
        .collect()
}

/// TS `routeMovesLeft`: the moves `unit` has left at the end of `path` this turn (none once a step needs a new turn).
pub fn route_moves_left(view: &PlayerView, unit: &UnitView, path: &[Hex]) -> i32 {
    let cost = crate::path::ViewCost::new(view, unit);
    let mut left = unit.max_moves;
    let mut prev = unit.pos;
    for &h in path {
        if view.can_attack_peak(unit.owner, unit.kind, h) {
            return 0;
        }
        let c = cost.cost(h, Some(prev)).unwrap_or(1);
        if left <= 0 || (left < unit.max_moves && left < c) {
            return 0;
        }
        left = (left - c).max(0);
        prev = h;
    }
    left
}

/// The selected unit's route: to the tapped tile, the hovered one, or where its order sends it.
fn unit_route(
    view: &PlayerView,
    orders: &[Order],
    pointer: &Pointer,
    u: &UnitView,
) -> Option<Route> {
    let tap = pointer.tap.filter(|t| t.unit == u.id);
    // A shot aimed or hovered draws no route: it is a line to the target. Armed Ping owns the hover: no route at all.
    if tap.is_some_and(|t| t.mode == TapMode::Ranged)
        || pointer.mode == TapMode::Ranged
        || pointer.ping
    {
        return None;
    }
    let order = pending_unit_order(orders, u.id);
    let pending = match order {
        Some(Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. }) => Some(*to),
        Some(_) => None,
        None => u.goto,
    };
    let hover = pointer.hover.filter(|h| !shoots_on_tap(view, u, *h));
    let intent = hover.map_or(PointerIntent::None, |h| {
        pointer_intent(view, Some(u), h, pointer.mode)
    });
    let tapped = tap.map(|t| t.target);
    let active = tapped.or(pointer.drag);
    // A modifier held never draws a route the click would refuse: over a route that ends in an attack, Shift (which a
    // stop is refused on) keeps the queued order drawn, as MapCards.tsx does.
    let stop_refused = pointer.stops && queued_attack(view, orders, u.id).is_some();
    let (to, active, tapped) = if stop_refused {
        (pending?, None, None)
    } else {
        (
            preview_destination(intent, hover, active, pending)?,
            active,
            tapped,
        )
    };
    if to == u.pos {
        return None;
    }
    // Shift held: the next stop's leg (never after a route that ends in an attack, which a stop is refused on), planned
    // from the end of the queued route round units (`route_leg`, as
    // commands.ts::addWaypointSelected orders it) and joined on. The joined route is then checked as an exact route,
    // as MapCards.tsx does for the card, so friends it crosses are not counted as turn ends.
    if pointer.stops
        && !stop_refused
        && let Some(base) = waypoint_route(orders, u).filter(|b| !b.is_empty())
    {
        let end = *base.last().unwrap();
        let leg = if end == to {
            Some(Vec::new())
        } else {
            route_leg(view, orders, u, &base, to)
        };
        if let Some(leg) = leg {
            let path = join_route(u.pos, &base, &leg);
            if let Some(&last) = path.last() {
                let exact = RouteOptions {
                    exact: Some(path),
                    ..RouteOptions::player()
                };
                let preview = preview_route_with(view, orders, u.id, last, &exact);
                if preview.path.is_none() {
                    // A route of stops the planner refuses to preview (it ends on an ally or a closed city) is still
                    // drawn, as MapCards.tsx draws it, with no friends crossed.
                    let steps = crate::unit_orders::route_steps(view, u, &path_of(&exact));
                    return (!steps.is_empty()).then(|| Route {
                        from: u.pos,
                        steps: steps.iter().map(step).collect(),
                        attack: crate::intent::enemy_at(view, to),
                        confirm: tapped == Some(to),
                    });
                }
                return drawn(u, &preview, tapped == Some(to));
            }
        }
    }
    // With no tap or drag the route shown is the order as queued: a confirmed route (one of stops too) keeps its exact
    // tiles, as MapCards.tsx previews it with every order. A tap or drag shows what confirming it would order
    // (map_tap::confirmed_order: the unit's own order replaced). The order as queued is planned with this turn's queued
    // Wars in force (`diplomacy::with_queued_wars`, as MapCards.tsx plans on `warView`), so an attack on a War declared
    // this turn is drawn as one: into a city or closed borders, and with its attack end.
    let (planned, war) = if active.is_none() {
        (
            orders.to_vec(),
            crate::diplomacy::with_queued_wars(view, orders),
        )
    } else {
        (others(orders, u.id), None)
    };
    let preview = crate::route::player_route(war.as_ref().unwrap_or(view), &planned, u.id, to);
    drawn(u, &preview, tapped == Some(to))
}

fn path_of(options: &RouteOptions) -> Vec<Hex> {
    options.exact.clone().unwrap_or_default()
}

/// The route mark for a preview, or None with no route.
fn drawn(u: &UnitView, preview: &RoutePreview, confirm: bool) -> Option<Route> {
    (preview.path.is_some() && !preview.steps.is_empty()).then(|| Route {
        from: u.pos,
        steps: preview.steps.iter().map(step).collect(),
        attack: preview.attack,
        confirm,
    })
}

fn step(s: &crate::path::PathStep) -> RouteStep {
    RouteStep {
        hex: s.hex,
        turn: s.turn,
        ends_turn: s.ends_turn,
    }
}

/// At most this many target tags: more would bury the map; the nearest are kept (TS `MAX_TAGS`).
pub const MAX_TAGS: usize = 12;

/// TS `landTargets`: what a tap on each tile would attack this turn, nearest first and at most [`MAX_TAGS`], with
/// whether it is a shot. A unit that fights only at range shoots what it can see in range with a clear line;
/// any other military unit charges what it can reach.
pub fn land_targets(view: &PlayerView, unit: &UnitView) -> Vec<(Hex, bool)> {
    if unit.owner != view.me || !unit.military || unit.occupation_lock.is_some() || view.finished {
        return Vec::new();
    }
    let mut spots: Vec<Hex> = Vec::new();
    let mut add = |h: Hex| {
        if !spots.contains(&h) {
            spots.push(h);
        }
    };
    for u in &view.units {
        if u.military && u.owner != view.me && at_war(view, u.owner) {
            add(u.pos);
        }
    }
    for c in &view.cities {
        if c.owner != view.me && at_war(view, c.owner) {
            add(c.pos);
        }
    }
    let ranged_only = unit.ranged > 0 && !legatum_core::data::attacks_in_melee(unit.kind);
    let mut out: Vec<(Hex, bool)> = if ranged_only {
        for c in &view.barbarian_camps {
            if crate::unit_orders::empty_camp_at(view, c.pos) {
                add(c.pos);
            }
        }
        spots
            .into_iter()
            .filter(|&h| shoots_on_tap(view, unit, h))
            .map(|h| (h, true))
            .collect()
    } else {
        let reach = reach_tiles(view, unit, None);
        let w = view.width.max(1);
        spots
            .into_iter()
            .filter(|h| {
                let (c, r) = h.to_offset();
                c >= 0
                    && r >= 0
                    && c < w
                    && r < view.height
                    && reach.contains(&((r * w + c) as usize))
            })
            .map(|h| (h, false))
            .collect()
    };
    out.sort_by_key(|(h, _)| unit.pos.distance(*h));
    out.truncate(MAX_TAGS);
    out
}

/// TS `targetTag` for a lone attack: the forecast `f` with the card's own figures for it (the chances to win and to
/// lose, the damage dealt counting the Walls', and the Walls' share).
pub fn target_tag(
    hex: Hex,
    f: &legatum_core::forecast::BattleForecast,
    win: u32,
    loss: u32,
    dealt: i32,
    walls: i32,
) -> TargetTag {
    let tag = |text: String, tone| TargetTag { hex, text, tone };
    // Rules 141: nothing defends it, so a hit takes population, and the last one (or an empty camp) is destroyed.
    if let Some(b) = &f.bombard {
        return if b.camp || b.destroys {
            tag("✕".into(), TagTone::Kill)
        } else {
            tag(format!("−{}", b.population_lost), TagTone::Hit)
        };
    }
    let lost = loss >= 100;
    if f.air_defence.is_some() {
        return tag(
            "Stopped".into(),
            if lost {
                TagTone::Loss
            } else {
                TagTone::Stopped
            },
        );
    }
    if win >= 100 {
        return tag(
            format!("−{dealt} ✕"),
            if lost { TagTone::Loss } else { TagTone::Kill },
        );
    }
    if lost {
        return tag(format!("−{dealt}"), TagTone::Loss);
    }
    // A walled city takes the hit on its Walls first: the tag says so when the health is untouched.
    if walls > 0 && dealt <= walls {
        return tag(format!("Walls −{walls}"), TagTone::Hit);
    }
    tag(format!("−{}", (dealt - walls).max(0)), TagTone::Hit)
}
