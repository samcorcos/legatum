//! Byzantium's rule break, **Buy a city** (`FactionRule::ByzantiumBuyCity`), and its drawback,
//! **the fall of Constantinople** (`FactionRule::ByzantiumCollapse`) (simplified in rules 85).
//!
//! # Buy a city
//!
//! Byzantium orders `Order::BuyCity { city }` on a rival's city. At the end of the turn (after
//! diplomacy resolves, so a same-turn War declaration prevents the sale), Byzantium pays the
//! city's current price ([`price`]) directly to the seller, the city transfers peacefully to
//! Byzantium ([`transfer_city`]), and Byzantium's `cities_bought` counter increments by 1 so each
//! subsequent purchase is progressively more expensive (`+PRIOR_PURCHASE_PERCENT`% per prior
//! purchase).
//!
//! **Who may be bought.** [`blocker`] gives the one refusal used by order validation, resolution
//! and the view (None means the order is legal now). A city is buyable when:
//! - the buyer is a living Byzantium and the rule is on;
//! - the city belongs to another empire (not barbarians), not on the buyer's team, whose team the
//!   buyer's team has met, and the two are not at War (Peace or Alliance);
//! - it is not a capital and not an original capital (`City::original_capital`), whoever holds it;
//! - one of its tiles is owned by the buyer or is next to a tile the buyer owns ([`touches`]);
//! - it is not in capture resistance;
//! - the buyer has the Gold for the price now.
//!
//! [`city_blocker`] is the same check without the buyer's treasury check: what the city's owner
//! and third parties are shown.
//!
//! **Price** ([`price_breakdown`], [`price`]), integer math, rounded down at each step:
//! `BASE + PER_POP x population + BUILDING_PERCENT% of the Gold price of its buildings`
//! (the Walls family is left out: it is the next step), then
//! `+ WALLS_PERCENT% per Walls level + GUARD_PERCENT% per armed unit of the owner's team in the
//! city or next to it` (added together, applied once), then `x GOAL_MULTIPLIER` if the city holds a
//! goal's held VP ([`holds_goal_vp`]), then `+ PRIOR_PURCHASE_PERCENT% x buyer.cities_bought` for
//! each city this Byzantium has already bought. Every line is in the breakdown, so nothing is
//! hidden.
//!
//! **Sale** ([`transfer_city`]): the city changes owner with all its population, buildings, Walls,
//! banked Production and land. It is not a capture: no population loss, no resistance, no
//! occupation lock (`occupied_from` is cleared), no Greece Captive, no Swiss bounty, no Celtic
//! sack, no `CityCaptured` event. The Gold goes to the seller. Units of other teams standing in
//! the city go to their owner's nearest free city, else the nearest free tile their owner owns,
//! else the nearest free unowned land tile; one with nowhere to go is destroyed. Aircraft in its
//! hangar rebase to the seller's nearest city with room, else are lost. The current build and the
//! queue keep what Byzantium can build and drop the rest.
//!
//! # The fall of Constantinople
//!
//! When an empire takes a Byzantium's current capital (`City::is_capital`), that Byzantium falls in
//! the same turn ([`collapse`], after every army has moved, so a town entered that turn is its
//! captor's whatever the unit ids; #4123). Whoever holds the capital then is the
//! conqueror. If that is Byzantium, its teammate or its ally, or Byzantiums hold each other's capitals
//! in a closed loop, the capital goes home and Byzantium stands. A Byzantium that conquered and then
//! falls leaves its conquest to its own conqueror, by the same rule. When one falls:
//!
//! - Every army keeps the Byzantine towns it holds, the conqueror's and anyone else's.
//! - Every other Byzantine city is destroyed. A barbarian camp stands where it stood and
//!   makes one long raid on the conqueror (`rules::barbarians::scatter_town`). Units of
//!   other empires in it leave first, as they leave a city that is sold.
//! - Another people's first capital can't be destroyed (#2044): it goes back to that empire, or to
//!   the conqueror if that empire is gone.
//! - The Byzantine army in the field turns rebel and the empire is out of the game
//!   (`rules::units::eliminate`), before anyone founds a city.
//! - Nobody is left to sign a Peace, so each army that occupies a Byzantine city owns it at once, at the ordinary conquest points (`limited_wars::annex_fallen`). A city Byzantium
//!   only occupied goes home.
//!
//! # API for the AI and the UI
//!
//! - Order: `Order::BuyCity { city }` (JSON `{"type":"BuyCity","city":7}`).
//! - State: `Player::cities_bought: u32`.
//! - View (`PlayerView`): `city_buys` ([`CityBuyView`]: price, breakdown, refusal, and the machine
//!   fields the AI reads) and `byzantine_capitals` ([`CapitalFallView`]: each Byzantium's capital
//!   and the towns that would be lost with it, as far as the viewer knows).
//! - Events: `CityBought` and `CapitalFell` (the collapse).
use crate::conquest_charge::{self, Charge};
use crate::data;
use crate::events::Event;
use crate::experiments::FactionRule;
use crate::hex::Hex;
use crate::orders::{Order, OrderError};
use crate::position::Standing;
use crate::state::{City, GameState};
use crate::types::*;
use crate::view::CityView;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Gold every city costs before anything else.
pub const BASE: i32 = 75;
/// Gold per population.
pub const PER_POP: i32 = 25;
/// Share of the Gold price (`data::BUY_COST_PERCENT` of Production cost) of each building.
pub const BUILDING_PERCENT: i32 = 20;
/// Added per Walls level, in percent of the base price.
pub const WALLS_PERCENT: i32 = 25;
/// Added per armed unit of the owner's team in the city or next to it, in percent.
pub const GUARD_PERCENT: i32 = 20;
/// The price is multiplied by this when the city holds a goal's held VP.
pub const GOAL_MULTIPLIER: i32 = 2;
/// Added per city this Byzantium has already bought, in percent of the defended price.
pub const PRIOR_PURCHASE_PERCENT: i32 = 50;

/// One city's price for one Byzantium, as the viewer may see it (`PlayerView::city_buys`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityBuyView {
    pub city: CityId,
    /// The Byzantium that would buy it.
    pub buyer: PlayerId,
    /// The price now (`price`).
    pub price: i32,
    /// Every line of the price; the parts sum to `price`.
    pub breakdown: Breakdown,
    /// Why the buyer cannot buy the city now (`blocker` for the buyer's own view,
    /// `city_blocker` for everyone else); None when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// Machine fields (the AI reads these, never the text): the price's first step (`BASE`,
    /// population and buildings).
    #[serde(default)]
    pub base_price: i32,
    /// The full Gold price of its buildings
    /// (the Walls family left out; the price charges `BUILDING_PERCENT`% of it).
    #[serde(default)]
    pub buildings_gold: i32,
    /// It holds a goal's held VP (the price is multiplied by `GOAL_MULTIPLIER`).
    #[serde(default)]
    pub holds_goal: bool,
    /// Armed units of the owner's team in or next to it now.
    #[serde(default)]
    pub guards: i32,
    /// The buyer's own view only: the Gold it lacks for the price, when only its treasury blocks
    /// the purchase (0 otherwise).
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub short_of_gold: i32,
}

/// A Byzantium's capital, public to every player (`PlayerView::byzantine_capitals`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalFallView {
    pub player: PlayerId,
    /// The current capital: whoever takes it ends the empire.
    pub capital: Option<CityId>,
    /// How many of its other cities, of those the viewer knows, the fall would destroy now
    /// ([`doomed_towns`]).
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub towns: i32,
    /// How many more cities it holds that the viewer has not seen (the public city count less the
    /// known ones). The fall destroys at most this many more: which of them Byzantium only
    /// occupies, or may not lose, stays hidden.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub unseen: i32,
    /// Barbarian camps rise where the cities stood (barbarians are on).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camps: bool,
    /// The usual conquest points, in hundredths, for the viewer's team if it takes the capital this
    /// turn: that city, every Byzantine city the team already occupies, as a Peace that kept them all
    /// would count, and each first capital of a fallen empire that comes with it
    /// (`limited_wars::fall_forecast`). 0 for Byzantium's own team, or while the capital is unseen.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub conquests: i32,
    /// Every empire the viewer's team knows as the fall leaves it, which weighs them with whatever
    /// else the team gains that turn. Empty with no `conquests`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standings: Vec<Standing>,
    /// What this turn's end would count against the viewer's team, everything it knows for certain
    /// included (`conquest_charge::forecast`). None with no `conquests`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge: Option<Charge>,
    /// The teams the viewer can tell could then unite against it, as
    /// `limited_wars::WarFront::joiners`. Empty with no `conquests`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joiners: Vec<TeamId>,
    /// Other teams may be in reach too: it depends on cities the viewer has not seen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub others: bool,
}

/// Whether Buy a city is in this game.
pub fn buying_on(state: &GameState) -> bool {
    !state
        .setup
        .rule_experiments
        .rule_off(FactionRule::ByzantiumBuyCity)
}

/// Whether the fall of Constantinople is in this game.
pub fn collapse_on(state: &GameState) -> bool {
    !state
        .setup
        .rule_experiments
        .rule_off(FactionRule::ByzantiumCollapse)
}

/// Whether `p` buys cities: a living Byzantium, with the rule on.
pub fn is_buyer(state: &GameState, p: PlayerId) -> bool {
    buying_on(state)
        && !p.is_barbarian()
        && state
            .players
            .get(p.0 as usize)
            .is_some_and(|pl| pl.alive && pl.faction == Faction::Byzantium)
}

/// The armed units of the owner's team in the city or on a tile next to it.
pub fn guards(state: &GameState, c: &City) -> i32 {
    state
        .units
        .values()
        .filter(|u| {
            u.pos.distance(c.pos) <= 1
                && crate::rules::is_military(u.kind)
                && !u.owner.is_barbarian()
                && state.same_team(u.owner, c.owner)
        })
        .count() as i32
}

/// Whether a mission scores while this city is held (`missions::scores_for_holding`).
pub fn holds_goal_vp(state: &GameState, c: &City) -> bool {
    crate::missions::scores_for_holding(state, c.id)
}

/// The price of `c` for `buyer` now, line by line (parts sum to the total).
pub fn price_breakdown(state: &GameState, buyer: PlayerId, c: &City) -> Breakdown {
    let mut b = with_defences(state, c, base_breakdown(state, c));
    let bought = state.player(buyer).cities_bought;
    if bought > 0 {
        let before = i64::from(b.total);
        let pct = i64::from(bought) * i64::from(PRIOR_PURCHASE_PERCENT);
        b.add(
            format!(
                "Previous {} bought ({bought}): +{pct}%",
                if bought == 1 { "city" } else { "cities" }
            ),
            clamp(before * pct / 100),
        );
    }
    b
}

/// The first step of the price: `BASE`, population and buildings.
pub fn base_breakdown(state: &GameState, c: &City) -> Breakdown {
    let mut b = Breakdown::default();
    b.add("Starting price", BASE);
    b.add(
        format!("Population {} x {PER_POP}", c.population),
        c.population.max(0).saturating_mul(PER_POP),
    );
    b.add(
        "Buildings".to_string(),
        clamp(building_gold(state, c) * i64::from(BUILDING_PERCENT) / 100),
    );
    b
}

/// The full Gold price of `c`'s buildings, the Walls family left out.
fn building_gold(state: &GameState, c: &City) -> i64 {
    let rules = state.setup.rule_experiments;
    let faction = state.player(c.owner).faction;
    c.buildings
        .iter()
        .filter(|k| data::building_family(**k) != BuildingKind::Walls)
        .map(|k| {
            i64::from(
                rules.base_production_cost(faction, ProductionItem::Building { building: *k }),
            ) * i64::from(data::BUY_COST_PERCENT)
                / 100
        })
        .sum()
}

/// The later steps on top of `base`: Walls and armed units (added together), then the goal
/// doubling.
fn with_defences(state: &GameState, c: &City, mut b: Breakdown) -> Breakdown {
    let base = i64::from(b.total);
    let walls = if c.walls_complete() {
        i64::from(c.walls_level) * i64::from(WALLS_PERCENT)
    } else {
        0
    };
    let guards = i64::from(guards(state, c));
    let guard_percent = guards * i64::from(GUARD_PERCENT);
    let walls_gold = base * walls / 100;
    let both_gold = base * (walls + guard_percent) / 100;
    b.add(
        format!("Walls level {}: +{walls}%", c.walls_level),
        clamp(walls_gold),
    );
    b.add(
        format!(
            "{guards} military unit{} in or next to it: +{guard_percent}%",
            if guards == 1 { "" } else { "s" }
        ),
        clamp(both_gold - walls_gold),
    );
    if holds_goal_vp(state, c) {
        let before = i64::from(b.total);
        b.add(
            format!("Holds VP: x{GOAL_MULTIPLIER}"),
            clamp(before * i64::from(GOAL_MULTIPLIER - 1)),
        );
    }
    b
}

fn clamp(v: i64) -> i32 {
    v.clamp(0, i64::from(i32::MAX)) as i32
}

/// The price of `city` for `buyer` now; 0 for a city that does not exist.
pub fn price(state: &GameState, buyer: PlayerId, city: CityId) -> i32 {
    state
        .cities
        .get(&city)
        .map_or(0, |c| price_breakdown(state, buyer, c).total)
}

/// Cities with a tile owned by `buyer` or next to one, in id order.
pub fn bordering(state: &GameState, buyer: PlayerId) -> BTreeSet<CityId> {
    let mut out = BTreeSet::new();
    for (i, t) in state.map.tiles.iter().enumerate() {
        if t.owner != Some(buyer) {
            continue;
        }
        let h = state.map.hex_at(i);
        if let Some(c) = t.city {
            out.insert(c);
        }
        for n in h.neighbors() {
            if let Some(c) = state.map.get(n).and_then(|t| t.city) {
                out.insert(c);
            }
        }
    }
    out
}

/// Whether one of `c`'s tiles is owned by `buyer` or is next to a tile `buyer` owns.
pub fn touches(state: &GameState, buyer: PlayerId, c: &City) -> bool {
    state.map.tiles.iter().enumerate().any(|(i, t)| {
        t.city == Some(c.id)
            && (t.owner == Some(buyer)
                || state
                    .map
                    .hex_at(i)
                    .neighbors()
                    .into_iter()
                    .any(|n| state.map.get(n).is_some_and(|t| t.owner == Some(buyer))))
    })
}

/// Why `buyer` cannot buy `city`, leaving out its own treasury: what the city's owner and third
/// parties see. None when the city itself is buyable by `buyer`.
pub fn city_blocker(state: &GameState, buyer: PlayerId, city: CityId) -> Option<String> {
    city_blocker_with(state, buyer, city, None)
}

fn city_blocker_with(
    state: &GameState,
    buyer: PlayerId,
    city: CityId,
    border: Option<&BTreeSet<CityId>>,
) -> Option<String> {
    if !buying_on(state) {
        return Some("Buying cities is not in this game".into());
    }
    if !is_buyer(state, buyer) {
        return Some("Only Byzantium can buy cities".into());
    }
    let Some(c) = state.cities.get(&city) else {
        return Some("No such city".into());
    };
    if c.owner == buyer {
        return Some(format!("{} is already yours", c.name));
    }
    if c.owner.is_barbarian() {
        return Some(format!("{} is not for sale", c.name));
    }
    let owner = state.player(c.owner);
    let (mine, theirs) = (state.team_of(buyer), state.team_of(c.owner));
    if mine == theirs {
        return Some(format!("{} is on your team", owner.name));
    }
    if !state
        .diplomacy
        .as_ref()
        .is_some_and(|d| d.met(mine, theirs))
    {
        return Some(format!("You have not met {}", owner.name));
    }
    if state.at_war(buyer, c.owner) {
        return Some(format!("You are at War with {}", owner.name));
    }
    if crate::limited_wars::is_occupied(state, c) {
        return Some(format!("{} is occupied", c.name));
    }
    if c.is_capital {
        return Some(format!("{} is a capital", c.name));
    }
    if c.original_capital {
        return Some(format!("{} was a capital: it is never for sale", c.name));
    }
    let touching = match border {
        Some(set) => set.contains(&city),
        None => touches(state, buyer, c),
    };
    if !touching {
        return Some(format!("{} does not touch your land", c.name));
    }
    if c.resistance > 0 {
        return Some(format!("{} is still resisting its capture", c.name));
    }
    None
}

/// The one refusal for `Order::BuyCity`: order validation, resolution and the buyer's view all use
/// it. None when `buyer` may buy `city` now.
pub fn blocker(state: &GameState, buyer: PlayerId, city: CityId) -> Option<String> {
    blocker_with(state, buyer, city, None)
}

fn blocker_with(
    state: &GameState,
    buyer: PlayerId,
    city: CityId,
    border: Option<&BTreeSet<CityId>>,
) -> Option<String> {
    if let Some(reason) = city_blocker_with(state, buyer, city, border) {
        return Some(reason);
    }
    let cost = price(state, buyer, city);
    let gold = state.player(buyer).gold;
    if gold < cost {
        return Some(format!("Needs {cost} Gold: you have {}", gold.max(0)));
    }
    None
}

/// Check `player`'s `BuyCity` orders against `state` (the state after this list's city orders, so
/// earlier purchases have been paid). One city purchase per turn: a second order in the list is
/// refused.
pub fn validate_orders(state: &GameState, player: PlayerId, orders: &[Order]) -> Vec<OrderError> {
    let mut errors = Vec::new();
    let mut bought = false;
    for (index, order) in orders.iter().enumerate() {
        let Order::BuyCity { city } = order else {
            continue;
        };
        let refusal = if bought {
            Some("One city purchase per turn".into())
        } else {
            blocker(state, player, *city)
        };
        match refusal {
            Some(message) => errors.push(OrderError { index, message }),
            None => bought = true,
        }
    }
    errors
}

/// A city purchase whose Gold was reserved in step 1 (after city orders and actions, before
/// gifts and upkeep) so end-of-turn upkeep cannot silently break a validated purchase forecast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservedBuy {
    pub player: PlayerId,
    pub city: CityId,
    pub seller: PlayerId,
    pub cost: i32,
}

/// Reserve Gold for every legal city purchase in step 1 (after city orders and actions, before
/// gifts and upkeep), in player-id order. Charges the start-of-turn quoted price (`start`) so
/// same-turn guard arrivals or city growth never silently raise the buyer's cost beyond what they
/// agreed to. At most one purchase per player per turn; a refused order is an `OrderFailed`.
pub fn reserve_orders(
    start: &GameState,
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Vec<ReservedBuy> {
    let mut reserved = Vec::new();
    for (player, os) in orders {
        let mut bought_this_turn = false;
        for order in os.iter() {
            let Order::BuyCity { city } = order else {
                continue;
            };
            if bought_this_turn {
                events.push(Event::OrderFailed {
                    player: *player,
                    reason: "City not bought: One city purchase per turn".into(),
                });
                continue;
            }
            if let Some(reason) = city_blocker(state, *player, *city) {
                events.push(Event::OrderFailed {
                    player: *player,
                    reason: format!("City not bought: {reason}"),
                });
                continue;
            }
            let cost = if start.cities.contains_key(city) {
                price(start, *player, *city)
            } else {
                price(state, *player, *city)
            };
            let gold = state.player(*player).gold;
            if gold < cost {
                events.push(Event::OrderFailed {
                    player: *player,
                    reason: format!(
                        "City not bought: needs {cost} Gold, you have {}.",
                        gold.max(0)
                    ),
                });
                continue;
            }
            let seller = state.cities[city].owner;
            state.player_mut(*player).gold -= cost;
            reserved.push(ReservedBuy {
                player: *player,
                city: *city,
                seller,
                cost,
            });
            bought_this_turn = true;
        }
    }
    reserved
}

/// Complete every reserved city purchase at the end of the turn (honoring the authoritative
/// diplomacy boundary result in `boundary_wars`, so any same-turn War declaration or accepted
/// Call to Arms prevents the sale). Refunds the reserved Gold in full if end-of-turn legality
/// fails (War, owner/team change, resistance, or game already finished).
pub fn settle_orders(
    state: &mut GameState,
    reserved: Vec<ReservedBuy>,
    boundary_wars: &std::collections::BTreeSet<(TeamId, TeamId)>,
    events: &mut Vec<Event>,
) {
    if state.finished {
        for r in reserved {
            state.player_mut(r.player).gold =
                crate::validation::credit_gold(state.player(r.player).gold, r.cost);
        }
        return;
    }
    for r in reserved {
        let buyer_team = state.team_of(r.player);
        let seller_team = state.team_of(r.seller);
        if boundary_wars.contains(&crate::diplomacy::pair(buyer_team, seller_team)) {
            state.player_mut(r.player).gold =
                crate::validation::credit_gold(state.player(r.player).gold, r.cost);
            events.push(Event::OrderFailed {
                player: r.player,
                reason: "City not bought: War began this turn".into(),
            });
            continue;
        }
        if let Some(reason) = city_blocker(state, r.player, r.city) {
            state.player_mut(r.player).gold =
                crate::validation::credit_gold(state.player(r.player).gold, r.cost);
            events.push(Event::OrderFailed {
                player: r.player,
                reason: format!("City not bought: {reason}"),
            });
            continue;
        }
        let city = &state.cities[&r.city];
        if city.owner != r.seller {
            let name = city.name.clone();
            state.player_mut(r.player).gold =
                crate::validation::credit_gold(state.player(r.player).gold, r.cost);
            events.push(Event::OrderFailed {
                player: r.player,
                reason: format!("City not bought: {name} changed hands this turn"),
            });
            continue;
        }
        let seller = r.seller;
        let p = state.player_mut(r.player);
        p.cities_bought = p.cities_bought.saturating_add(1);
        if !crate::data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(seller).faction,
        ) {
            state.player_mut(seller).gold =
                crate::validation::credit_gold(state.player(seller).gold, r.cost);
        }
        transfer_city(state, r.city, r.player, events);
        events.push(Event::CityBought {
            city: r.city,
            buyer: r.player,
            seller,
            paid: r.cost,
        });
    }
}

/// Whether a unit of `owner` of the given class (armed or not) may be put on `h`: passable land,
/// no city of another team, no unit of another team and none of the same class.
fn free_for(state: &GameState, h: Hex, owner: PlayerId, military: bool) -> bool {
    state.map.move_cost(h).is_some() && vacant(state, h, owner, military)
}

/// The stacking half of `free_for`, whatever the terrain.
fn vacant(state: &GameState, h: Hex, owner: PlayerId, military: bool) -> bool {
    if state
        .city_at(h)
        .is_some_and(|c| !state.same_team(c.owner, owner))
    {
        return false;
    }
    !state
        .units_at(h)
        .any(|u| !state.same_team(u.owner, owner) || crate::rules::is_military(u.kind) == military)
}

/// Where a unit of `owner` standing at `from` goes when the city it is in is sold: its owner's
/// nearest free city, else the nearest free tile it owns, else the nearest free unowned land
/// (ties: lowest city id, then hex order).
fn relocation(state: &GameState, from: Hex, owner: PlayerId, military: bool) -> Option<Hex> {
    let city = state
        .cities
        .values()
        .filter(|c| c.owner == owner && free_for(state, c.pos, owner, military))
        .min_by_key(|c| (c.pos.distance(from), c.id))
        .map(|c| c.pos);
    if city.is_some() {
        return city;
    }
    let tile = |owned: Option<PlayerId>| {
        state
            .map
            .hexes()
            .filter(|h| {
                state.map.get(*h).is_some_and(|t| t.owner == owned)
                    && free_for(state, *h, owner, military)
            })
            .min_by_key(|h| (h.distance(from), *h))
    };
    tile(Some(owner)).or_else(|| tile(None))
}

/// Hand `city` to `to` peacefully (a sale): no capture effects (module doc). Units of other teams
/// in the city leave for their owner's nearest free city or tile; aircraft rebase or are lost.
pub fn transfer_city(state: &mut GameState, city: CityId, to: PlayerId, events: &mut Vec<Event>) {
    let Some(pos) = state.cities.get(&city).map(|c| c.pos) else {
        return;
    };
    hand_over(state, city, to, events);
    // Units of other teams leave the city.
    let movers: Vec<UnitId> = state
        .units_at(pos)
        .filter(|u| !state.same_team(u.owner, to))
        .map(|u| u.id)
        .collect();
    send_away(state, movers, events);
}

/// Set `id` down on `dest`, with no orders.
pub(crate) fn put(state: &mut GameState, id: UnitId, dest: Hex, events: &mut Vec<Event>) {
    let u = state.units.get_mut(&id).expect("unit");
    let (owner, from) = (u.owner, u.pos);
    u.pos = dest;
    u.goto = None;
    u.path.clear();
    u.path_stop_on_block = false;
    u.blocked_turns = 0;
    u.attack_target = None;
    u.standing_order = None;
    u.fortify = 0;
    u.needs_orders = true;
    events.push(Event::UnitMoved {
        unit: id,
        owner,
        from,
        to: dest,
    });
}

/// Whether `u` may stand on `h` by terrain and borders, as for any move it is ordered to make
/// (Coast with Sailing, Mountains for the Swiss), whoever else is there.
pub(crate) fn may_stand(state: &GameState, u: &crate::state::Unit, h: Hex) -> bool {
    state.tile_move_cost_for(u.owner, h).is_some()
        && state.passage_allowed(u.owner, u.kind, state.map.get(h).and_then(|t| t.owner))
}

/// The nearest free tile outside any city where `id` may stand (ties: land before water, then hex order).
pub(crate) fn nearest_outside(state: &GameState, id: UnitId) -> Option<Hex> {
    let u = &state.units[&id];
    let military = crate::rules::is_military(u.kind);
    state
        .map
        .hexes()
        .filter(|h| {
            state.city_at(*h).is_none()
                && may_stand(state, u, *h)
                && vacant(state, *h, u.owner, military)
        })
        .min_by_key(|h| {
            let land = state.map.get(*h).is_some_and(|t| t.terrain.is_land());
            (h.distance(u.pos), !land, *h)
        })
}

/// [`transfer_city`], leaving the units in the city where they are.
pub(crate) fn hand_over(
    state: &mut GameState,
    city: CityId,
    to: PlayerId,
    events: &mut Vec<Event>,
) {
    let Some(c) = state.cities.get(&city) else {
        return;
    };
    let (from, pos) = (c.owner, c.pos);
    // Aircraft belong to the seller: they rebase to its nearest city with room, else are lost.
    let planes: Vec<UnitId> = crate::rules::air::hangar(state, city)
        .map(|a| a.id)
        .collect();
    for plane in planes {
        let target = state
            .cities
            .values()
            .filter(|d| {
                d.owner == from
                    && d.id != city
                    && (!d.razing || d.population > 1)
                    && !crate::limited_wars::is_occupied(state, d)
                    && crate::rules::air::hangar_blocker(state, d.id).is_none()
            })
            .min_by_key(|d| (d.pos.distance(pos), d.id))
            .map(|d| d.id);
        let i = state
            .aircraft
            .iter()
            .position(|a| a.id == plane)
            .expect("listed above");
        match target {
            Some(dest) => {
                state.aircraft[i].city = dest;
                let kind = state.aircraft[i].kind;
                events.push(Event::AircraftRebased {
                    plane,
                    owner: from,
                    kind,
                    from: city,
                    to: dest,
                });
            }
            None => {
                let a = state.aircraft.remove(i);
                events.push(Event::UnitDestroyed {
                    unit: a.id,
                    owner: from,
                    unit_kind: a.kind,
                    at: pos,
                    unit_name: None,
                });
            }
        }
    }
    let c = state.cities.get_mut(&city).expect("checked");
    // Fractions use the previous owner's Walls price.
    c.walls_fraction = 0;
    c.owner = to;
    c.razing = false;
    c.governor_pick = None;
    c.forge_declined = false;
    c.occupied_from = None;
    c.production_queue_notified.clear();
    for t in &mut state.map.tiles {
        if t.city == Some(city) {
            t.owner = Some(to);
        }
    }
    // Keep what the buyer can build and has the materials for; drop the rest (its progress stays banked).
    let snapshot = state.cities[&city].clone();
    let keep_current = snapshot.producing.is_some_and(|item| {
        crate::economy::production_blocker(state, &snapshot, item, false).is_none()
            && crate::stockpile::start_check::<crate::economy::Blocked>(state, &snapshot, item)
                .is_none()
    });
    let queue: Vec<ProductionItem> = snapshot
        .production_queue
        .iter()
        .copied()
        .filter(|item| crate::economy::production_blocker(state, &snapshot, *item, true).is_none())
        .collect();
    let c = state.cities.get_mut(&city).expect("checked");
    if !keep_current {
        c.switch_production(None);
    }
    c.production_queue = queue;
}

/// Each of `units` goes to its owner's nearest free city or tile ([`relocation`]), its orders
/// cleared; one with nowhere to go is destroyed.
pub(crate) fn send_away(state: &mut GameState, units: Vec<UnitId>, events: &mut Vec<Event>) {
    for id in units {
        let u = &state.units[&id];
        match relocation(state, u.pos, u.owner, crate::rules::is_military(u.kind)) {
            Some(dest) => put(state, id, dest, events),
            None => crate::rules::battle::destroy_unit(state, id, events),
        }
    }
}

/// Every living Byzantium with its current capital, while the fall of Constantinople is on.
pub fn capitals(state: &GameState) -> Vec<(PlayerId, CityId)> {
    if !collapse_on(state) {
        return Vec::new();
    }
    state
        .players
        .iter()
        .filter(|p| p.alive && p.faction == Faction::Byzantium)
        .filter_map(|p| Some((p.id, state.capital_of(p.id)?.id)))
        .collect()
}

/// Whether losing `city` to an enemy ends a Byzantium: its current capital, with the rule on.
pub fn falls_with(state: &GameState, city: &City) -> bool {
    city.is_capital && collapse_on(state) && state.player(city.owner).faction == Faction::Byzantium
}

/// The cities the fall of Byzantium `p` would destroy, in id order: its own, its capital and
/// other peoples' first capitals left out.
pub fn doomed_towns(state: &GameState, p: PlayerId) -> impl Iterator<Item = &City> {
    let lost = move |c: &&City| !c.is_capital && fate(state, c, false, |_| false) == Fate::Lost;
    state.cities_of(p).filter(lost)
}

/// What becomes of a city Byzantium holds when it falls: the one rule for the fall
/// (`resolve_falls`) and its forecast (`limited_wars::fall_forecast`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fate {
    /// The conqueror takes it, at the ordinary conquest points.
    Taken,
    /// It goes back to this empire.
    Home(PlayerId),
    /// It is destroyed.
    Lost,
}

/// The [`Fate`] of `c`, a `capital` that fell this turn or another city its falling owner holds.
/// `falling` names the empires that fall this turn.
pub(crate) fn fate(
    state: &GameState,
    c: &City,
    capital: bool,
    falling: impl Fn(PlayerId) -> bool,
) -> Fate {
    if let Some(legal) = crate::limited_wars::legal_if_occupied(state, c).filter(|p| !falling(*p)) {
        return Fate::Home(legal);
    }
    if !capital && !c.original_capital {
        return Fate::Lost;
    }
    if c.founder != c.owner && state.player(c.founder).alive && !falling(c.founder) {
        Fate::Home(c.founder)
    } else {
        Fate::Taken
    }
}

/// One Byzantium that falls this turn, and the living empire that conquered it.
struct Fall {
    byz: PlayerId,
    capital: CityId,
    captor: PlayerId,
}

/// The fall of Constantinople (module doc), once every army has moved. `before` is [`capitals`]
/// before anyone moved. Who falls and to whom is settled from who holds each capital now, before
/// anything changes, so neither unit ids nor player order decide it.
pub fn collapse(state: &mut GameState, before: &[(PlayerId, CityId)], events: &mut Vec<Event>) {
    let mut held: BTreeMap<PlayerId, (CityId, PlayerId)> = BTreeMap::new();
    let mut home: Vec<(PlayerId, CityId)> = Vec::new();
    for &(byz, capital) in before {
        match state.cities.get(&capital).map(|c| c.owner) {
            // Won back this turn: the capture had cleared the flag.
            Some(p) if p == byz => {
                if let Some(c) = state.cities.get_mut(&capital) {
                    c.is_capital = true;
                }
            }
            Some(p) if rescues(state, p, byz) => home.push((byz, capital)),
            Some(p) => {
                held.insert(byz, (capital, p));
            }
            // The Celts sack what they take. A friend frees it instead (`occupation::freed_for`).
            None => {
                let sacker = events.iter().rev().find_map(|e| match e {
                    Event::CityRazed {
                        city,
                        by,
                        ordered: false,
                        ..
                    } if *city == capital => Some(*by),
                    _ => None,
                });
                if let Some(by) = sacker {
                    held.insert(byz, (capital, by));
                }
            }
        }
    }
    held.retain(|_, (_, p)| !p.is_barbarian());
    let mut falls: Vec<Fall> = Vec::new();
    while let Some(&first) = held.keys().next() {
        // A capital whose holder's own fate is settled, or else a closed loop of Byzantiums: as
        // many steps as there are entries always end on one.
        let settled = held.iter().find(|(_, (_, p))| !held.contains_key(p));
        let Some((&byz, &(capital, holder))) = settled else {
            let mut at = first;
            for _ in 0..held.len() {
                at = held[&at].1;
            }
            while let Some((capital, next)) = held.remove(&at) {
                home.push((at, capital));
                at = next;
            }
            continue;
        };
        held.remove(&byz);
        // A conqueror that falls too leaves its conquest to its own conqueror.
        let captor = falls
            .iter()
            .find(|f| f.byz == holder)
            .map_or(holder, |f| f.captor);
        if rescues(state, captor, byz) {
            home.push((byz, capital));
        } else {
            falls.push(Fall {
                byz,
                capital,
                captor,
            });
        }
    }
    for (byz, capital) in home {
        return_capital(state, byz, capital, events);
    }
    falls.sort_by_key(|f| f.byz);
    resolve_falls(state, &falls, events);
}

/// Whether an army of `holder` in `byz`'s capital saves it instead of conquering it: a teammate's
/// or an ally's (`occupation::freed_for`, #4135).
fn rescues(state: &GameState, holder: PlayerId, byz: PlayerId) -> bool {
    state.same_team(holder, byz) || state.allied(holder, byz)
}

/// `byz` stands and gets its capital back from the army that holds it.
fn return_capital(state: &mut GameState, byz: PlayerId, capital: CityId, events: &mut Vec<Event>) {
    let Some(c) = state.cities.get_mut(&capital) else {
        return;
    };
    let (from, at) = (c.owner, c.pos);
    c.occupied_from = Some(byz);
    crate::limited_wars::send_home(state, capital, false, events);
    if let Some(c) = state.cities.get_mut(&capital) {
        c.is_capital = true;
        c.walls_breached_by = None;
    }
    events.push(Event::CityLiberated {
        city: capital,
        from,
        to: byz,
        at,
        by: None,
    });
}

fn resolve_falls(state: &mut GameState, falls: &[Fall], events: &mut Vec<Event>) {
    let falling = |p: PlayerId| falls.iter().any(|f| f.byz == p);
    // A city one falling Byzantium occupies from another has no owner to go home to.
    let orphans: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| falling(c.owner) && c.occupied_from.is_some_and(falling))
        .map(|c| c.id)
        .collect();
    for id in orphans {
        state
            .cities
            .get_mut(&id)
            .expect("listed above")
            .occupied_from = None;
    }
    let capital = |id: CityId| falls.iter().any(|f| f.capital == id);
    let mut lost: Vec<(CityId, PlayerId)> = Vec::new();
    // Cities that can't be destroyed: first capitals, and the ones lost this turn, with the founder each goes back to.
    let mut protected: Vec<(CityId, PlayerId, Option<PlayerId>)> = Vec::new();
    for f in falls {
        let mut towns = Vec::new();
        for c in crate::limited_wars::owned_cities(state, f.byz) {
            match fate(state, c, capital(c.id), falling) {
                Fate::Lost => towns.push(c.id),
                Fate::Taken => protected.push((c.id, f.captor, None)),
                Fate::Home(founder) => protected.push((c.id, f.captor, Some(founder))),
            }
        }
        lost.extend(towns.iter().map(|t| (*t, f.captor)));
        events.push(Event::CapitalFell {
            player: f.byz,
            captor: f.captor,
            capital: f.capital,
            cities: towns,
            camps: crate::rules::barbarians::on(state),
        });
    }
    for (city, captor, founder) in protected {
        let Some(founder) = founder else {
            crate::rules::battle::capture_city(state, city, captor, events);
            continue;
        };
        // `units::eliminate` sends it home with the cities Byzantium only occupied.
        let slight = data::never_walls(
            state.setup.rule_experiments.faction_rules_off,
            state.player(founder).faction,
        );
        let c = state.cities.get_mut(&city).expect("listed above");
        c.occupied_from = Some(founder);
        if slight {
            crate::rules::battle::destroy_walls(c);
        }
    }
    for (town, captor) in lost {
        crate::rules::barbarians::scatter_town(state, town, captor, events);
    }
    for f in falls {
        crate::rules::units::eliminate(state, f.byz, events);
    }
    for f in falls {
        crate::limited_wars::annex_fallen(state, f.byz, events);
    }
}

/// The public capital of every living Byzantium, with the rule on. `known` is the cities in the
/// view of `me`: nothing here may depend on what an unseen city is.
pub fn capital_views(state: &GameState, me: PlayerId, known: &[CityView]) -> Vec<CapitalFallView> {
    if !collapse_on(state) {
        return Vec::new();
    }
    state
        .players
        .iter()
        .filter(|p| p.alive && p.faction == Faction::Byzantium)
        .map(|p| {
            let held = || known.iter().filter(|c| c.owner == p.id);
            let cost = held()
                .find(|c| c.is_capital)
                .and_then(|c| crate::limited_wars::fall_forecast(state, me, p.id, c.id, known));
            CapitalFallView {
                player: p.id,
                capital: state.capital_of(p.id).map(|c| c.id),
                towns: held()
                    .filter(|c| !c.is_capital && !c.original_capital && c.occupied_from.is_none())
                    .count() as i32,
                unseen: (state.cities_of(p.id).count() - held().count()) as i32,
                camps: crate::rules::barbarians::on(state),
                conquests: cost.as_ref().map_or(0, |c| c.points),
                others: cost.as_ref().is_some_and(|c| c.others),
                joiners: cost.as_ref().map_or(Vec::new(), |c| c.joiners.clone()),
                charge: cost.as_ref().map(|c| {
                    let (player, points) = (p.id, c.points);
                    let fall = conquest_charge::Fall { player, points };
                    conquest_charge::forecast(state, &c.standings, fall, state.team_of(me))
                }),
                standings: cost.map_or(Vec::new(), |c| c.standings),
            }
        })
        .collect()
}

/// The prices `me` may see, for the cities in `known` (the cities in its view): a Byzantium
/// viewer sees every known city of another empire with its own `blocker`; any other viewer sees
/// the cities each Byzantium it has met could buy (`city_blocker` None), and its own cities that
/// touch a Byzantium's land with their `city_blocker`. Empty with the rule off.
pub fn buy_views(state: &GameState, me: PlayerId, known: &BTreeSet<CityId>) -> Vec<CityBuyView> {
    if !buying_on(state) {
        return Vec::new();
    }
    let my_team = state.team_of(me);
    let mut out = Vec::new();
    for buyer in state.players.iter().filter(|p| is_buyer(state, p.id)) {
        let buyer = buyer.id;
        let mine = buyer == me;
        let buyer_team = state.team_of(buyer);
        if !mine
            && buyer_team != my_team
            && !state
                .diplomacy
                .as_ref()
                .is_some_and(|d| d.met(my_team, buyer_team))
        {
            continue;
        }
        let border = bordering(state, buyer);
        for c in state.cities.values() {
            if !known.contains(&c.id) || c.owner.is_barbarian() || state.same_team(c.owner, buyer) {
                continue;
            }
            let blocker = if mine {
                blocker_with(state, buyer, c.id, Some(&border))
            } else {
                let b = city_blocker_with(state, buyer, c.id, Some(&border));
                let own_bordering = c.owner == me && border.contains(&c.id);
                if b.is_some() && !own_bordering {
                    continue;
                }
                b
            };
            let base_total = base_breakdown(state, c).total;
            let breakdown = price_breakdown(state, buyer, c);
            let price = breakdown.total;
            let holds_goal = holds_goal_vp(state, c);
            let guards = guards(state, c);
            let treasury = state.player(buyer).gold;
            let short_of_gold = if mine
                && treasury < price
                && blocker.as_deref().is_some_and(|b| b.starts_with("Needs "))
            {
                price - treasury.max(0)
            } else {
                0
            };
            out.push(CityBuyView {
                city: c.id,
                buyer,
                price,
                breakdown,
                blocker,
                base_price: base_total,
                buildings_gold: clamp(building_gold(state, c)),
                holds_goal,
                guards,
                short_of_gold,
            });
        }
    }
    out
}
