//! The player's stockpiles after the orders queued this turn: what is still free, and why the next build, purchase,
//! upgrade or Siege can't be paid for. It spends as the engine does (`legatum_core::stockpile`): a build sets its
//! materials aside when it starts and returns them when the city switches, and purchases, upgrades and Siege pay at
//! once. Refusals use the engine's own wording (`stockpile::shortage_text`).

use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, Cost, SupplyKind};
use legatum_core::kind_set::KindSet;
use legatum_core::orders::{Order, OrderError};
use legatum_core::stockpile::{self, Stock, StockpileView, amount_of};
use legatum_core::types::{BuildingKind, ProductionItem};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Faction, TechId, UnitId, UnitKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub struct PlannedStock<'v> {
    rules: RuleExperiments,
    techs: KindSet<TechId>,
    /// The viewer's stockpiles as the turn began: their income and hint word the refusals. Empty in a view built
    /// without them, where nothing is refused.
    rows: &'v [StockpileView],
    held: Stock,
    /// The treasury left. An order the Gold can't pay for spends no materials either.
    gold: i32,
    /// What each of the viewer's cities is building. Their materials are set aside.
    builds: BTreeMap<CityId, ProductionItem>,
}

/// An order the stockpiles can't pay for (one the Gold can't pay for is not listed): its place in the list, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortage {
    pub index: usize,
    pub reason: String,
}

impl<'v> PlannedStock<'v> {
    pub fn from_view(view: &'v PlayerView) -> Self {
        let own = view.cities.iter().filter(|c| c.owner == view.me);
        Self {
            rules: view.rule_experiments,
            techs: view.research.known.iter().copied().collect(),
            rows: &view.stockpiles,
            held: view.stockpiles.iter().map(|s| (s.kind, s.held)).collect(),
            gold: view.economy.gold,
            builds: own
                .filter_map(|c| Some((c.id, c.detail.as_ref()?.producing?)))
                .collect(),
        }
    }

    pub fn held(&self, kind: SupplyKind) -> i32 {
        self.held.get(&kind).copied().unwrap_or(0)
    }

    fn costs(&self, item: ProductionItem) -> Vec<Cost> {
        industry::item_costs(self.rules, &self.techs, item)
    }

    /// Set aside for builds in progress, outside `except` (a city whose build is replaced).
    pub fn set_aside(&self, kind: SupplyKind, except: Option<CityId>) -> i32 {
        let builds = self.builds.iter();
        builds
            .filter(|&(&city, _)| Some(city) != except)
            .map(|(_, &item)| amount_of(&self.costs(item), kind))
            .sum()
    }

    /// The builds in progress that have set `kind` aside.
    pub fn builds_holding(&self, kind: SupplyKind) -> Vec<(CityId, ProductionItem)> {
        self.builds
            .iter()
            .filter(|&(_, &item)| amount_of(&self.costs(item), kind) > 0)
            .map(|(&city, &item)| (city, item))
            .collect()
    }

    /// What a Peace takes from stock this turn, out of what builds in progress leave.
    pub fn peace_reserve(&self, kind: SupplyKind, except: Option<CityId>) -> i32 {
        let row = self.rows.iter().find(|row| row.kind == kind);
        let due = row.map_or(0, |row| row.peace_reserve);
        stockpile::taken_from(due, self.held(kind) - self.set_aside(kind, except))
    }

    pub fn free(&self, kind: SupplyKind, except: Option<CityId>) -> i32 {
        self.held(kind) - self.set_aside(kind, except) - self.peace_reserve(kind, except)
    }

    fn short(&self, costs: &[Cost], except: Option<CityId>) -> Option<Cost> {
        if self.rows.is_empty() {
            return None;
        }
        let mut costs = costs.iter().copied();
        costs.find(|cost| self.free(cost.kind, except) < cost.amount)
    }

    fn shortage(&self, costs: &[Cost], except: Option<CityId>) -> Option<String> {
        let cost = self.short(costs, except)?;
        let row = self.rows.iter().find(|row| row.kind == cost.kind);
        Some(stockpile::shortage_text(
            cost,
            self.held(cost.kind),
            self.set_aside(cost.kind, except) + self.peace_reserve(cost.kind, except),
            row.map_or(0, |row| row.income.total),
            row.map_or("", |row| &row.hint),
        ))
    }

    fn item_blocker(&self, item: ProductionItem, except: Option<CityId>) -> Option<String> {
        self.shortage(&self.costs(item), except)
    }

    fn can_pay(&self, item: ProductionItem, except: Option<CityId>) -> bool {
        self.short(&self.costs(item), except).is_none()
    }

    /// Why `city` can't start `item`. The build it replaces gives its own materials back.
    pub fn start_blocker(&self, city: CityId, item: ProductionItem) -> Option<String> {
        self.item_blocker(item, Some(city))
    }

    pub(crate) fn can_start(&self, city: CityId, item: ProductionItem) -> bool {
        self.can_pay(item, Some(city))
    }

    fn bought_build(&self, city: CityId, item: ProductionItem) -> Option<CityId> {
        stockpile::bought_build(city, self.builds.get(&city).copied(), item)
    }

    /// Why `city` can't buy `item`. Buying the building in progress uses what it set aside.
    pub fn buy_blocker(&self, city: CityId, item: ProductionItem) -> Option<String> {
        self.item_blocker(item, self.bought_build(city, item))
    }

    pub(crate) fn can_buy(&self, city: CityId, item: ProductionItem) -> bool {
        self.can_pay(item, self.bought_build(city, item))
    }

    pub fn upgrade_blocker(&self, from: UnitKind, to: UnitKind) -> Option<String> {
        self.shortage(&industry::upgrade_costs(self.rules, from, to), None)
    }

    pub(crate) fn can_upgrade(&self, from: UnitKind, to: UnitKind) -> bool {
        self.short(&industry::upgrade_costs(self.rules, from, to), None)
            .is_none()
    }

    pub fn siege_blocker(&self) -> Option<String> {
        let cost = industry::siege_cost(self.rules)?;
        self.shortage(&[cost], None)
    }

    /// Why Recursive AI can't be researched again for want of Microchips.
    pub(crate) fn microchips_blocker(&self) -> Option<String> {
        self.shortage(&[legatum_core::recursive_ai::COST], None)
    }

    pub(crate) fn pay_microchips(&mut self) {
        self.pay(&[legatum_core::recursive_ai::COST]);
    }

    /// What `city` builds from now on. The old build's materials are free again.
    pub(crate) fn set_build(&mut self, city: CityId, item: Option<ProductionItem>) {
        match item {
            Some(item) => self.builds.insert(city, item),
            None => self.builds.remove(&city),
        };
    }

    fn pay(&mut self, costs: &[Cost]) {
        for cost in costs {
            let held = self.held.entry(cost.kind).or_default();
            *held = (*held - cost.amount).max(0);
        }
    }

    pub(crate) fn pay_item(&mut self, item: ProductionItem) {
        self.pay(&self.costs(item));
    }

    pub(crate) fn pay_upgrade(&mut self, from: UnitKind, to: UnitKind) {
        self.pay(&industry::upgrade_costs(self.rules, from, to));
    }

    pub(crate) fn pay_siege(&mut self) {
        if let Some(cost) = industry::siege_cost(self.rules) {
            self.pay(&[cost]);
        }
    }

    /// Pay `price` Gold if the treasury has it.
    fn pay_gold(&mut self, price: i32) -> bool {
        let paid = price <= self.gold;
        if paid {
            self.gold -= price;
        }
        paid
    }

    fn return_siege(&mut self) {
        if let Some(cost) = industry::siege_cost(self.rules) {
            *self.held.entry(cost.kind).or_default() += cost.amount;
        }
    }

    /// A free technology can waive what a building needs (Fusion Power).
    pub(crate) fn learn(&mut self, tech: TechId) {
        self.techs.insert(tech);
    }

    /// The stockpiles after `orders`, and the orders they can't pay for. `errors` are the engine's refusals, which
    /// spend nothing; without them, a want of Gold or materials stops an order here. The order of payment is the
    /// engine's: units, then cities, then aircraft by id.
    pub fn after(
        view: &'v PlayerView,
        orders: &[Order],
        errors: &[OrderError],
    ) -> (Self, Vec<Shortage>) {
        let mut stock = Self::from_view(view);
        let mut short = Vec::new();
        if orders.is_empty() || stock.rows.is_empty() {
            return (stock, short);
        }
        let refused: BTreeSet<usize> = errors.iter().map(|e| e.index).collect();
        stock.pay_units(view, orders, &refused, &mut short);
        stock.pay_cities(view, orders, &refused, &mut short);
        stock.pay_aircraft(view, orders, &refused, &mut short);
        short.sort_by_key(|s| s.index);
        (stock, short)
    }

    fn pay_units(
        &mut self,
        view: &PlayerView,
        orders: &[Order],
        refused: &BTreeSet<usize>,
        short: &mut Vec<Shortage>,
    ) {
        let faction = view.faction_of(view.me);
        let mut acted: BTreeSet<UnitId> = BTreeSet::new();
        for (index, order) in orders.iter().enumerate() {
            let Some(id) = crate::plan::unit_action(order) else {
                continue;
            };
            // One order a unit: the first one counts, even when it is refused.
            if !acted.insert(id) || refused.contains(&index) {
                continue;
            }
            let Some(u) = view.units.iter().find(|u| u.id == id && u.owner == view.me) else {
                continue;
            };
            match order {
                Order::UpgradeUnit { .. } => match self.upgrade_target(faction, u.kind) {
                    Some(Ok((to, price))) => {
                        if self.pay_gold(price) {
                            self.pay_upgrade(u.kind, to);
                        }
                    }
                    Some(Err(reason)) => short.push(Shortage { index, reason }),
                    None => {}
                },
                Order::UpgradeSiege { .. } => match self.siege_blocker() {
                    Some(reason) => short.push(Shortage { index, reason }),
                    None => {
                        if self.pay_gold(u.siege_offer.as_ref().map_or(0, |o| o.price.total)) {
                            self.pay_siege();
                        }
                    }
                },
                Order::RemoveSiege { .. } if u.siege => self.return_siege(),
                _ => {}
            }
        }
    }

    /// The form a unit upgrades to with the materials left and its Gold price, or why not. As in the
    /// engine (`rules::units::check_upgrade`), the refusal is about the next form up.
    fn upgrade_target(
        &self,
        faction: Faction,
        from: UnitKind,
    ) -> Option<Result<(UnitKind, i32), String>> {
        use legatum_core::rules::units::{supplied_upgrade_plan_for, upgrade_plan_for};
        let (to, _, price) =
            supplied_upgrade_plan_for(faction, self.rules, &self.techs, from, |to| {
                self.can_upgrade(from, to)
            })?;
        if self.can_upgrade(from, to) {
            return Some(Ok((to, price.total)));
        }
        let (_, steps, _) = upgrade_plan_for(faction, self.rules, &self.techs, from, None)?;
        let next = steps.first().copied().unwrap_or(to);
        let reason = self
            .upgrade_blocker(from, next)
            .or_else(|| self.upgrade_blocker(from, to))?;
        Some(Err(reason))
    }

    fn pay_cities(
        &mut self,
        view: &PlayerView,
        orders: &[Order],
        refused: &BTreeSet<usize>,
        short: &mut Vec<Shortage>,
    ) {
        let mut queues: BTreeMap<CityId, Vec<ProductionItem>> = view
            .cities
            .iter()
            .filter(|c| c.owner == view.me)
            .filter_map(|c| Some((c.id, c.detail.as_ref()?.production_queue.clone())))
            .collect();
        let mut bought: BTreeSet<CityId> = BTreeSet::new();
        // Recursive AI is paid for once: another start is refused, chips or not.
        let mut repeating = (view.research.again.as_ref()).is_some_and(|again| again.under_way);
        for (index, order) in orders.iter().enumerate() {
            if refused.contains(&index) {
                continue;
            }
            match order {
                Order::MarketBuy { kind, amount } => {
                    let price = crate::market::purchase_price(view, *kind, *amount);
                    self.pay_gold(price.unwrap_or(0));
                }
                Order::SetResearch {
                    tech: TechId::RecursiveAi,
                } if view.research.again.is_some() && !repeating => match self.microchips_blocker()
                {
                    Some(reason) => short.push(Shortage { index, reason }),
                    None => {
                        self.pay_microchips();
                        repeating = true;
                    }
                },
                Order::SetProduction { city, item } if queues.contains_key(city) => {
                    if self.start(*city, Some(*item), index, short) {
                        queues.insert(*city, Vec::new());
                    }
                }
                Order::SetProductionQueue { city, queue } if queues.contains_key(city) => {
                    if self.start(*city, queue.first().copied(), index, short) {
                        queues.insert(*city, queue.iter().skip(1).copied().collect());
                    }
                }
                Order::BuyItem { city, item }
                    if queues.contains_key(city) && !bought.contains(city) =>
                {
                    if let Some(reason) = self.buy_blocker(*city, *item) {
                        short.push(Shortage { index, reason });
                        continue;
                    }
                    let price = crate::purchase::buy_price(view, orders, *city, *item);
                    if !self.pay_gold(price.unwrap_or(0)) {
                        continue;
                    }
                    bought.insert(*city);
                    let finishes = self.bought_build(*city, *item).is_some();
                    self.pay_item(*item);
                    let queue = queues.get_mut(city).expect("an own city");
                    if !matches!(item, ProductionItem::Unit { .. }) {
                        drop_bought(queue, *item, finishes);
                    }
                    if finishes {
                        self.set_build(*city, None);
                        if let Some(at) = queue.iter().position(|&q| self.can_start(*city, q)) {
                            self.set_build(*city, Some(queue.remove(at)));
                        }
                    }
                }
                Order::BuyTile { city, tile } => {
                    let detail = view.cities.iter().find(|c| c.id == *city);
                    let price = detail
                        .and_then(|c| c.detail.as_ref())
                        .and_then(|d| d.buyable_tiles.iter().find(|b| b.tile == *tile))
                        .map_or(0, |b| b.price);
                    self.pay_gold(price);
                }
                _ => {}
            }
        }
    }

    /// Point `city` at `next`, unless its materials are short.
    fn start(
        &mut self,
        city: CityId,
        next: Option<ProductionItem>,
        index: usize,
        short: &mut Vec<Shortage>,
    ) -> bool {
        if self.builds.get(&city).copied() == next {
            return true;
        }
        if let Some(reason) = next.and_then(|item| self.start_blocker(city, item)) {
            short.push(Shortage { index, reason });
            return false;
        }
        self.set_build(city, next);
        true
    }

    fn pay_aircraft(
        &mut self,
        view: &PlayerView,
        orders: &[Order],
        refused: &BTreeSet<usize>,
        short: &mut Vec<Shortage>,
    ) {
        let mut acted: BTreeSet<UnitId> = BTreeSet::new();
        let mut upgrades: BTreeMap<UnitId, (usize, Option<UnitKind>)> = BTreeMap::new();
        for (index, order) in orders.iter().enumerate() {
            let plane = match *order {
                Order::DisbandUnit { unit } => unit,
                Order::AirStrike { plane, .. }
                | Order::Rebase { plane, .. }
                | Order::AirHeal { plane }
                | Order::AirRecon { plane, .. }
                | Order::UpgradeAircraft { plane, .. } => plane,
                _ => continue,
            };
            if acted.insert(plane)
                && !refused.contains(&index)
                && let Order::UpgradeAircraft { to, .. } = *order
            {
                upgrades.insert(plane, (index, to));
            }
        }
        for (plane, (index, via)) in upgrades {
            let Some(a) = view
                .aircraft
                .iter()
                .find(|a| a.id == plane && a.owner == view.me)
            else {
                continue;
            };
            let option = a
                .upgrade_options
                .iter()
                .find(|o| via.is_none_or(|v| v == o.via));
            let Some((to, price)) = option.map(|o| (o.to, o.cost)) else {
                continue;
            };
            match self.upgrade_blocker(a.kind, to) {
                Some(reason) => short.push(Shortage { index, reason }),
                None => {
                    if self.pay_gold(price) {
                        self.pay_upgrade(a.kind, to);
                    }
                }
            }
        }
    }
}

/// A bought building leaves the queue. A Walls upgrade can be queued several times, and each purchase is one of them.
pub(crate) fn drop_bought(queue: &mut Vec<ProductionItem>, item: ProductionItem, active: bool) {
    let walls = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    if item != walls {
        queue.retain(|q| *q != item);
    } else if !active && let Some(first) = queue.iter().position(|q| *q == item) {
        queue.remove(first);
    }
}

/// The first clause of a refusal, for a short row: "Needs 10 Iron".
pub fn short_reason(why: &str) -> &str {
    why.split([':', '.']).next().unwrap_or(why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{city, game_with, hex, stock, unit, view_of};
    use legatum_core::diplomacy::RelationState;
    use legatum_core::{GameState, PlayerId};

    const ME: PlayerId = PlayerId(0);

    /// Two cities and two Spearmen beside the first, with every technology of the first eras.
    fn fixture() -> (GameState, [CityId; 2], [UnitId; 2]) {
        let mut s = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        let a = city(&mut s, 0, hex(2, 2));
        let b = city(&mut s, 0, hex(7, 4));
        city(&mut s, 1, hex(10, 8));
        s.player_mut(ME).gold = 100_000;
        s.player_mut(ME)
            .techs
            .extend([TechId::Mathematics, TechId::IronWorking]);
        let near = hex(2, 2).neighbors();
        let units = [1, 2].map(|i| unit(&mut s, 0, UnitKind::Spearman, near[i]));
        (s, [a, b], units)
    }

    /// The planned stock refuses the same orders as the engine, for the reasons the engine gives.
    fn assert_as_the_engine(s: &GameState, orders: &[Order], refused: &[usize], case: &str) {
        let engine = legatum_core::rules::validate_orders(s, ME, orders);
        let at: Vec<usize> = engine.iter().map(|e| e.index).collect();
        assert_eq!(at, refused, "{case}: {engine:?}");
        let view = view_of(s.clone(), 0);
        let (_, short) = PlannedStock::after(&view, orders, &[]);
        let at: Vec<usize> = short.iter().map(|s| s.index).collect();
        assert_eq!(at, refused, "{case}: {short:?}");
        for (planned, engine) in short.iter().zip(&engine) {
            let reason = planned.reason.replacen("Needs", "needs", 1);
            let said = engine.message.replacen("Needs", "needs", 1);
            assert!(said.contains(&reason), "{case}: {reason} / {said}");
        }
    }

    #[test]
    fn two_orders_that_exceed_the_stock_together_are_refused_as_the_engine_refuses_them() {
        let (state, [a, b], [u, v]) = fixture();
        let item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let build = |city| Order::SetProduction { city, item };
        let queue = |city| Order::SetProductionQueue {
            city,
            queue: vec![item],
        };
        let buy = |city| Order::BuyItem { city, item };
        let upgrade = |unit| Order::UpgradeUnit { unit };
        let siege = |unit| Order::UpgradeSiege { unit };
        for (case, first, second) in [
            ("two builds", build(a), build(b)),
            ("a build and a queue", build(a), queue(b)),
            ("a build and a purchase", build(a), buy(b)),
            ("two purchases", buy(a), buy(b)),
            ("two upgrades", upgrade(u), upgrade(v)),
            ("two Siege", siege(u), siege(v)),
            ("Siege and a build", siege(u), build(a)),
            ("an upgrade and a purchase", upgrade(u), buy(a)),
        ] {
            let orders = [first, second];
            for (iron, refused) in [(20, vec![]), (19, vec![1]), (9, vec![0, 1])] {
                let mut s = state.clone();
                stock(&mut s, 0, &[(SupplyKind::Iron, iron)]);
                assert_as_the_engine(&s, &orders, &refused, &format!("{case}, {iron} Iron"));
            }
        }
        // Units pay before cities, whatever the order of the list.
        let mut s = state;
        stock(&mut s, 0, &[(SupplyKind::Iron, 10)]);
        assert_as_the_engine(
            &s,
            &[build(a), siege(u)],
            &[0],
            "a build listed before Siege",
        );
    }

    /// Recursive AI again (`legatum_core::recursive_ai`) takes Microchips from the same stock.
    #[test]
    fn a_step_of_recursive_ai_and_a_weapon_share_the_microchips() {
        let (mut s, [a, _], _) = fixture();
        s.setup.rule_experiments.industry = true;
        s.player_mut(ME).techs.extend(TechId::ALL);
        s.cities.get_mut(&a).unwrap().buildings = [BuildingKind::Factory].into();
        let again = Order::SetResearch {
            tech: TechId::RecursiveAi,
        };
        let build = Order::SetProduction {
            city: a,
            item: ProductionItem::Unit {
                unit: UnitKind::CombatDrone,
            },
        };
        for orders in [
            [again.clone(), build.clone()],
            [build.clone(), again.clone()],
        ] {
            for (chips, refused) in [(60, vec![]), (30, vec![1]), (29, vec![0, 1])] {
                let mut s = s.clone();
                stock(&mut s, 0, &[(SupplyKind::Microchips, chips)]);
                assert_as_the_engine(&s, &orders, &refused, &format!("{orders:?}, {chips}"));
            }
        }
        // The engine refuses a second start because one is under way, and it pays no chips.
        let orders = [again.clone(), again, build];
        for (chips, refused, short) in [(60, vec![1], vec![]), (30, vec![1, 2], vec![2])] {
            stock(&mut s, 0, &[(SupplyKind::Microchips, chips)]);
            let engine = legatum_core::rules::validate_orders(&s, ME, &orders);
            assert_eq!(engine.iter().map(|e| e.index).collect::<Vec<_>>(), refused);
            assert!(engine[0].message.contains("already researching"));
            let (_, planned) = PlannedStock::after(&view_of(s.clone(), 0), &orders, &[]);
            assert_eq!(planned.iter().map(|s| s.index).collect::<Vec<_>>(), short);
        }
    }

    /// With enough for the first order only, the second is refused and spends no materials.
    #[test]
    fn an_order_the_gold_cannot_pay_for_spends_no_materials() {
        let (mut s, [a, b], [u, v]) = fixture();
        stock(&mut s, 0, &[(SupplyKind::Iron, 50)]);
        // Only an explored tile can be bought.
        legatum_core::visibility::reveal_all_to_team(&mut s, ME);
        let tile = view_of(s.clone(), 0)
            .cities
            .iter()
            .find(|c| c.id == a)
            .and_then(|c| c.detail.as_ref())
            .expect("an own city")
            .buyable_tiles[0]
            .tile;
        let item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let buy = |city| Order::BuyItem { city, item };
        let upgrade = |unit| Order::UpgradeUnit { unit };
        for (case, orders, held) in [
            ("two upgrades", [upgrade(u), upgrade(v)], 40),
            ("two purchases", [buy(a), buy(b)], 40),
            ("an upgrade and a purchase", [upgrade(u), buy(a)], 40),
            (
                "a tile and a purchase",
                [Order::BuyTile { city: a, tile }, buy(b)],
                50,
            ),
        ] {
            let left = |s: &GameState| {
                let view = view_of(s.clone(), 0);
                let (after, short) = PlannedStock::after(&view, &orders, &[]);
                assert_eq!(short, [], "{case}");
                (after.gold, after.held(SupplyKind::Iron))
            };
            let both = 100_000 - left(&s).0;
            for (gold, refused, held) in [(both, vec![], held - 10), (both - 1, vec![1], held)] {
                let mut s = s.clone();
                s.player_mut(ME).gold = gold;
                let engine = legatum_core::rules::validate_orders(&s, ME, &orders);
                let at: Vec<usize> = engine.iter().map(|e| e.index).collect();
                assert_eq!(at, refused, "{case}, {gold} Gold: {engine:?}");
                assert_eq!(left(&s).1, held, "{case}, {gold} Gold");
            }
        }
    }

    #[test]
    fn new_works_without_their_materials_are_refused_as_the_engine_refuses_them() {
        let (mut s, [a, b], _) = fixture();
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
        s.player_mut(ME).techs.extend(TechId::ALL);
        for city in [a, b] {
            let c = s.cities.get_mut(&city).unwrap();
            c.population = 8;
            legatum_core::economy::install_building(c, BuildingKind::Forge);
        }
        let item = ProductionItem::Building {
            building: BuildingKind::Factory,
        };
        let build = Order::SetProduction { city: a, item };
        for (coal, refused) in [(50, vec![]), (49, vec![0])] {
            stock(
                &mut s,
                0,
                &[(SupplyKind::Steel, 50), (SupplyKind::Coal, coal)],
            );
            let case = format!("{coal} Coal");
            assert_as_the_engine(&s, std::slice::from_ref(&build), &refused, &case);
        }
        // Works started or bought before them this turn have first call on the materials.
        let second = Order::SetProduction { city: b, item };
        let buy = Order::BuyItem { city: a, item };
        for (steel, refused) in [(99, vec![1]), (100, vec![])] {
            stock(
                &mut s,
                0,
                &[(SupplyKind::Steel, steel), (SupplyKind::Coal, 100)],
            );
            for first in [&build, &buy] {
                let case = format!("{steel} Steel, {first:?} first");
                assert_as_the_engine(&s, &[first.clone(), second.clone()], &refused, &case);
            }
        }
    }

    #[test]
    fn a_switched_build_and_removed_siege_return_their_materials() {
        let (mut s, [a, b], [u, v]) = fixture();
        let phalangite = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let build = |city, item| Order::SetProduction { city, item };
        stock(&mut s, 0, &[(SupplyKind::Iron, 10)]);
        s.cities.get_mut(&a).unwrap().producing = Some(phalangite);
        let switch = [build(a, settler), build(b, phalangite)];
        assert_as_the_engine(&s, &switch, &[], "switched first");
        let late = [build(b, phalangite), build(a, settler)];
        assert_as_the_engine(&s, &late, &[0], "switched too late");

        s.cities.get_mut(&a).unwrap().producing = None;
        s.units.get_mut(&u).unwrap().siege = true;
        s.player_mut(ME).stock.clear();
        for (case, first) in [
            ("removed Siege", Order::RemoveSiege { unit: u }),
            ("a disbanded unit", Order::DisbandUnit { unit: u }),
        ] {
            let orders = [first, Order::UpgradeSiege { unit: v }];
            let refused: &[usize] = if case == "removed Siege" { &[] } else { &[1] };
            assert_as_the_engine(&s, &orders, refused, case);
        }
    }

    #[test]
    fn buying_the_building_in_progress_uses_what_it_set_aside() {
        let (mut s, [a, b], _) = fixture();
        s.cities.get_mut(&a).unwrap().population = 10;
        s.cities.get_mut(&b).unwrap().population = 10;
        s.player_mut(ME).techs.extend(TechId::ALL);
        legatum_core::economy::install_building(
            s.cities.get_mut(&a).unwrap(),
            BuildingKind::Workshop,
        );
        let forge = ProductionItem::Building {
            building: BuildingKind::Forge,
        };
        s.cities.get_mut(&a).unwrap().producing = Some(forge);
        stock(&mut s, 0, &[(SupplyKind::Iron, 10)]);
        let orders = [Order::BuyItem {
            city: a,
            item: forge,
        }];
        assert_as_the_engine(&s, &orders, &[], "the building in progress");
        let view = view_of(s.clone(), 0);
        let (after, _) = PlannedStock::after(&view, &orders, &[]);
        assert_eq!(after.held(SupplyKind::Iron), 0);
        assert_eq!(after.free(SupplyKind::Iron, None), 0);
    }

    /// Aircraft pay last, whatever the order of the list.
    #[test]
    fn an_aircraft_upgrade_pays_after_the_cities() {
        let (mut s, [a, _], _) = fixture();
        s.player_mut(ME).techs.extend(TechId::ALL);
        legatum_core::rules::air::base_new(&mut s, a, UnitKind::JetFighter);
        let view = view_of(s.clone(), 0);
        let own = &view.aircraft[0];
        let plane = own.id;
        let to = own.upgrade_options[0].to;
        let Cost { kind, amount } = industry::upgrade_costs(view.rule_experiments, own.kind, to)[0];
        let orders = [
            Order::UpgradeAircraft { plane, to: None },
            Order::BuyItem {
                city: a,
                item: ProductionItem::Unit { unit: to },
            },
        ];
        for (held, refused) in [(2 * amount, vec![]), (amount, vec![0])] {
            let mut s = s.clone();
            stock(&mut s, 0, &[(kind, held)]);
            assert_as_the_engine(&s, &orders, &refused, &format!("{held} {}", kind.name()));
        }
    }
}
