//! Automatic sharing of this turn's harvest. Stores never leave a city. The
//! commercial road graph, local yields and all sales are frozen before growth.
use crate::capital_supply::{self, FoodHome};
use crate::data::FOOD_PER_POP;
use crate::state::GameState;
use crate::types::{CityId, PlayerId, ProductionItem, TechId, UnitKind, Yields};
use crate::{economy, roads};
use std::collections::{BTreeMap, BTreeSet};

type Harvest = BTreeMap<CityId, Yields>;
type Transfer = (PlayerId, PlayerId, i32);

/// What one city puts on the roads this turn and what comes back to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flow {
    /// Its share of the pool, and any Food it sells abroad.
    pub sent: i32,
    /// Its part of the pool, the road bonus and bought Food included.
    pub received: i32,
    /// It pools Food with other cities of its empire, even on a turn when none moves.
    pub shares: bool,
    /// What the capital receives from Byzantium's other cities, its road bonus included, or below
    /// zero what this city sends there (`capital_supply`).
    pub home: i32,
    /// Roads join this city to that capital.
    pub home_road: bool,
}

impl Flow {
    pub fn net(self) -> i32 {
        self.received - self.sent + self.home
    }
}

pub(crate) fn net_changes(flows: BTreeMap<CityId, Flow>) -> BTreeMap<CityId, i32> {
    flows
        .into_iter()
        .map(|(id, flow)| (id, flow.net()))
        .filter(|&(_, net)| net != 0)
        .collect()
}

pub fn bonus_percent(state: &GameState, player: PlayerId) -> i32 {
    bonus_percent_for_techs(&state.player(player).techs)
}

pub fn bonus_percent_for_techs(techs: &crate::kind_set::KindSet<TechId>) -> i32 {
    if techs.contains(&TechId::Refrigeration) {
        30
    } else if techs.contains(&TechId::Railways) {
        20
    } else {
        10
    }
}

#[derive(Clone)]
struct Source {
    id: CityId,
    net: i32,
    retained_sale: i32,
    shared_sale: i32,
    contribution: i32,
    available_share: i32,
}

#[derive(Clone, Default)]
struct Network {
    cities: Vec<Source>,
    deficit: i32,
    pool: i32,
    // Conservative capacity excludes this turn's fractional rounding point.
    available: i32,
    available_pool: i32,
    bought: i32,
    /// Its cities send their Food to the capital instead of sharing it here (`capital_supply`).
    home: bool,
}

impl Network {
    fn pools(&self) -> bool {
        self.cities.len() > 1 && !self.home
    }

    fn prepare(&mut self, turn: u32, bonus: i32) {
        let domestic = self.pools();
        let mut shared = 0;
        for city in &mut self.cities {
            if domestic {
                self.deficit += (-city.net).max(0);
            }
            self.available += city.net.max(0);
            if domestic {
                city.contribution = city.net.max(0) / 2;
                // Attribute each whole bonus unit to its source exactly once
                // so a separate, unsafe feeder cannot lend export capacity.
                let before = shared * bonus / 100;
                shared += city.contribution;
                city.available_share = city.contribution + (shared * bonus / 100 - before);
            }
        }
        let whole_bonus = shared * bonus / 100;
        self.available = (self.available + whole_bonus - self.deficit).max(0);
        self.available_pool = (shared + whole_bonus - self.deficit).max(0);
        self.pool = shared + (shared * (bonus / 10) + (turn % 10) as i32) / 10;
    }

    // A sale cannot change how much Food a network shares, or relieve an
    // existing shortage by pulling extra Food from a donor. First sell the
    // eligible source's retained surplus 1:1, then any spare pooled harvest.
    fn sell(&mut self, i: usize, amount: i32) -> i32 {
        let city = &mut self.cities[i];
        let limit = self.available.min(amount);
        let local = limit.min(city.net.max(0) - city.contribution - city.retained_sale);
        let pooled = (limit - local)
            .min(self.available_pool)
            .min(city.available_share - city.shared_sale);
        city.retained_sale += local;
        city.shared_sale += pooled;
        self.available_pool -= pooled;
        self.pool -= pooled;
        self.available -= local + pooled;
        local + pooled
    }

    /// Food that leaves whatever the network seems able to spare: the start of the turn showed it
    /// going, and a cut out of sight can split the network. Never more than was harvested.
    fn debit(&mut self, amount: i32) -> i32 {
        let mut left = amount;
        for city in &mut self.cities {
            let kept = city.net.max(0) - city.contribution - city.retained_sale;
            let taken = left.min(kept.max(0));
            city.retained_sale += taken;
            left -= taken;
        }
        let pooled = left.min(self.pool.max(0));
        self.pool -= pooled;
        let sent = amount - left + pooled;
        self.available = (self.available - sent).max(0);
        self.available_pool = self.available_pool.min(self.pool);
        sent
    }

    fn distribute(self, turn: u32, out: &mut BTreeMap<CityId, Flow>) {
        let count = self.cities.len();
        let shares = self.pools();
        let mut flows: Vec<_> = self
            .cities
            .iter()
            .map(|c| Flow {
                sent: c.contribution + c.retained_sale,
                received: 0,
                shares,
                ..Flow::default()
            })
            .collect();
        let mut pool = self.pool + self.bought;
        // First cover the most negative balances. Equal deficits and leftover
        // growth points take turns so the oldest city cannot monopolize them.
        let start = turn as usize % count;
        let mut order: Vec<_> = (0..count).filter(|&i| self.cities[i].net < 0).collect();
        order.sort_unstable_by_key(|&i| (self.cities[i].net, (i + count - start) % count));
        for i in order {
            let relief = pool.min(-self.cities[i].net);
            flows[i].received += relief;
            pool -= relief;
        }
        for (i, city) in self.cities.into_iter().enumerate() {
            let odd = (i + count - start) % count < pool as usize % count;
            flows[i].received += pool / count as i32 + i32::from(odd);
            if flows[i] != Flow::default() {
                out.insert(city.id, flows[i]);
            }
        }
    }
}

/// Food that the viewer sells or buys over one road network of its own.
#[derive(Clone, Debug)]
pub(crate) struct Leg {
    pub from: PlayerId,
    pub to: PlayerId,
    pub food: i32,
    /// The viewer's cities there that the goods can leave from or come in at.
    pub cities: Vec<CityId>,
    /// Whether it counts in that network's sharing. Food bought for a city that shares in none ends there.
    pub pooled: bool,
}

#[derive(Clone, Default)]
struct Plan {
    legs: Vec<Leg>,
    viewer: Option<PlayerId>,
    unfilled: Vec<Transfer>,
    networks: BTreeMap<(PlayerId, usize), Network>,
    homes: Vec<FoodHome>,
    transfers: Vec<Transfer>,
}

impl Plan {
    fn new(state: &GameState, yields: &Harvest, viewer: Option<PlayerId>) -> Self {
        let sight = roads::CommercialSight::new(state, viewer);
        Self::with_sight(state, yields, viewer, &sight)
    }

    fn with_sight(
        state: &GameState,
        yields: &Harvest,
        viewer: Option<PlayerId>,
        sight: &roads::CommercialSight,
    ) -> Self {
        let mut plan = Self {
            viewer,
            ..Self::default()
        };
        let has_roads = state.map.has_roads();
        for p in &state.players {
            if !p.alive || viewer.is_some_and(|v| v != p.id) || p.tomb_work {
                continue;
            }
            let home = plan.send_home(state, yields, p.id, sight);
            if !has_roads {
                continue;
            }
            let mut components = None;
            for c in state.cities_of(p.id) {
                let Some(y) = yields.get(&c.id) else { continue };
                let Some(i) = state.map.index(c.pos) else {
                    continue;
                };
                if !state.map.is_road(c.pos)
                    || !sight.endpoint(state, c, i)
                    || c.producing.is_some_and(|item| {
                        crate::rules::cities::egypt_building(state, c, item)
                            && economy::production_blocker(state, c, item, false).is_none()
                    })
                {
                    continue;
                }
                let labels = components.get_or_insert_with(|| sight.components(state, p.id, p.id));
                let Some(label) = labels[i] else { continue };
                let network = plan.networks.entry((p.id, label)).or_default();
                network.home = home.is_some();
                let left = home.and_then(|h| plan.homes[h].net.get(&c.id).copied());
                network.cities.push(Source {
                    id: c.id,
                    net: left.unwrap_or(y.food - c.population * FOOD_PER_POP),
                    retained_sale: 0,
                    shared_sale: 0,
                    contribution: 0,
                    available_share: 0,
                });
            }
        }
        for (&(owner, _), net) in &mut plan.networks {
            net.prepare(state.turn, bonus_percent(state, owner));
        }
        if has_roads && let Some(d) = &state.diplomacy {
            // The viewer's own deals go by what arrives at the start of the turn (`deal_start`).
            let start = crate::deal_start::DealStart::of(state, viewer);
            let mut arriving: BTreeMap<(PlayerId, bool), i32> = BTreeMap::new();
            for deal in &d.food_deals {
                if !d.contract_live(state, deal.from, deal.to, deal.turns_left)
                    || viewer.is_some_and(|v| v != deal.from && v != deal.to)
                {
                    continue;
                }
                let mut amount = deal.food_per_turn;
                let (partner, food) = if viewer == Some(deal.to) {
                    (deal.from, start.and_then(|s| s.food(deal.from)))
                } else {
                    (deal.to, start.and_then(|s| s.food_sent(deal.to)))
                };
                if let Some(food) = food {
                    let left = arriving
                        .entry((partner, deal.from == partner))
                        .or_insert(food);
                    amount = amount.min(*left);
                    *left -= amount;
                }
                let delivered = plan.ship_own(state, sight, start, deal, amount);
                if delivered > 0 {
                    plan.transfers.push((deal.from, deal.to, delivered));
                }
                if delivered < deal.food_per_turn {
                    plan.unfilled
                        .push((deal.from, deal.to, deal.food_per_turn - delivered));
                }
            }
        }
        plan
    }

    /// Split the Food of an empire whose cities feed its capital, before any road or deal moves it.
    /// Gives the place of the split in `homes`.
    fn send_home(
        &mut self,
        state: &GameState,
        yields: &Harvest,
        owner: PlayerId,
        sight: &roads::CommercialSight,
    ) -> Option<usize> {
        let capital = capital_supply::capital(state, owner)?;
        let components = sight.components(state, owner, owner);
        let cities: Vec<_> = state
            .cities_of(owner)
            .filter(|c| c.id == capital || capital_supply::sends(state, c))
            .filter_map(|c| {
                let net = yields.get(&c.id)?.food - c.population * FOOD_PER_POP;
                let road = state.map.index(c.pos).and_then(|i| components[i]);
                Some((c.id, road, net))
            })
            .collect();
        let bonus = bonus_percent(state, owner);
        self.homes
            .push(capital_supply::food(state.turn, bonus, capital, &cities));
        Some(self.homes.len() - 1)
    }

    /// What every city sends and receives, and the legs of the Food deals.
    fn finish(self, turn: u32) -> (BTreeMap<CityId, Flow>, Vec<Leg>) {
        let mut out = BTreeMap::new();
        for network in self.networks.into_values() {
            network.distribute(turn, &mut out);
        }
        for home in self.homes {
            home.merge(&mut out);
        }
        (out, self.legs)
    }

    /// One running contract. With a `start` record the viewer's own road counts as open or cut
    /// by it; where the known roads don't explain a delivery, any of their road cities may
    /// send or take it, so as not to show which road is cut.
    fn ship_own(
        &mut self,
        state: &GameState,
        sight: &roads::CommercialSight,
        start: Option<&crate::deal_start::DealStart>,
        deal: &crate::diplomacy::ActiveFoodDeal,
        amount: i32,
    ) -> i32 {
        let (from, to) = (deal.from, deal.to);
        let Some((start, viewer)) = start.zip(self.viewer) else {
            return self.ship(state, sight, from, to, amount);
        };
        let partner = if from == viewer { to } else { from };
        let known = roads::commercial_connected_with_sight(state, from, to, sight);
        if amount <= 0 || !start.passes(state, partner, known) {
            return 0;
        }
        if known && start.food_sent(to).is_none() {
            return self.ship(state, sight, from, to, amount);
        }
        let mut sent = self.route(state, sight, from, to, amount, None);
        if from == viewer && start.food_sent(to).is_some() {
            for (&(owner, _), net) in &mut self.networks {
                if owner != viewer || sent == amount {
                    continue;
                }
                let food = net.debit(amount - sent);
                sent += food;
                if food > 0 {
                    self.legs.push(Leg {
                        from,
                        to,
                        food,
                        pooled: true,
                        cities: net.cities.iter().map(|c| c.id).collect(),
                    });
                }
            }
            // The measured total stands even when the known roads explain less of it, such as a
            // sharing bonus earned over a road the viewer has not seen. No city pays for the rest.
            if self.networks.keys().any(|n| n.0 == viewer) {
                return amount;
            }
        }
        sent
    }

    fn ship(
        &mut self,
        state: &GameState,
        sight: &roads::CommercialSight,
        from: PlayerId,
        to: PlayerId,
        amount: i32,
    ) -> i32 {
        if from == to || amount <= 0 || state.at_war(from, to) {
            return 0;
        }
        let both = sight.components(state, from, to);
        self.route(state, sight, from, to, amount, Some(&both))
    }

    /// `both` labels the roads the two empires share. `None`: the known roads don't explain a
    /// delivery that is known to pass, so all of the viewer's road cities are on it, and the
    /// partner's are not asked for (the viewer may not know them, or remember them wrongly).
    fn route(
        &mut self,
        state: &GameState,
        sight: &roads::CommercialSight,
        from: PlayerId,
        to: PlayerId,
        amount: i32,
        both: Option<&[Option<usize>]>,
    ) -> i32 {
        let at = |i: usize| both.map_or(Some(0), |both| both[i]);
        let label = |id: &CityId| state.map.index(state.cities[id].pos).and_then(at);
        // Visible forecasts know the contract and public endpoints, never
        // another player's private harvest, production or competing sales.
        let foreign = |p| self.viewer.is_some_and(|v| v != p);
        let endpoints = |p| {
            if both.is_none() && foreign(p) {
                return BTreeSet::from([0]);
            }
            state
                .cities_of(p)
                .filter_map(|c| {
                    let i = state.map.index(c.pos)?;
                    at(i).filter(|_| state.map.is_road(c.pos) && sight.endpoint(state, c, i))
                })
                .collect::<BTreeSet<_>>()
        };
        // A public endpoint receives a promised shipment even if its private
        // production choice prevents growth. Keep the debit (and reservation)
        // on the seller. A city spending its surplus on a Tomb or
        // Egyptian construction can never turn imports into progress.
        let mut destinations: BTreeMap<_, _> =
            endpoints(to).into_iter().map(|l| (l, None)).collect();
        for (&key, net) in &self.networks {
            if key.0 == to {
                for l in net.cities.iter().filter_map(|c| label(&c.id)) {
                    destinations.insert(l, Some(key));
                }
            }
        }
        if foreign(from) {
            let origins = endpoints(from);
            if let Some(destination) = origins.iter().find_map(|l| destinations.get(l)) {
                if let Some(key) = destination {
                    self.networks.get_mut(key).expect("destination").bought += amount;
                }
                let into = origins.iter().find(|l| destinations.contains_key(l));
                let cities = match destination {
                    Some(key) => self.networks[key].cities.iter().map(|c| c.id).collect(),
                    None => state.cities_of(to).map(|c| c.id).collect::<Vec<_>>(),
                };
                self.legs.push(Leg {
                    from,
                    to,
                    food: amount,
                    pooled: destination.is_some(),
                    cities: (cities.into_iter())
                        .filter(|c| label(c).as_ref() == into)
                        .collect(),
                });
                return amount;
            }
            return 0;
        }
        let mut left = amount;
        let mut orders = Vec::new();
        for (&(owner, _), net) in &mut self.networks {
            if owner != from || net.available == 0 {
                continue;
            }
            let count = net.cities.len();
            let mut over: BTreeMap<usize, i32> = BTreeMap::new();
            for offset in 0..count {
                let i = (state.turn as usize + offset) % count;
                let Some((road, dest)) =
                    label(&net.cities[i].id).and_then(|l| Some((l, destinations.get(&l)?)))
                else {
                    continue;
                };
                let sent = net.sell(i, left);
                *over.entry(road).or_default() += sent;
                if let Some(key) = dest
                    && sent > 0
                {
                    orders.push((*key, sent));
                }
                left -= sent;
                if left == 0 {
                    break;
                }
            }
            if self.viewer == Some(from) {
                for (road, food) in over.into_iter().filter(|o| o.1 > 0) {
                    let ids = net.cities.iter().map(|c| c.id);
                    self.legs.push(Leg {
                        from,
                        to,
                        food,
                        pooled: true,
                        cities: ids.filter(|c| label(c) == Some(road)).collect(),
                    });
                }
            }
            if left == 0 {
                break;
            }
        }
        for (dest, sent) in orders {
            self.networks.get_mut(&dest).expect("destination").bought += sent;
        }
        amount - left
    }
}

/// Signed deltas to apply after local yields (including Food projects, upkeep
/// and Nile production), before growth. Omitted cities have zero adjustment.
pub fn adjustments(
    state: &GameState,
    yields: &Harvest,
    viewer: Option<PlayerId>,
) -> BTreeMap<CityId, i32> {
    net_changes(flows(state, yields, viewer))
}

pub(crate) fn flows(
    state: &GameState,
    yields: &Harvest,
    viewer: Option<PlayerId>,
) -> BTreeMap<CityId, Flow> {
    flows_and_legs(state, yields, viewer).0
}

pub(crate) fn flows_and_legs(
    state: &GameState,
    yields: &Harvest,
    viewer: Option<PlayerId>,
) -> (BTreeMap<CityId, Flow>, Vec<Leg>) {
    Plan::new(state, yields, viewer).finish(state.turn)
}

/// Planning-visibility variant of [`adjustments`] using a caller-supplied start-of-turn
/// visibility mask (so newly bought units during order projection never reveal fogged blockers).
pub(crate) fn adjustments_visible(
    state: &GameState,
    yields: &Harvest,
    viewer: PlayerId,
    visible: &crate::bitset::BitSet,
) -> BTreeMap<CityId, i32> {
    let sight = roads::CommercialSight::with_visible(state, viewer, visible.clone());
    net_changes(
        Plan::with_sight(state, yields, Some(viewer), &sight)
            .finish(state.turn)
            .0,
    )
}

/// One live Food trade contract involving the viewer, for [`viewer_adjustments_from`].
pub struct ViewerFoodDeal {
    /// True when the viewer is the seller (`deal.from == me`), false when the viewer is the buyer.
    pub outgoing: bool,
    pub amount: i32,
    /// Commercial road component labels for `(deal.from, deal.to)` under planning visibility.
    pub both: Vec<Option<usize>>,
    /// Counterparty public commercial endpoint tile indices (non-razing cities).
    pub partner_endpoints: Vec<usize>,
    /// A sale whose `amount` leaves even when the known roads show no Food to spare.
    pub fixed: bool,
}

/// Pure single-viewer shared Food harvest and Food-deal adjustment helper sharing [`Network`]
/// math with [`adjustments`] for client-side forecasts (`crates/client/src/plan.rs`).
/// `capital`: where the viewer's cities send half their spare Food (`capital_supply`). Then
/// `own_sources` also holds the cities without a road.
pub fn viewer_adjustments_from(
    turn: u32,
    bonus: i32,
    capital: Option<CityId>,
    own_sources: &[(CityId, usize, i32)],
    own_components: &[Option<usize>],
    own_endpoints: &[usize],
    deals: &[ViewerFoodDeal],
) -> BTreeMap<CityId, i32> {
    let mut networks: BTreeMap<usize, Network> = BTreeMap::new();
    let mut city_tile: BTreeMap<CityId, usize> = BTreeMap::new();
    let label_at = |tile: usize| own_components.get(tile).copied().flatten();
    let home = capital.map(|capital| {
        let cities = own_sources
            .iter()
            .map(|&(id, i, net)| (id, label_at(i), net));
        capital_supply::food(turn, bonus, capital, &cities.collect::<Vec<_>>())
    });
    for &(id, tile_idx, net) in own_sources {
        let Some(label) = label_at(tile_idx) else {
            continue;
        };
        let net = home.as_ref().map_or(net, |h| h.net[&id]);
        city_tile.insert(id, tile_idx);
        let network = networks.entry(label).or_default();
        network.home = home.is_some();
        network.cities.push(Source {
            id,
            net,
            retained_sale: 0,
            shared_sale: 0,
            contribution: 0,
            available_share: 0,
        });
    }
    for net in networks.values_mut() {
        net.prepare(turn, bonus);
    }
    for deal in deals {
        if deal.amount <= 0 {
            continue;
        }
        if !deal.outgoing {
            let origins: BTreeSet<usize> = deal
                .partner_endpoints
                .iter()
                .filter_map(|&i| deal.both.get(i).copied().flatten())
                .collect();
            let mut destinations: BTreeMap<usize, Option<usize>> = own_endpoints
                .iter()
                .filter_map(|&i| deal.both.get(i).copied().flatten())
                .map(|l| (l, None))
                .collect();
            for (&own_label, net) in &networks {
                for c in &net.cities {
                    if let Some(l) = city_tile
                        .get(&c.id)
                        .and_then(|&i| deal.both.get(i).copied().flatten())
                    {
                        destinations.insert(l, Some(own_label));
                    }
                }
            }
            if let Some(Some(key)) = origins.iter().find_map(|l| destinations.get(l)) {
                networks.get_mut(key).expect("destination").bought += deal.amount;
            }
        } else {
            let destinations: BTreeSet<usize> = deal
                .partner_endpoints
                .iter()
                .filter_map(|&i| deal.both.get(i).copied().flatten())
                .collect();
            let mut left = deal.amount;
            for net in networks.values_mut() {
                if net.available == 0 {
                    continue;
                }
                let count = net.cities.len();
                for offset in 0..count {
                    let i = (turn as usize + offset) % count;
                    let linked = city_tile
                        .get(&net.cities[i].id)
                        .and_then(|&idx| deal.both.get(idx).copied().flatten())
                        .is_some_and(|l| destinations.contains(&l));
                    if !linked {
                        continue;
                    }
                    let sent = net.sell(i, left);
                    left -= sent;
                    if left == 0 {
                        break;
                    }
                }
                if left == 0 {
                    break;
                }
            }
            if deal.fixed {
                for net in networks.values_mut() {
                    left -= net.debit(left);
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    for network in networks.into_values() {
        network.distribute(turn, &mut out);
    }
    if let Some(home) = home {
        home.merge(&mut out);
    }
    net_changes(out)
}

/// Reproduce the engine's pre-growth harvest, including Production already
/// sent abroad from a Food project. Reuse the viewer's corridor work if known.
fn harvest(
    state: &GameState,
    players: &BTreeSet<PlayerId>,
    viewer: Option<PlayerId>,
    exports: Option<&BTreeMap<CityId, i32>>,
) -> Harvest {
    harvest_with_visible(state, players, viewer, exports, None)
}

fn harvest_with_visible(
    state: &GameState,
    players: &BTreeSet<PlayerId>,
    viewer: Option<PlayerId>,
    exports: Option<&BTreeMap<CityId, i32>>,
    visible_override: Option<&crate::bitset::BitSet>,
) -> Harvest {
    let mut yields = Harvest::new();
    let sends = |&p: &PlayerId| capital_supply::capital(state, p).is_some();
    if players.is_empty() || !state.map.has_roads() && !players.iter().any(sends) {
        return yields;
    }
    let wonders = economy::map_wonders(state);
    for &p in players {
        if viewer.is_some_and(|v| v != p) {
            continue;
        }
        let denials = economy::denial_sources(state, p);
        for city in state.cities_of(p) {
            let y = economy::city_totals_with_wonders_and_denials(state, city, &wonders, &denials);
            yields.insert(city.id, y);
        }
        let home = capital_supply::production(state, p, &yields);
        if !state.setup.rule_experiments.industry && home.is_empty() {
            continue;
        }
        let owned;
        let outgoing = if let Some(out) = exports.filter(|_| viewer == Some(p)) {
            out
        } else {
            let corridors = if let Some(observer) = viewer {
                if let Some(vis) = visible_override {
                    crate::industry::corridors_for_player_visible(state, p, &yields, vis)
                } else {
                    let visible = crate::visibility::visible_tiles(state, state.team_of(observer));
                    crate::industry::corridors_for_player_visible(state, p, &yields, &visible)
                }
            } else {
                crate::industry::corridors_for_player(state, p, &yields)
            };
            let mut lent = crate::industry::transfers_from_corridors(&corridors).1;
            capital_supply::add(&mut lent, &home);
            owned = lent;
            &owned
        };
        for (&id, &export) in outgoing {
            let city = &state.cities[&id];
            if export != 0 && city.owner == p {
                let y = economy::city_totals_with_wonders_denials_and_export(
                    state, city, &wonders, &denials, export,
                );
                yields.insert(id, y);
            }
        }
    }
    yields
}

pub fn forecast(state: &GameState, viewer: PlayerId) -> BTreeMap<CityId, i32> {
    net_changes(forecast_flows(state, viewer, None))
}

/// What each of the viewer's cities sends and receives, for its Food breakdown.
pub fn forecast_flows(
    state: &GameState,
    viewer: PlayerId,
    exports: Option<&BTreeMap<CityId, i32>>,
) -> BTreeMap<CityId, Flow> {
    let state = &*crate::deal_start::DealStart::carried(state, viewer);
    forecast_flows_and_legs(state, viewer, exports).0
}

/// What the roads of new Roadworks would do for one empire, worked out only from the land it has
/// explored, so that a forecast never gives away what lies beyond it.
pub(crate) struct RoadForecast {
    known: GameState,
    yields: Harvest,
    visible: crate::bitset::BitSet,
    owner: PlayerId,
    /// What sharing adds now, in tenths of a Food a turn.
    tenths: i32,
}

/// The city with the roads its Roadworks would lay.
pub(crate) struct Roaded<'a> {
    pub state: &'a GameState,
    /// It shares Food with other cities of its empire.
    pub shares: bool,
    /// `BuildingGain::road_food`, for roads and a building that adds `own` Food here.
    pub food: i32,
}

impl RoadForecast {
    pub fn new(state: &GameState, owner: PlayerId) -> Self {
        let mut known = state.clone();
        let mut seen = state.player(owner).explored.clone();
        for city in state.cities_of(owner) {
            if let Some(i) = state.map.index(city.pos) {
                seen.set(i);
            }
        }
        for (i, tile) in known.map.tiles.iter_mut().enumerate() {
            if !seen.get(i) {
                tile.terrain = crate::types::Terrain::Ocean;
                tile.road = 0;
            }
        }
        (known.cities).retain(|_, c| state.map.index(c.pos).is_some_and(|i| seen.get(i)));
        if let Some(d) = &mut known.diplomacy {
            d.food_deals.clear();
        }
        // The harvest is wanted without roads too; it is empty on a map that has none.
        known.map.roaded = true;
        // The plain harvest of a building's gain: nothing from a project, a governor's boost or converted Science.
        // Only an Egyptian city at work differs: its surplus builds, so it has none to share.
        let wonders = economy::map_wonders(&known);
        let denials = economy::denial_sources(&known, owner);
        let harvest = |c: &crate::state::City| {
            let scout = ProductionItem::Unit {
                unit: UnitKind::Scout,
            };
            let item = economy::egypt_nile_builds(c.producing).then_some(scout);
            let squatted = economy::denied_near_from(state, c, &denials);
            let y = economy::city_totals_squatted_with_wonders(
                &known,
                c,
                item,
                None,
                &squatted,
                Some(&wonders),
            );
            (c.id, economy::before_conversion(known.player(owner), y))
        };
        let mut this = Self {
            yields: known.cities_of(owner).map(harvest).collect(),
            visible: crate::visibility::visible_tiles(state, state.team_of(owner)),
            known,
            owner,
            tenths: 0,
        };
        this.tenths = this.pooled(None).1;
        this
    }

    /// Whether `city` pools Food, and what sharing adds across the empire in tenths of a Food a turn.
    /// A network pays out its tenths in turn over ten turns (`Network::prepare`), so this is the average.
    fn pooled(&self, city: Option<CityId>) -> (bool, i32) {
        let (state, owner) = (&self.known, self.owner);
        let sight = roads::CommercialSight::with_visible(state, owner, self.visible.clone());
        let plan = Plan::with_sight(state, &self.yields, Some(owner), &sight);
        let tenth = bonus_percent(state, owner) / 10;
        let mut out = (false, 0);
        for net in plan.networks.values() {
            out.0 |= net.pools() && net.cities.iter().any(|c| Some(c.id) == city);
            out.1 += net.cities.iter().map(|c| c.contribution).sum::<i32>() * tenth;
        }
        out.1 += plan.homes.iter().map(|h| h.joined).sum::<i32>() * tenth;
        out
    }

    /// Runs `read` with the roads that Roadworks in `city` would lay, then takes them up again. `own`:
    /// the Food the building itself adds there.
    pub fn with_roadworks<T>(
        &mut self,
        city: CityId,
        own: i32,
        read: impl FnOnce(Roaded) -> T,
    ) -> T {
        let before: Vec<u8> = self.known.map.tiles.iter().map(|t| t.road).collect();
        roads::extend_from(&mut self.known, city, true);
        let add = |yields: &mut Harvest, food| {
            if let Some(y) = yields.get_mut(&city) {
                y.food += food;
            }
        };
        add(&mut self.yields, own);
        let (shares, tenths) = self.pooled(Some(city));
        add(&mut self.yields, -own);
        let out = read(Roaded {
            state: &self.known,
            shares,
            food: ((tenths - self.tenths) / 10).max(0),
        });
        for (tile, road) in self.known.map.tiles.iter_mut().zip(before) {
            tile.road = road;
        }
        out
    }
}

/// The same, and which of its road networks its Food deals use.
pub(crate) fn forecast_flows_and_legs(
    state: &GameState,
    viewer: PlayerId,
    exports: Option<&BTreeMap<CityId, i32>>,
) -> (BTreeMap<CityId, Flow>, Vec<Leg>) {
    if !state.map.has_roads() && capital_supply::capital(state, viewer).is_none() {
        return Default::default();
    }
    let yields = harvest(state, &BTreeSet::from([viewer]), Some(viewer), exports);
    let (mut flows, legs) = flows_and_legs(state, &yields, Some(viewer));
    flows.retain(|id, _| state.cities[id].owner == viewer);
    (flows, legs)
}

pub fn exportable(state: &GameState, from: PlayerId, to: PlayerId) -> i32 {
    exportable_with_reservations(state, from, to, None, &[])
}

pub fn exportable_visible(
    state: &GameState,
    from: PlayerId,
    to: PlayerId,
    viewer: PlayerId,
) -> i32 {
    exportable_with_reservations(state, from, to, Some(viewer), &[])
}

/// Prepared seller food-export plan reused across all connected buyers in one view snapshot.
pub(crate) struct ExportBatch {
    from: PlayerId,
    base: Plan,
}

impl ExportBatch {
    pub(crate) fn new(
        state: &GameState,
        from: PlayerId,
        viewer: Option<PlayerId>,
        reservations: &[(PlayerId, i32)],
        sight: &roads::CommercialSight,
    ) -> Self {
        let yields = harvest_with_visible(
            state,
            &BTreeSet::from([from]),
            viewer,
            None,
            sight.visible_mask(),
        );
        let mut plan = Plan::with_sight(state, &yields, viewer, sight);
        // Reserve disrupted commitments only on the physical network that
        // could supply them if the route reopened, never on unrelated roads.
        let mut physical = None;
        for (seller, buyer, owed) in std::mem::take(&mut plan.unfilled) {
            if seller == from {
                let labels = physical.get_or_insert_with(|| sight.physical_components(state));
                plan.route(state, sight, from, buyer, owed, Some(&**labels));
            }
        }
        for &(buyer, amount) in reservations {
            // A Peace offer reserves the route that will exist on signing,
            // independently of the diplomatic state with the new buyer.
            let market =
                crate::diplomacy::trade_market(state, state.team_of(from), state.team_of(buyer));
            plan.ship(&market, sight, from, buyer, amount);
        }
        Self { from, base: plan }
    }

    pub(crate) fn exportable_to(
        &self,
        state: &GameState,
        sight: &roads::CommercialSight,
        to: PlayerId,
    ) -> i32 {
        if !state.map.has_roads() || state.at_war(self.from, to) {
            return 0;
        }
        let mut plan = self.base.clone();
        plan.ship(state, sight, self.from, to, i32::MAX)
    }
}

pub fn exportable_with_reservations(
    state: &GameState,
    from: PlayerId,
    to: PlayerId,
    viewer: Option<PlayerId>,
    reservations: &[(PlayerId, i32)],
) -> i32 {
    if !state.map.has_roads() || state.at_war(from, to) || viewer.is_some_and(|v| v != from) {
        return 0;
    }
    let sight = roads::CommercialSight::new(state, viewer);
    exportable_with_reservations_and_sight(state, from, to, viewer, reservations, &sight)
}

pub(crate) fn exportable_with_reservations_and_sight(
    state: &GameState,
    from: PlayerId,
    to: PlayerId,
    viewer: Option<PlayerId>,
    reservations: &[(PlayerId, i32)],
    sight: &roads::CommercialSight,
) -> i32 {
    if !state.map.has_roads() || state.at_war(from, to) || viewer.is_some_and(|v| v != from) {
        return 0;
    }
    ExportBatch::new(state, from, viewer, reservations, sight).exportable_to(state, sight, to)
}

pub fn effective_food_transfers(state: &GameState) -> Vec<Transfer> {
    transfers(state, None, None)
}

pub(crate) fn effective_food_transfers_visible(
    state: &GameState,
    viewer: PlayerId,
) -> Vec<Transfer> {
    transfers(state, Some(viewer), None)
}

pub(crate) fn effective_food_transfers_with_sight(
    state: &GameState,
    viewer: PlayerId,
    sight: &roads::CommercialSight,
) -> Vec<Transfer> {
    transfers(state, Some(viewer), Some(sight))
}

fn transfers(
    state: &GameState,
    viewer: Option<PlayerId>,
    sight: Option<&roads::CommercialSight>,
) -> Vec<Transfer> {
    let Some(d) = state
        .diplomacy
        .as_ref()
        .filter(|d| !d.food_deals.is_empty())
    else {
        return Vec::new();
    };
    let players = match viewer {
        Some(p) => BTreeSet::from([p]),
        None => d.food_deals.iter().flat_map(|f| [f.from, f.to]).collect(),
    };
    let owned_sight;
    let sight = match sight {
        Some(s) => s,
        None => {
            owned_sight = roads::CommercialSight::new(state, viewer);
            &owned_sight
        }
    };
    let yields = harvest_with_visible(state, &players, viewer, None, sight.visible_mask());
    let mut result = Plan::with_sight(state, &yields, viewer, sight).transfers;
    if let Some(p) = viewer {
        result.retain(|&(a, b, _)| a == p || b == p);
    }
    result
}

#[cfg(test)]
#[path = "food_tests.rs"]
mod tests;
