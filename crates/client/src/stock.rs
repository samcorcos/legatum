//! The player's stockpiles after the orders queued this turn: what is still free, and why the next build, purchase,
//! upgrade or Siege can't be paid for. It spends as the engine does (`legatum_core::stockpile`): a build sets its
//! materials aside when it starts and returns them when the city switches, and purchases, upgrades and Siege pay at
//! once. Refusals use the engine's own wording (`stockpile::shortage_text`).

use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, SupplyKind};
use legatum_core::kind_set::KindSet;
use legatum_core::orders::{Order, OrderError};
use legatum_core::stockpile::{self, COST, Stock, StockpileView};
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
    rows: std::borrow::Cow<'v, [StockpileView]>,
    held: Stock,
    /// The treasury left. An order the Gold can't pay for spends no materials either.
    gold: i32,
    /// What each of the viewer's cities is building. Their materials are set aside.
    builds: BTreeMap<CityId, ProductionItem>,
    /// Bought this turn. New works stand at once and take their inputs.
    bought: Vec<ProductionItem>,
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
            rows: std::borrow::Cow::Borrowed(&view.stockpiles),
            held: view.stockpiles.iter().map(|s| (s.kind, s.held)).collect(),
            gold: view.economy.gold,
            builds: own
                .filter_map(|c| Some((c.id, c.detail.as_ref()?.producing?)))
                .collect(),
            bought: Vec::new(),
        }
    }

    pub(crate) fn set_reserve(&mut self, kind: SupplyKind, keep: i32) {
        if let Some(row) = self.rows.to_mut().iter_mut().find(|r| r.kind == kind) {
            row.keep = keep;
        }
    }

    pub fn held(&self, kind: SupplyKind) -> i32 {
        self.held.get(&kind).copied().unwrap_or(0)
    }

    fn kinds(&self, item: ProductionItem) -> Vec<SupplyKind> {
        industry::item_supply_kinds(self.rules, &self.techs, item)
    }

    /// Set aside for builds in progress, outside `except` (a city whose build is replaced).
    pub fn set_aside(&self, kind: SupplyKind, except: Option<CityId>) -> i32 {
        let holding = self
            .builds
            .iter()
            .filter(|&(&city, &item)| Some(city) != except && self.kinds(item).contains(&kind));
        holding.count() as i32 * COST
    }

    /// The builds in progress that have set `kind` aside.
    pub fn builds_holding(&self, kind: SupplyKind) -> Vec<(CityId, ProductionItem)> {
        self.builds
            .iter()
            .filter(|&(_, &item)| self.kinds(item).contains(&kind))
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

    /// How many more things that need `kind` can start now.
    pub fn affordable(&self, kind: SupplyKind) -> i32 {
        (self.free(kind, None) / COST).max(0)
    }

    fn short_kind(&self, kinds: &[SupplyKind], except: Option<CityId>) -> Option<SupplyKind> {
        if self.rows.is_empty() {
            return None;
        }
        let mut kinds = kinds.iter().copied();
        kinds.find(|&kind| self.free(kind, except) < COST)
    }

    fn shortage(&self, kinds: &[SupplyKind], except: Option<CityId>) -> Option<String> {
        let kind = self.short_kind(kinds, except)?;
        let row = self.rows.iter().find(|row| row.kind == kind);
        Some(stockpile::shortage_text(
            kind,
            self.held(kind),
            self.set_aside(kind, except) + self.peace_reserve(kind, except),
            row.map_or(0, |row| row.income.total),
            row.map_or("", |row| &row.hint),
        ))
    }

    /// What works take of the row's material in a turn: those that stand, were bought this turn, or are being built
    /// outside `except`.
    fn claimed(&self, row: &StockpileView, except: Option<CityId>) -> i32 {
        let builds = self.builds.iter();
        let builds = builds.filter(|&(&city, _)| Some(city) != except);
        let new: i32 = builds
            .map(|(_, item)| item)
            .chain(&self.bought)
            .flat_map(|&item| stockpile::works_take(self.rules, &self.techs, item))
            .filter(|&(kind, _)| kind == row.kind)
            .map(|(_, n)| n)
            .sum();
        row.works_take + new
    }

    /// The Haber–Bosch Plants being built outside `except` or bought this turn.
    fn plants(&self, except: Option<CityId>) -> i32 {
        let builds = self.builds.iter();
        let builds = builds.filter(|&(&city, _)| Some(city) != except);
        let items = builds.map(|(_, item)| item).chain(&self.bought);
        items.filter(|&&item| item == industry::PLANT).count() as i32
    }

    /// The first input a new Factory, Munitions Works or Chip Fab would lack (`stockpile::works_inputs`).
    fn short_input(&self, item: ProductionItem, except: Option<CityId>) -> Option<&StockpileView> {
        let inputs = stockpile::works_inputs(self.rules, &self.techs, item);
        let steel = self.rows.iter().find(|row| row.kind == SupplyKind::Steel);
        let steel = steel.map_or(0, |row| row.comes_in);
        let plants = self.plants(except);
        // In the engine's order, so both name the same material.
        self.rows.iter().find(|row| {
            inputs.contains(&row.kind)
                && !stockpile::has_input(
                    self.free(row.kind, except),
                    row.keep,
                    stockpile::comes_in_beside(row.kind, row.comes_in, steel, plants),
                    self.claimed(row, except),
                )
        })
    }

    fn item_blocker(&self, item: ProductionItem, except: Option<CityId>) -> Option<String> {
        self.shortage(&self.kinds(item), except).or_else(|| {
            let row = self.short_input(item, except)?;
            Some(stockpile::input_text(
                row.kind,
                self.free(row.kind, except),
                row.keep,
                self.claimed(row, except),
                &row.hint,
            ))
        })
    }

    fn can_pay(&self, item: ProductionItem, except: Option<CityId>) -> bool {
        self.short_kind(&self.kinds(item), except).is_none()
            && self.short_input(item, except).is_none()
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
        self.shortage(&industry::upgrade_supply_needs(self.rules, from, to), None)
    }

    pub(crate) fn can_upgrade(&self, from: UnitKind, to: UnitKind) -> bool {
        self.short_kind(&industry::upgrade_supply_needs(self.rules, from, to), None)
            .is_none()
    }

    pub fn siege_blocker(&self) -> Option<String> {
        let kind = industry::siege_supply_kind(self.rules)?;
        self.shortage(&[kind], None)
    }

    /// Why Recursive AI can't be researched again for want of Microchips.
    pub(crate) fn microchips_blocker(&self) -> Option<String> {
        self.shortage(&[SupplyKind::Microchips], None)
    }

    pub(crate) fn pay_microchips(&mut self) {
        self.pay(&[SupplyKind::Microchips]);
    }

    /// What `city` builds from now on. The old build's materials are free again.
    pub(crate) fn set_build(&mut self, city: CityId, item: Option<ProductionItem>) {
        match item {
            Some(item) => self.builds.insert(city, item),
            None => self.builds.remove(&city),
        };
    }

    fn pay(&mut self, kinds: &[SupplyKind]) {
        for &kind in kinds {
            let held = self.held.entry(kind).or_default();
            *held = (*held - COST).max(0);
        }
    }

    pub(crate) fn pay_item(&mut self, item: ProductionItem) {
        self.pay(&self.kinds(item));
        self.bought.push(item);
    }

    pub(crate) fn pay_upgrade(&mut self, from: UnitKind, to: UnitKind) {
        self.pay(&industry::upgrade_supply_needs(self.rules, from, to));
    }

    pub(crate) fn pay_siege(&mut self) {
        if let Some(kind) = industry::siege_supply_kind(self.rules) {
            self.pay(&[kind]);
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
        if let Some(kind) = industry::siege_supply_kind(self.rules) {
            *self.held.entry(kind).or_default() += COST;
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
                Order::SetReserve { kind, keep } => self.set_reserve(*kind, *keep),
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

    /// Recursive AI again (`legatum_core::recursive_ai`) takes 10 Microchips from the same stock.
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
            for (chips, refused) in [(20, vec![]), (10, vec![1]), (9, vec![0, 1])] {
                let mut s = s.clone();
                stock(&mut s, 0, &[(SupplyKind::Microchips, chips)]);
                assert_as_the_engine(&s, &orders, &refused, &format!("{orders:?}, {chips}"));
            }
        }
        // The engine refuses a second start because one is under way, and it pays no chips.
        let orders = [again.clone(), again, build];
        for (chips, refused, short) in [(20, vec![1], vec![]), (10, vec![1, 2], vec![2])] {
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
    fn new_works_without_an_input_are_refused_as_the_engine_refuses_them() {
        let (mut s, [a, b], _) = fixture();
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
        s.player_mut(ME).techs.extend(TechId::ALL);
        for city in [a, b] {
            s.cities.get_mut(&city).unwrap().population = 8;
        }
        let item = ProductionItem::Building {
            building: BuildingKind::MunitionsWorks,
        };
        let build = Order::SetProduction { city: a, item };
        for (coal, refused) in [(11, vec![]), (10, vec![0])] {
            stock(
                &mut s,
                0,
                &[(SupplyKind::Niter, 11), (SupplyKind::Coal, coal)],
            );
            let case = format!("{coal} Coal");
            assert_as_the_engine(&s, std::slice::from_ref(&build), &refused, &case);
        }
        // Works started or bought before them this turn have first call on the inputs.
        let second = Order::SetProduction { city: b, item };
        let buy = Order::BuyItem { city: a, item };
        for (niter, refused) in [(12, vec![1]), (13, vec![])] {
            stock(
                &mut s,
                0,
                &[(SupplyKind::Niter, niter), (SupplyKind::Coal, 50)],
            );
            for first in [&build, &buy] {
                let case = format!("{niter} Niter, {first:?} first");
                assert_as_the_engine(&s, &[first.clone(), second.clone()], &refused, &case);
            }
        }
    }

    /// Keeping Steel affects a Factory start in order. Keeping Iron affects only this turn’s output.
    #[test]
    fn a_changed_reserve_never_makes_the_plan_disagree_with_the_engine_about_a_factory() {
        let (mut s, [a, _], _) = fixture();
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
        s.player_mut(ME).techs.extend(TechId::ALL);
        let city = s.cities.get_mut(&a).unwrap();
        city.population = 10;
        legatum_core::economy::install_building(city, BuildingKind::Forge);
        let item = ProductionItem::Building {
            building: BuildingKind::Factory,
        };
        let factory = Order::SetProduction { city: a, item };
        stock(&mut s, 0, &[(SupplyKind::Steel, 50)]);
        let save = Order::SetReserve {
            kind: SupplyKind::Steel,
            keep: 100,
        };
        assert_as_the_engine(&s, &[save.clone(), factory.clone()], &[1], "keep first");
        assert_as_the_engine(&s, &[factory.clone(), save], &[], "start first");
        for before in [10, 20] {
            s.player_mut(ME).reserve = [(SupplyKind::Iron, before)].into();
            for (steel, refused) in [(0, vec![1]), (11, vec![])] {
                stock(
                    &mut s,
                    0,
                    &[(SupplyKind::Iron, 11), (SupplyKind::Steel, steel)],
                );
                let keep = Order::SetReserve {
                    kind: SupplyKind::Iron,
                    keep: 30 - before,
                };
                let case = format!("{steel} Steel, {before} Iron kept before");
                assert_as_the_engine(&s, &[keep, factory.clone()], &refused, &case);
            }
        }
    }

    /// A Haber–Bosch Plant stops its Factory's Steel from the start, and gives it back when given up.
    #[test]
    fn a_plant_started_or_given_up_counts_for_a_new_factory_as_in_the_engine() {
        let (mut s, [a, b], _) = fixture();
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
        s.player_mut(ME).techs.extend(TechId::ALL);
        for (city, works, near) in [
            (a, BuildingKind::Factory, hex(2, 2).neighbors()[0]),
            (b, BuildingKind::Forge, hex(7, 4).neighbors()[0]),
        ] {
            let c = s.cities.get_mut(&city).unwrap();
            c.population = 20;
            legatum_core::economy::install_building(c, works);
            let tile = s.map.get_mut(near).unwrap();
            tile.resource = Some(legatum_core::resources::Resource::Iron);
            tile.owner = Some(ME);
            tile.city = Some(city);
        }
        stock(&mut s, 0, &[]);
        let steel = |s: &GameState| {
            let rows = stockpile::views(s, ME);
            let row = rows.iter().find(|r| r.kind == SupplyKind::Steel).unwrap();
            (row.comes_in, row.works_take)
        };
        assert_eq!(steel(&s), (2, 1));
        let build = |city, item| Order::SetProduction { city, item };
        let factory = build(
            b,
            ProductionItem::Building {
                building: BuildingKind::Factory,
            },
        );
        assert_as_the_engine(&s, std::slice::from_ref(&factory), &[], "no Plant");
        let plant = build(a, industry::PLANT);
        assert_as_the_engine(&s, &[plant, factory.clone()], &[1], "a Plant first");
        s.cities.get_mut(&a).unwrap().producing = Some(industry::PLANT);
        assert_eq!(steel(&s), (2, 1));
        assert_as_the_engine(&s, std::slice::from_ref(&factory), &[0], "a Plant going");
        let settler = build(
            a,
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        );
        let late = [factory.clone(), settler.clone()];
        assert_as_the_engine(&s, &late, &[0], "given up after");
        assert_as_the_engine(&s, &[settler, factory], &[], "given up first");
    }

    /// Machines are made of the Steel a Haber–Bosch Plant stops, so a new Chip Fab can't count on them.
    #[test]
    fn a_plant_started_or_bought_counts_for_a_new_chip_fab_as_in_the_engine() {
        let (mut s, [a, b], _) = fixture();
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
        s.player_mut(ME).techs.extend(TechId::ALL);
        let around = hex(2, 2).neighbors();
        for (tile, resource) in [
            (around[0], legatum_core::resources::Resource::Iron),
            (around[1], legatum_core::resources::Resource::Oil),
        ] {
            let tile = s.map.get_mut(tile).unwrap();
            tile.resource = Some(resource);
            tile.owner = Some(ME);
            tile.city = Some(a);
        }
        for city in [a, b] {
            s.cities.get_mut(&city).unwrap().population = 20;
        }
        legatum_core::economy::install_building(
            s.cities.get_mut(&a).unwrap(),
            BuildingKind::Factory,
        );
        let build = |city, item| Order::SetProduction { city, item };
        let fab = build(
            b,
            ProductionItem::Building {
                building: BuildingKind::ChipFab,
            },
        );
        let plant = build(a, industry::PLANT);
        let bought = Order::BuyItem {
            city: a,
            item: industry::PLANT,
        };
        stock(&mut s, 0, &[(SupplyKind::Silicon, 50)]);
        let machines = |s: &GameState| {
            let rows = stockpile::views(s, ME);
            let row = rows.iter().find(|r| r.kind == SupplyKind::Machines);
            row.unwrap().comes_in
        };
        assert_eq!(machines(&s), 1);
        assert_as_the_engine(&s, std::slice::from_ref(&fab), &[], "no Plant");
        let first = [plant.clone(), fab.clone()];
        assert_as_the_engine(&s, &first, &[1], "a Plant first");
        assert_as_the_engine(&s, &[bought, fab.clone()], &[1], "a Plant bought first");
        assert_as_the_engine(&s, &[fab.clone(), plant], &[], "a Plant after");
        s.cities.get_mut(&a).unwrap().producing = Some(industry::PLANT);
        assert_eq!(machines(&s), 1);
        assert_as_the_engine(&s, std::slice::from_ref(&fab), &[0], "a Plant going");
        let settler = build(
            a,
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        );
        assert_as_the_engine(&s, &[settler, fab.clone()], &[], "given up first");
        // Machines in stock are enough, whatever the Plant stops.
        stock(
            &mut s,
            0,
            &[(SupplyKind::Silicon, 50), (SupplyKind::Machines, 11)],
        );
        assert_as_the_engine(&s, &[fab], &[], "Machines in stock");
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
        let kind = industry::upgrade_supply_needs(view.rule_experiments, own.kind, to)[0];
        let orders = [
            Order::UpgradeAircraft { plane, to: None },
            Order::BuyItem {
                city: a,
                item: ProductionItem::Unit { unit: to },
            },
        ];
        for (held, refused) in [(20, vec![]), (10, vec![0])] {
            let mut s = s.clone();
            stock(&mut s, 0, &[(kind, held)]);
            assert_as_the_engine(&s, &orders, &refused, &format!("{held} {}", kind.name()));
        }
    }
}
