//! Celtic soldiers for hire (#5295), part of the peoples test
//! (`RuleExperiments::peoples_test`, off by default). Celtic cities can't train or buy land
//! soldiers ([`refuses`]). They hire them with Gold at a barbarian camp
//! (`Order::HireUnit { camp, kind: unit }`).
//!
//! - Which camps: a camp on the empire's land or within [`HIRE_RANGE`] tiles of one of its
//!   cities, once the empire has seen it ([`sites`]). With no such camp and nowhere for one to appear
//!   (`barbarians::land_camp_sites`), the capital hires instead.
//! - Each site hires one soldier a turn, of any kind a city could otherwise train, for 1 Gold
//!   per Production. Materials and technologies are as usual.
//! - The price is paid after the turn's purchases ([`reserve_orders`]). The soldier appears
//!   beside the camp after combat ([`settle_orders`]) and acts from the next turn. If the camp
//!   is gone or has no free tile beside it, everything paid comes back.
use crate::bitset::BitSet;
use crate::economy;
use crate::events::Event;
use crate::hex::Hex;
use crate::industry::Cost;
use crate::orders::{Order, OrderError};
use crate::state::{City, GameState};
use crate::types::*;
use crate::{data, stockpile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How far a camp may stand from a Celtic city and still hire out soldiers.
pub const HIRE_RANGE: i32 = 3;
/// Why a Celtic city can't train a soldier.
pub const REFUSAL: &str = "Hire soldiers at a barbarian camp instead";

/// A land soldier: the units a Celtic city may not train.
pub fn is_soldier(unit: UnitKind) -> bool {
    data::unit_stats(unit).military && !data::is_aircraft(unit) && unit != UnitKind::Scout
}

/// Whether this people hires its soldiers.
pub fn hires(rules: crate::experiments::RuleExperiments, faction: Faction) -> bool {
    rules.peoples_test && faction == Faction::Celts
}

/// Whether `p` hires its soldiers.
pub fn on(state: &GameState, p: PlayerId) -> bool {
    !p.is_barbarian() && hires(state.setup.rule_experiments, state.player(p).faction)
}

/// Whether a city of `faction` may not train `item` because its soldiers are hired.
pub fn refuses(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    hires(rules, faction) && matches!(item, ProductionItem::Unit { unit } if is_soldier(unit))
}

fn item(unit: UnitKind) -> ProductionItem {
    ProductionItem::Unit { unit }
}

fn owned(state: &GameState, p: PlayerId) -> impl Iterator<Item = &City> {
    crate::limited_wars::owned_cities(state, p)
}

/// The city that hires when no camp can: the capital, or the oldest city once the capital is lost.
fn fallback_city(state: &GameState, p: PlayerId) -> Option<&City> {
    owned(state, p)
        .find(|c| c.is_capital)
        .or_else(|| owned(state, p).next())
}

/// Whether a camp at `at` stands where `p` may hire.
fn in_reach(state: &GameState, p: PlayerId, at: Hex) -> bool {
    state.map.get(at).and_then(|t| t.owner) == Some(p)
        || owned(state, p).any(|c| c.pos.distance(at) <= HIRE_RANGE)
}

/// The camps `p` knows of: seen now, or remembered in the fog where last seen.
fn known_camps(state: &GameState, p: PlayerId) -> Vec<Hex> {
    let known = (state.barbarians.iter()).filter_map(|b| b.known.get(&state.team_of(p)));
    known.flatten().copied().collect()
}

/// Where `p` can hire now, as far as it knows: each camp it has seen in reach, or its capital when
/// there is none and none can appear. A camp cleared in the fog stays listed until `p` learns of it.
pub fn sites(state: &GameState, p: PlayerId) -> Vec<Hex> {
    if !on(state, p) {
        return Vec::new();
    }
    let mut near = known_camps(state, p);
    near.retain(|at| in_reach(state, p, *at));
    if near.is_empty() && crate::rules::barbarians::land_camp_sites(state, p).is_empty() {
        near.extend(fallback_city(state, p).map(|c| c.pos));
    }
    near
}

/// Whether `at` is a city of `p`, hiring because no camp can.
fn own_city(state: &GameState, p: PlayerId, at: Hex) -> bool {
    (state.city_at(at)).is_some_and(|c| crate::limited_wars::owns(state, p, c))
}

/// The free tile a soldier hired at `at` would appear on.
fn spawn_tile(state: &GameState, p: PlayerId, at: Hex, unit: UnitKind) -> Option<Hex> {
    if own_city(state, p, at) {
        return crate::rules::cities::spawn_tile(state, p, at, unit);
    }
    crate::rules::cities::spawn_neighbour_tile(state, p, at, unit)
}

/// [`spawn_tile`] as far as `p` can tell: a unit it can't see never moves the mark.
fn marked_tile(
    state: &GameState,
    p: PlayerId,
    at: Hex,
    unit: UnitKind,
    visible: &BitSet,
) -> Option<Hex> {
    if own_city(state, p, at) {
        return spawn_tile(state, p, at, unit);
    }
    let mut ring = at.neighbors().to_vec();
    ring.sort();
    ring.into_iter().find(|h| {
        let Some(i) = state.map.index(*h) else {
            return false;
        };
        state.player(p).explored.get(i)
            && crate::rules::cities::ground_open(state, p, *h, unit)
            && (!visible.get(i) || crate::rules::cities::room_at(state, p, *h, unit))
    })
}

/// 1 Gold per Production.
pub fn price(state: &GameState, p: PlayerId, unit: UnitKind) -> i32 {
    economy::production_cost(state, p, item(unit))
}

/// Why no city of `p` could train `unit` even without the hire rule, or None when one could.
fn kind_blocker(state: &GameState, p: PlayerId, unit: UnitKind) -> Option<String> {
    if !is_soldier(unit) {
        return Some("Camps hire out only soldiers".into());
    }
    let mut refusal = None;
    for city in owned(state, p) {
        match economy::hire_check(state, city, item(unit)) {
            None => return None,
            reason => refusal = refusal.or(reason),
        }
    }
    refusal.or_else(|| Some("You need a city to hire soldiers".into()))
}

/// Why `p` can't hire `unit` now wherever it stands: the kind, its Gold or its materials.
fn unit_blocker(state: &GameState, p: PlayerId, unit: UnitKind) -> Option<String> {
    kind_blocker(state, p, unit).or_else(|| {
        let (cost, gold) = (price(state, p, unit), state.player(p).gold);
        if gold < cost {
            return Some(format!("Needs {cost} Gold: you have {}", gold.max(0)));
        }
        stockpile::hire_shortage(state, p, item(unit))
    })
}

fn room_blocker(state: &GameState, p: PlayerId, at: Hex, unit: UnitKind) -> Option<String> {
    let place = if own_city(state, p, at) {
        "in or beside the city"
    } else {
        "beside the camp"
    };
    spawn_tile(state, p, at, unit)
        .is_none()
        .then(|| format!("No free tile {place}"))
}

/// Why `p` can't hire `unit` at `at` now, or None. Room beside the camp is not checked: units
/// move before the soldier appears.
pub fn blocker(
    state: &GameState,
    p: PlayerId,
    at: Hex,
    unit: UnitKind,
    used: &BTreeSet<Hex>,
) -> Option<String> {
    if !on(state, p) {
        return Some("Only the Celts hire soldiers at camps".into());
    }
    if !sites(state, p).contains(&at) {
        return Some(format!(
            "Hire at a camp on your land or within {HIRE_RANGE} tiles of your city"
        ));
    }
    if used.contains(&at) {
        return Some("Only one soldier a turn can be hired here".into());
    }
    unit_blocker(state, p, unit)
}

/// A soldier paid for and not yet on the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hired {
    player: PlayerId,
    at: Hex,
    /// The capital hires, not a camp.
    city: bool,
    unit: UnitKind,
    gold: i32,
    costs: Vec<Cost>,
    /// The tile the hire list marked. Used if it is still free after combat.
    marked: Option<Hex>,
}

fn pay(state: &mut GameState, player: PlayerId, at: Hex, unit: UnitKind) -> Hired {
    let gold = price(state, player, unit);
    let costs = stockpile::item_costs(state, player, item(unit));
    state.player_mut(player).gold -= gold;
    stockpile::pay(state, player, &costs);
    Hired {
        player,
        at,
        city: own_city(state, player, at),
        unit,
        gold,
        costs,
        marked: None,
    }
}

/// Check `player`'s hires in list order against `state` (what this list's purchases leave), and
/// pay the legal ones from it so later checks see the Gold and materials that remain.
pub fn validate_orders(
    state: &mut GameState,
    player: PlayerId,
    orders: &[Order],
) -> Vec<OrderError> {
    let mut errors = Vec::new();
    let mut used = BTreeSet::new();
    for (index, order) in orders.iter().enumerate() {
        let Order::HireUnit { camp, kind: unit } = *order else {
            continue;
        };
        match blocker(state, player, camp, unit, &used) {
            Some(message) => errors.push(OrderError { index, message }),
            None => {
                pay(state, player, camp, unit);
                used.insert(camp);
            }
        }
    }
    errors
}

/// Pay for every legal hire, after the turn's purchases and before anyone moves.
pub fn reserve_orders(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Vec<Hired> {
    let mut hired: Vec<Hired> = Vec::new();
    for (&player, os) in orders {
        let first = hired.len();
        let mut used = BTreeSet::new();
        for order in os.iter() {
            let Order::HireUnit { camp, kind: unit } = *order else {
                continue;
            };
            match blocker(state, player, camp, unit, &used) {
                Some(reason) => events.push(Event::OrderFailed {
                    player,
                    reason: format!("Soldier not hired: {reason}"),
                }),
                None => {
                    hired.push(pay(state, player, camp, unit));
                    used.insert(camp);
                }
            }
        }
        if hired.len() > first {
            let visible = crate::visibility::visible_tiles(state, state.team_of(player));
            for h in &mut hired[first..] {
                h.marked = marked_tile(state, player, h.at, h.unit, &visible);
            }
        }
    }
    hired
}

/// After combat: each soldier appears beside its camp, or everything paid comes back.
pub fn settle_orders(state: &mut GameState, hired: Vec<Hired>, events: &mut Vec<Event>) {
    for h in hired {
        let p = h.player;
        let camp = (state.barbarians.iter()).any(|b| b.camp_at(h.at).is_some());
        let refusal = if h.city && !own_city(state, p, h.at) {
            Some("the city is lost".into())
        } else if !h.city && !camp {
            // The refusal says so, so the camp leaves the map too.
            crate::rules::barbarians::forget_camp(state, p, h.at);
            Some("the camp is gone".into())
        } else if !h.city && !in_reach(state, p, h.at) {
            Some("the camp is too far from your cities".into())
        } else {
            room_blocker(state, p, h.at, h.unit)
        };
        if let Some(reason) = refusal {
            let player = state.player_mut(p);
            player.gold = crate::validation::credit_gold(player.gold, h.gold);
            for cost in h.costs {
                stockpile::add(state, p, cost.kind, cost.amount);
            }
            events.push(Event::OrderFailed {
                player: p,
                reason: format!("Soldier not hired: {reason}"),
            });
            continue;
        }
        let at = (h.marked)
            .filter(|at| crate::rules::cities::can_spawn_at(state, p, *at, h.unit))
            .or_else(|| spawn_tile(state, p, h.at, h.unit))
            .expect("checked");
        let id = crate::game::spawn_unit(state, p, h.unit, at);
        state.units.get_mut(&id).expect("just spawned").moves_left = 0;
        events.push(Event::SoldierHired {
            player: p,
            unit: id,
            kind: h.unit,
            camp: h.at,
            at,
            gold: h.gold,
        });
    }
}

/// Where the viewer can hire, and whom (`PlayerView::hire`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HireView {
    pub sites: Vec<HireSite>,
    /// Every soldier whose technology is known, the oldest first.
    pub soldiers: Vec<HireOption>,
    /// The turn the next camp may appear in your land, while you know of room for one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_camp: Option<u32>,
    /// What one more soldier of any kind adds to upkeep. Only in the player's own full view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upkeep: Option<crate::view::UpkeepPreview>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HireSite {
    pub at: Hex,
    /// The capital, hiring while no camp can stand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub capital: bool,
    /// Where the soldier would appear as things stand, or None with no free tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soldier_at: Option<Hex>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HireOption {
    pub unit: UnitKind,
    pub gold: i32,
    /// The materials it takes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub costs: Vec<Cost>,
    /// Why it can't be hired now. Gold and materials are judged before this turn's orders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// Only Gold is missing, which this turn's orders may change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub short_of_gold: bool,
}

/// `p`'s hiring as far as it knows, given what it sees now, or None for a people that trains its soldiers.
pub fn view(state: &GameState, p: PlayerId, visible: &BitSet) -> Option<Box<HireView>> {
    if !on(state, p) || !state.player(p).alive {
        return None;
    }
    let rules = state.setup.rule_experiments;
    let (faction, era) = (state.player(p).faction, state.era_of(p));
    let soldiers = UnitKind::ALL
        .into_iter()
        .filter(|u| is_soldier(*u))
        .filter(|u| data::available_to_player_for(rules, faction, era, item(*u)))
        .filter(|u| {
            data::item_requires_for_rules(rules, item(*u))
                .is_none_or(|t| state.player(p).techs.contains(&t))
        })
        .map(|unit| {
            let gold = price(state, p, unit);
            HireOption {
                unit,
                gold,
                costs: stockpile::item_costs(state, p, item(unit)),
                short_of_gold: state.player(p).gold < gold
                    && kind_blocker(state, p, unit).is_none(),
                blocker: unit_blocker(state, p, unit),
            }
        })
        .collect();
    Some(Box::new(HireView {
        sites: sites(state, p)
            .into_iter()
            .map(|at| HireSite {
                at,
                capital: own_city(state, p, at),
                soldier_at: marked_tile(state, p, at, UnitKind::Spearman, visible),
            })
            .collect(),
        soldiers,
        next_camp: (!crate::rules::barbarians::known_land_camp_sites(state, p).is_empty())
            .then(|| crate::rules::barbarians::next_land_camp_turn(state.turn)),
        upkeep: None,
    }))
}

#[cfg(test)]
#[path = "hire_tests.rs"]
mod tests;
