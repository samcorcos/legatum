//! Materials: every brain sees only production it can pay for, and its final order list never
//! spends more of a material than the empire has free. This is a rules requirement, not tuning:
//! a start, purchase or upgrade without the materials is an invalid order.

use legatum_core::diplomacy::{PeaceProposal, ResourceTerm};
use legatum_core::industry::{Cost, SMALL_COST};
use legatum_core::kind_set::KindSet;
use legatum_core::stockpile::{amount_of, bought_build, turns_to};
use legatum_core::view::ProductionOption;
use legatum_core::{Order, PlayerView, ProductionItem, SupplyKind, TechId, industry};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Turns of income a plan counts on: about what a city needs to train a unit. A use the income
/// covers by then does not have to be saved for.
pub(crate) const PLAN_TURNS: i32 = 10;

/// What the view's owner pays for `item`.
pub(crate) fn item_needs(view: &PlayerView, item: ProductionItem) -> Vec<Cost> {
    industry::item_costs(
        view.rule_experiments,
        view.faction_of(view.me),
        &techs_for(view, item),
        item,
    )
}

pub(crate) fn needs_kind(view: &PlayerView, item: ProductionItem, kind: SupplyKind) -> bool {
    amount_of(&item_needs(view, item), kind) > 0
}

/// Whether `item` starts whatever the stock.
pub(crate) fn starts_freely(view: &PlayerView, item: ProductionItem) -> bool {
    item_needs(view, item).is_empty()
}

/// About what the next thing that needs `kind` costs, for judging a stock without an item in mind
/// (`industry::item_costs` has the real numbers).
fn typical_cost(industry: bool, kind: SupplyKind) -> i32 {
    use SupplyKind as S;
    match kind {
        _ if !industry => SMALL_COST,
        // The works.
        S::Iron | S::Niter | S::Coal | S::Silicon => 50,
        S::Oil | S::Steel => SMALL_COST,
        S::Munitions => 20,
        S::Machines | S::Microchips => 30,
    }
}

/// The known technologies, which only change what a building needs.
fn techs_for(view: &PlayerView, item: ProductionItem) -> KindSet<TechId> {
    match item {
        ProductionItem::Building { .. } => view.research.known.iter().copied().collect(),
        _ => KindSet::new(),
    }
}

/// The view with production options that have no materials (blocked by core) removed from own
/// cities, so no brain chooses a Pikeman it has no Iron for, and with no price on what a
/// province's governor builds. Borrowed unchanged when neither applies.
pub(crate) fn affordable(view: &PlayerView) -> Cow<'_, PlayerView> {
    let unsupplied = |o: &ProductionOption| o.resource_blocker.is_some();
    let details = || view.cities.iter().filter_map(|c| c.detail.as_ref());
    if !details().any(|d| d.province.is_some() || d.options.iter().any(unsupplied)) {
        return Cow::Borrowed(view);
    }
    let mut owned = view.clone();
    for i in 0..owned.cities.len() {
        if let Some(d) = owned.cities[i].detail.as_mut() {
            d.options.retain(|o| !unsupplied(o));
            for o in &mut d.options {
                if crate::provinces::governor_decides(view, &view.cities[i], o.item) {
                    o.buy_cost = None;
                }
            }
        }
    }
    Cow::Owned(owned)
}

/// The materials an empire has free, and what comes in each turn. A view without stockpiles
/// (a lightweight one) leaves every check to core.
#[derive(Clone)]
pub(crate) struct Stock {
    rows: Option<BTreeMap<SupplyKind, Row>>,
    industry: bool,
}

#[derive(Clone, Default)]
struct Row {
    free: i32,
    /// What comes in within [`PLAN_TURNS`].
    soon: i32,
    /// `StockpileView::coming`.
    coming: Arc<[i32]>,
}

impl Stock {
    /// What builds in progress and our own open offers have not promised.
    pub(crate) fn of(view: &PlayerView) -> Self {
        let mut rows: BTreeMap<_, _> = view
            .stockpiles
            .iter()
            .map(|s| {
                let row = Row {
                    free: s.free(),
                    soon: s.coming[PLAN_TURNS as usize - 1].max(0),
                    coming: s.coming.as_slice().into(),
                };
                (s.kind, row)
            })
            .collect();
        let offered = view
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == view.me);
        let given = offered.flat_map(|p| p.resources.iter().copied().chain(lump(view, p)));
        for term in given.filter(|t| t.amount > 0) {
            if let Some(row) = rows.get_mut(&term.resource) {
                row.free -= term.amount;
            }
        }
        Self {
            rows: (!rows.is_empty()).then_some(rows),
            industry: view.rule_experiments.industry,
        }
    }

    /// What is left once `orders` (trimmed by [`within_budget`]) have paid.
    pub(crate) fn after(view: &PlayerView, orders: &[Order]) -> Self {
        spend(view, orders).1
    }

    fn row(&self, kind: SupplyKind) -> Option<&Row> {
        self.rows.as_ref()?.get(&kind)
    }

    pub(crate) fn free(&self, kind: SupplyKind) -> i32 {
        match (&self.rows, self.row(kind)) {
            (None, _) => i32::MAX / 2,
            (_, row) => row.map_or(0, |row| row.free),
        }
    }

    /// About how many more things that need `kind` the empire can pay for now ([`typical_cost`]).
    pub(crate) fn uses(&self, kind: SupplyKind) -> i32 {
        (self.free(kind) / typical_cost(self.industry, kind)).max(0)
    }

    /// The same within [`PLAN_TURNS`].
    pub(crate) fn uses_soon(&self, kind: SupplyKind) -> i32 {
        self.uses_with(kind, 0)
    }

    /// [`Self::uses_soon`] with `more` of `kind` on the way.
    pub(crate) fn uses_with(&self, kind: SupplyKind, more: i32) -> i32 {
        ((self.free_soon(kind) + more) / typical_cost(self.industry, kind)).max(0)
    }

    /// What is free now and what comes in within [`PLAN_TURNS`].
    pub(crate) fn free_soon(&self, kind: SupplyKind) -> i32 {
        self.free(kind) + self.row(kind).map_or(0, |row| row.soon)
    }

    /// How many times the empire can pay `cost` now.
    pub(crate) fn times(&self, cost: Cost) -> i32 {
        (self.free(cost.kind) / cost.amount).max(0)
    }

    /// Turns until income pays for `costs`. None when too little comes in for one
    /// that is short.
    pub(crate) fn turns_until(&self, costs: &[Cost]) -> Option<i32> {
        costs
            .iter()
            .map(|cost| match cost.amount - self.free(cost.kind) {
                short if short > 0 => turns_to(&self.row(cost.kind)?.coming, short),
                _ => Some(0),
            })
            .try_fold(0, |most, turns| Some(most.max(turns?)))
    }

    pub(crate) fn covers(&self, costs: &[Cost]) -> bool {
        costs.iter().all(|cost| self.free(cost.kind) >= cost.amount)
    }

    /// Pay `costs`, or nothing when one is short.
    pub(crate) fn pay(&mut self, costs: &[Cost]) -> bool {
        let covered = self.covers(costs);
        if covered {
            self.add(costs, -1);
        }
        covered
    }

    /// Give back `costs` (`sign` 1) or take them (-1).
    fn add(&mut self, costs: &[Cost], sign: i32) {
        let Some(rows) = &mut self.rows else {
            return;
        };
        for cost in costs {
            if let Some(row) = rows.get_mut(&cost.kind) {
                row.free += sign * cost.amount;
            }
        }
    }
}

/// Drop orders the materials can't pay for, in resolution order: unit upgrades, Siege, then city
/// orders in list order, then Celtic hires, then aircraft upgrades by aircraft id. Keeping a city's current build is
/// free; replacing it gives back what it had set aside.
pub(crate) fn within_budget(view: &PlayerView, orders: Vec<Order>) -> Vec<Order> {
    let (keep, _) = spend(view, &orders);
    orders
        .into_iter()
        .zip(keep)
        .filter_map(|(o, k)| k.then_some(o))
        .collect()
}

/// What we hand over at once for our cities if `p` is signed.
fn lump(view: &PlayerView, p: &PeaceProposal) -> Option<ResourceTerm> {
    let pay = crate::payment::ours(p.settlement.as_ref(), view.me)?;
    pay.resource.filter(|_| pay.at_once)?.lump()
}

/// Which orders the materials pay for, and what is left after them.
fn spend(view: &PlayerView, orders: &[Order]) -> (Vec<bool>, Stock) {
    let mut stock = Stock::of(view);
    let mut keep = vec![true; orders.len()];
    if stock.rows.is_none() {
        return (keep, stock);
    }
    let rules = view.rule_experiments;
    // Deals are signed after things are built, so what we give must still be there then. What a
    // partner sends may not come (it can spend it first), so only what we give counts.
    for order in orders {
        let Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } = order
        else {
            continue;
        };
        let signed = (view.diplomacy.proposals.iter())
            .filter(|p| p.id == *proposal && p.proposer != view.me);
        for p in signed {
            for term in p.resources.iter().filter(|t| t.amount < 0) {
                let given = Cost {
                    kind: term.resource,
                    amount: -term.amount,
                };
                stock.add(&[given], -1);
            }
            if let Some(term) = lump(view, p) {
                let given = Cost {
                    kind: term.resource,
                    amount: term.amount,
                };
                stock.add(&[given], -1);
            }
        }
    }
    for (order, keep) in orders.iter().zip(&mut keep) {
        if let Order::UpgradeUnit { unit } = order
            && let Some(u) = view.units.iter().find(|u| u.id == *unit)
            && let Some(to) = u.upgrade_to
        {
            *keep = stock.pay(&industry::upgrade_costs(rules, u.kind, to));
        }
    }
    for (order, keep) in orders.iter().zip(&mut keep) {
        if matches!(order, Order::UpgradeSiege { .. })
            && let Some(cost) = industry::siege_cost(rules)
        {
            *keep = stock.pay(&[cost]);
        }
    }
    // What each city is building, as earlier orders change it.
    let mut producing: BTreeMap<legatum_core::CityId, Option<ProductionItem>> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| Some((c.id, c.detail.as_ref()?.producing)))
        .collect();
    let needs =
        |item: Option<ProductionItem>| item.map_or_else(Vec::new, |item| item_needs(view, item));
    for (order, keep) in orders.iter().zip(&mut keep) {
        if let Order::SetResearch {
            tech: legatum_core::TechId::RecursiveAi,
        } = order
            && view.research.again.is_some()
        {
            *keep = stock.pay(&[legatum_core::recursive_ai::COST]);
            continue;
        }
        if let Order::PursueMission {
            chapter,
            route,
            city: Some(id),
            ..
        } = order
        {
            if let Some(item) = view
                .missions
                .iter()
                .find(|m| m.player == view.me && m.chapter == *chapter && m.route == *route)
                .and_then(|m| m.cities.iter().find(|c| c.city == *id))
                .and_then(|c| c.next)
                && let Some(current) = producing.get_mut(id)
                && *current != Some(item)
            {
                let released = *current;
                stock.add(&needs(released), 1);
                if stock.pay(&needs(Some(item))) {
                    *current = Some(item);
                } else {
                    stock.add(&needs(released), -1);
                }
            }
            continue;
        }
        let (id, item, buy) = match order {
            Order::SetProduction { city, item } => (*city, Some(*item), false),
            Order::SetProductionQueue { city, queue } => (*city, queue.first().copied(), false),
            Order::BuyItem { city, item } => (*city, Some(*item), true),
            _ => continue,
        };
        let Some(current) = producing.get_mut(&id) else {
            continue;
        };
        // A purchase that finishes the build in progress spends what the build set aside.
        if buy
            && let Some(item) = item
            && bought_build(id, *current, item).is_some()
        {
            *current = None;
            continue;
        }
        if !buy && *current == item {
            continue;
        }
        let released = if buy { None } else { *current };
        stock.add(&needs(released), 1);
        *keep = stock.pay(&needs(item));
        if !*keep {
            stock.add(&needs(released), -1);
            continue;
        }
        if !buy {
            *current = item;
        }
    }
    for (order, keep) in orders.iter().zip(&mut keep) {
        if let Order::HireUnit { kind: unit, .. } = order {
            *keep = stock.pay(&item_needs(view, ProductionItem::Unit { unit: *unit }));
        }
    }
    let mut upgrades: Vec<_> = orders
        .iter()
        .enumerate()
        .filter_map(|(i, o)| match o {
            Order::UpgradeAircraft { plane, to } => Some((*plane, *to, i)),
            _ => None,
        })
        .collect();
    upgrades.sort();
    for (plane, via, i) in upgrades {
        if let Some(a) = view.aircraft.iter().find(|a| a.id == plane)
            && let Some(opt) = a
                .upgrade_options
                .iter()
                .find(|o| via.is_none_or(|v| o.via == v))
        {
            keep[i] = stock.pay(&industry::upgrade_costs(rules, a.kind, opt.to));
        }
    }
    (keep, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off, stockpile};
    use legatum_core::BuildingKind;
    use legatum_core::{CityId, UnitId, UnitKind};

    fn view(iron: i32) -> PlayerView {
        let mut view = ViewBuilder::new(20, 20)
            .city_with_detail(1, ME, off(4, 4), 3)
            .city_with_detail(2, ME, off(8, 4), 3)
            .unit(1, ME, UnitKind::Spearman, off(4, 4))
            .build();
        view.units[0].upgrade_to = Some(UnitKind::Phalangite);
        view.stockpiles = vec![stockpile(SupplyKind::Iron, iron, 0)].into();
        view
    }

    fn set(city: u32, item: ProductionItem) -> Order {
        Order::SetProduction {
            city: CityId(city),
            item,
        }
    }

    const PIKEMAN: ProductionItem = ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    };
    const FORGE: ProductionItem = ProductionItem::Building {
        building: BuildingKind::Forge,
    };

    #[test]
    fn two_cities_do_not_plan_the_same_iron() {
        let orders = vec![set(1, PIKEMAN), set(2, FORGE)];
        assert_eq!(
            within_budget(&view(19), orders.clone()),
            vec![set(1, PIKEMAN)]
        );
        assert_eq!(within_budget(&view(20), orders.clone()), orders);
    }

    #[test]
    fn upgrades_pay_before_city_orders_wherever_they_are_listed() {
        let upgrade = Order::UpgradeUnit { unit: UnitId(1) };
        let orders = vec![set(1, PIKEMAN), upgrade.clone()];
        assert_eq!(within_budget(&view(10), orders), vec![upgrade]);
    }

    #[test]
    fn a_replaced_build_gives_its_iron_back_and_a_bought_one_uses_it() {
        let mut v = view(10);
        v.cities[0].detail.as_mut().unwrap().producing = Some(FORGE);
        v.stockpiles[0].set_aside = 10;
        assert_eq!(
            within_budget(&v, vec![set(1, PIKEMAN)]),
            vec![set(1, PIKEMAN)]
        );
        assert!(within_budget(&v, vec![set(2, PIKEMAN)]).is_empty());
        let buy = |item| Order::BuyItem {
            city: CityId(1),
            item,
        };
        assert_eq!(within_budget(&v, vec![buy(FORGE)]), vec![buy(FORGE)]);
        assert!(within_budget(&v, vec![buy(PIKEMAN)]).is_empty());
        // A bought unit leaves the same build in progress alone, so it pays for itself.
        v.cities[0].detail.as_mut().unwrap().producing = Some(PIKEMAN);
        assert!(within_budget(&v, vec![buy(PIKEMAN)]).is_empty());
    }

    /// Works cost 40 Niter and 20 Iron, and what comes in later pays for nothing now.
    #[test]
    fn works_are_ordered_only_while_the_stock_pays_for_them() {
        let works = ProductionItem::Building {
            building: BuildingKind::MunitionsWorks,
        };
        let mut v = view(0);
        v.rule_experiments.industry = true;
        let both = vec![set(1, works), set(2, works)];
        for (niter, iron, paid) in [
            (39, 40, 0),
            (40, 19, 0),
            (40, 20, 1),
            (80, 39, 1),
            (80, 40, 2),
        ] {
            v.stockpiles = vec![
                stockpile(SupplyKind::Niter, niter, 9),
                stockpile(SupplyKind::Iron, iron, 9),
            ]
            .into();
            let kept = within_budget(&v, both.clone());
            assert_eq!(kept, both[..paid], "{niter} Niter, {iron} Iron");
        }
    }

    #[test]
    fn a_large_stock_pays_without_income_and_income_counts_towards_plans() {
        let mut v = view(200);
        assert_eq!(Stock::of(&v).uses(SupplyKind::Iron), 20);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 8, 2)].into();
        let stock = Stock::of(&v);
        assert_eq!(stock.uses(SupplyKind::Iron), 0);
        assert_eq!(stock.uses_soon(SupplyKind::Iron), 2);
    }

    #[test]
    fn pursue_mission_starting_build_charges_iron_before_later_city_orders() {
        use legatum_core::missions::{MissionCity, MissionView, Status};
        let legionary = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let pursue = Order::PursueMission {
            chapter: 1,
            route: 0,
            city: Some(CityId(2)),
            target: None,
        };
        let build = set(1, legionary);
        let with_iron = |iron| {
            let mut v = view(iron);
            v.players[0].faction = legatum_core::Faction::Rome;
            v.missions.push(MissionView {
                muster: None,
                player: ME,
                chapter: 1,
                route: 0,
                status: Status::Available,
                blocker: None,
                city: None,
                city_name: None,
                since: None,
                prize_given: false,
                prize_use: None,
                targets: Vec::new(),
                demand: None,
                travellers: Vec::new(),
                deeds: Vec::new(),
                next: None,
                stand_in: None,
                gifts_back: Vec::new(),
                cities: vec![MissionCity {
                    wonders: Vec::new(),
                    city: CityId(2),
                    blocker: None,
                    deeds: Vec::new(),
                    next: Some(legionary),
                    targets: Vec::new(),
                }],
            });
            v
        };
        // 10 Iron pays only for the mission's starting Legionary in city 2, so city 1's second Legionary is dropped.
        assert_eq!(
            within_budget(&with_iron(10), vec![pursue.clone(), build.clone()]),
            vec![pursue.clone()]
        );
        // 20 Iron covers both.
        assert_eq!(
            within_budget(&with_iron(20), vec![pursue.clone(), build.clone()]),
            vec![pursue, build]
        );
    }
}
