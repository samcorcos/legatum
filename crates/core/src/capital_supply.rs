//! Byzantium's capital supply (#5298, standard in every game since #5343): every other city sends
//! half its Production and half its spare Food to the capital, and the capital works land up to
//! 5 tiles away. `food::Plan` splits Food and [`production`] splits Production, for the turn and
//! for every forecast of it.
use crate::food::Flow;
use crate::state::{City, GameState};
use crate::types::{CityId, Faction, PlayerId, Yields};
use crate::view::{CityView, PlayerView};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a city sends of `amount`.
pub fn half(amount: i32) -> i32 {
    amount.max(0) / 2
}

/// How far Byzantium's capital works its land under the rule. Every other city: `CITY_WORK_RADIUS`.
pub const CAPITAL_REACH: i32 = 5;

/// How far from its centre a city works the tiles it owns: the one place that says so.
#[inline]
pub fn reach(
    rules: &crate::experiments::RuleExperiments,
    is_capital: bool,
    faction: impl FnOnce() -> Faction,
) -> i32 {
    if is_capital && applies(rules, faction()) {
        CAPITAL_REACH
    } else {
        crate::data::CITY_WORK_RADIUS
    }
}

/// [`reach`] of `city`.
#[inline]
pub fn reach_of(state: &GameState, city: &City) -> i32 {
    reach(&state.setup.rule_experiments, city.is_capital, || {
        state.player(city.owner).faction
    })
}

/// [`reach`] of a city a player knows.
#[inline]
pub fn reach_in_view(view: &PlayerView, city: &CityView) -> i32 {
    reach(&view.rule_experiments, city.is_capital, || {
        view.faction_of(city.owner)
    })
}

/// Whether the rule is in this game for `faction`.
pub fn applies(rules: &crate::experiments::RuleExperiments, faction: Faction) -> bool {
    faction == Faction::Byzantium
        && !rules.rule_off(crate::experiments::FactionRule::ByzantiumCapitalSupply)
}

fn works(state: &GameState, c: &City) -> bool {
    c.resistance == 0
        && !c.razing
        && !crate::limited_wars::is_occupied(state, c)
        && crate::rules::occupation::city_freeze(state, c).is_none()
}

/// The capital `player`'s other cities send to. None: every city keeps what it makes.
pub fn capital(state: &GameState, player: PlayerId) -> Option<CityId> {
    if player.is_barbarian()
        || !applies(&state.setup.rule_experiments, state.player(player).faction)
    {
        return None;
    }
    state
        .capital_of(player)
        .filter(|c| works(state, c))
        .map(|c| c.id)
}

/// Whether `c` sends half of what it makes to its capital.
pub fn sends(state: &GameState, c: &City) -> bool {
    works(state, c) && capital(state, c.owner).is_some_and(|capital| capital != c.id)
}

/// The Production that leaves each city: half from every city in `made` but the capital, where it
/// is negative because it arrives there.
pub fn split(capital: CityId, made: impl Iterator<Item = (CityId, i32)>) -> BTreeMap<CityId, i32> {
    let mut out: BTreeMap<CityId, i32> = made
        .filter(|&(id, _)| id != capital)
        .map(|(id, production)| (id, half(production)))
        .filter(|&(_, sent)| sent > 0)
        .collect();
    let total: i32 = out.values().sum();
    if total > 0 {
        out.insert(capital, -total);
    }
    out
}

/// [`split`] for `player`'s cities, from what each makes itself (`yields`).
pub fn production(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
) -> BTreeMap<CityId, i32> {
    let Some(capital) = capital(state, player) else {
        return BTreeMap::new();
    };
    let made = state
        .cities_of(player)
        .filter(|c| works(state, c))
        .filter_map(|c| Some((c.id, yields.get(&c.id)?.production)));
    split(capital, made)
}

/// The Production `c` has for its own build: what it keeps, or the capital's with what it receives.
pub(crate) fn build_rate(state: &GameState, c: &City) -> i32 {
    let sent = crate::industry::seen_supply(state, c.owner);
    let made = crate::economy::city_totals(state, c).production;
    made - sent.get(&c.id).copied().unwrap_or(0)
}

/// Counts `sent` into the Production each city lends by road (`industry::transfers_from_corridors`).
pub fn add(lent: &mut BTreeMap<CityId, i32>, sent: &BTreeMap<CityId, i32>) {
    for (&id, &amount) in sent {
        *lent.entry(id).or_default() += amount;
    }
}

/// One empire's Food, split.
#[derive(Clone, Debug, Default)]
pub(crate) struct FoodHome {
    /// What moves to the capital, by city (`Flow::home`).
    pub flows: BTreeMap<CityId, Flow>,
    /// Each city's Food after its people have eaten and the split is made.
    pub net: BTreeMap<CityId, i32>,
    /// The Food sent by cities joined to the capital by road, which earns the road bonus.
    pub joined: i32,
    capital: Option<CityId>,
}

/// Split the spare Food of `cities`: each one's id, road network and Food after its people have eaten.
pub(crate) fn food(
    turn: u32,
    bonus: i32,
    capital: CityId,
    cities: &[(CityId, Option<usize>, i32)],
) -> FoodHome {
    let road = cities.iter().find(|c| c.0 == capital).and_then(|c| c.1);
    let mut home = FoodHome {
        net: cities.iter().map(|&(id, _, net)| (id, net)).collect(),
        capital: Some(capital),
        ..Default::default()
    };
    let mut total = 0;
    for &(id, network, net) in cities.iter().filter(|c| c.0 != capital) {
        let sent = half(net);
        let by_road = road.is_some() && network == road;
        home.net.insert(id, net - sent);
        home.flows.insert(
            id,
            Flow {
                home: -sent,
                home_road: by_road,
                shares: true,
                ..Flow::default()
            },
        );
        total += sent;
        home.joined += if by_road { sent } else { 0 };
    }
    // The fraction of a Food is paid in turn over ten turns, as on any road (`food::Network::prepare`).
    let whole = home.joined * bonus / 100;
    let paid = (home.joined * (bonus / 10) + (turn % 10) as i32) / 10;
    // What the capital may sell does not count the odd Food, so that a sale never misses it.
    *home.net.entry(capital).or_default() += total + whole;
    home.flows.insert(
        capital,
        Flow {
            home: total + paid,
            ..Flow::default()
        },
    );
    home
}

impl FoodHome {
    /// Put what the roads and the Food deals move on top.
    pub fn merge(self, flows: &mut BTreeMap<CityId, Flow>) {
        for (id, home) in self.flows {
            let flow = flows.entry(id).or_default();
            flow.home = home.home;
            flow.home_road = home.home_road;
            flow.shares |= home.shares;
        }
        if let Some(capital) = self.capital {
            flows.retain(|&id, f| id != capital || *f != Flow::default());
        }
    }
}

/// What one city sends to the capital each turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyLine {
    /// The city at the other end: the capital for a sender, the sender for the capital.
    pub city: CityId,
    pub food: i32,
    pub production: i32,
    /// Roads join the two, so the Food earns the road bonus.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub road: bool,
}

/// `CityDetail::capital_supply`: what the city sends, or what the capital receives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<SupplyLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<SupplyLine>,
    /// The Food the roads add to what arrives.
    #[serde(default)]
    pub road_food: i32,
}

impl SupplyView {
    /// What the city gains, or loses below zero.
    pub fn production(&self) -> i32 {
        let received: i32 = self.from.iter().map(|l| l.production).sum();
        received - self.to.map_or(0, |l| l.production)
    }
}

/// Every city's part, from the same Production and Food the turn moves.
pub(crate) fn views(
    state: &GameState,
    player: PlayerId,
    production: &BTreeMap<CityId, i32>,
    food: &BTreeMap<CityId, Flow>,
) -> BTreeMap<CityId, SupplyView> {
    let mut out = BTreeMap::new();
    let Some(capital) = capital(state, player) else {
        return out;
    };
    let mut received = SupplyView::default();
    for c in state.cities_of(player).filter(|c| sends(state, c)) {
        let flow = food.get(&c.id).copied().unwrap_or_default();
        let line = SupplyLine {
            city: c.id,
            food: -flow.home,
            production: production.get(&c.id).copied().unwrap_or(0),
            road: flow.home_road,
        };
        received.from.push(line);
        let to = SupplyLine {
            city: capital,
            ..line
        };
        out.insert(
            c.id,
            SupplyView {
                to: Some(to),
                ..Default::default()
            },
        );
    }
    if !received.from.is_empty() {
        let sent: i32 = received.from.iter().map(|l| l.food).sum();
        received.road_food = food.get(&capital).map_or(0, |f| f.home) - sent;
        out.insert(capital, received);
    }
    out
}

#[cfg(test)]
#[path = "capital_supply_tests.rs"]
mod tests;
