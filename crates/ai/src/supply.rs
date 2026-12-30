//! Materials: every brain sees only production it can pay for, and its final order list never
//! spends more of a material than the empire has free. This is a rules requirement, not tuning:
//! a start, purchase or upgrade without the materials is an invalid order.

use legatum_core::kind_set::KindSet;
use legatum_core::stockpile::{COST, bought_build};
use legatum_core::view::ProductionOption;
use legatum_core::{Order, PlayerView, ProductionItem, SupplyKind, TechId, industry};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Turns of income a plan counts on: about what a city needs to train a unit. A use the income
/// covers by then does not have to be saved for.
pub(crate) const PLAN_TURNS: i32 = 10;

/// What the view's owner pays for `item`, [`COST`] of each.
pub(crate) fn item_needs(view: &PlayerView, item: ProductionItem) -> Vec<SupplyKind> {
    let techs: KindSet<TechId> = match item {
        ProductionItem::Building { .. } => view.research.known.iter().copied().collect(),
        _ => KindSet::new(),
    };
    industry::item_supply_kinds(view.rule_experiments, &techs, item)
}

/// The view with production options that have no materials (blocked by core) removed from own
/// cities, so no brain chooses a Pikeman it has no Iron for. Borrowed unchanged when none is blocked.
pub(crate) fn affordable(view: &PlayerView) -> Cow<'_, PlayerView> {
    let blocked = |o: &ProductionOption| o.resource_blocker.is_some();
    if !view
        .cities
        .iter()
        .filter_map(|c| c.detail.as_ref())
        .any(|d| d.options.iter().any(blocked))
    {
        return Cow::Borrowed(view);
    }
    let mut view = view.clone();
    for i in 0..view.cities.len() {
        if let Some(d) = view.cities[i].detail.as_mut() {
            d.options.retain(|o| !blocked(o));
        }
    }
    Cow::Owned(view)
}

/// The materials an empire has free, and what comes in each turn. A view without stockpiles
/// (a lightweight one) leaves every check to core.
#[derive(Clone)]
pub(crate) struct Stock {
    rows: Option<BTreeMap<SupplyKind, Row>>,
}

#[derive(Clone, Copy, Default)]
struct Row {
    free: i32,
    income: i32,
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
                    income: s.income.total,
                };
                (s.kind, row)
            })
            .collect();
        let offered = view
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == view.me);
        for term in offered.flat_map(|p| &p.resources).filter(|t| t.amount > 0) {
            if let Some(row) =
                SupplyKind::from_resource(term.resource).and_then(|kind| rows.get_mut(&kind))
            {
                row.free -= term.amount;
            }
        }
        Self {
            rows: (!rows.is_empty()).then_some(rows),
        }
    }

    /// What is left once `orders` (trimmed by [`within_budget`]) have paid.
    pub(crate) fn after(view: &PlayerView, orders: &[Order]) -> Self {
        spend(view, orders).1
    }

    fn row(&self, kind: SupplyKind) -> Row {
        self.rows.as_ref().map_or(
            Row {
                free: i32::MAX / 2,
                income: 0,
            },
            |rows| rows.get(&kind).copied().unwrap_or_default(),
        )
    }

    pub(crate) fn free(&self, kind: SupplyKind) -> i32 {
        self.row(kind).free
    }

    /// Uses of `kind` the empire can pay for now.
    pub(crate) fn uses(&self, kind: SupplyKind) -> i32 {
        (self.row(kind).free / COST).max(0)
    }

    /// Uses of `kind` the empire can pay for within [`PLAN_TURNS`].
    pub(crate) fn uses_soon(&self, kind: SupplyKind) -> i32 {
        let row = self.row(kind);
        ((row.free + row.income.max(0) * PLAN_TURNS) / COST).max(0)
    }

    /// Turns until income pays for one use of each of `kinds`. None when nothing comes in for one
    /// that is short.
    pub(crate) fn turns_until(&self, kinds: &[SupplyKind]) -> Option<i32> {
        kinds
            .iter()
            .map(|&kind| {
                let row = self.row(kind);
                let short = (COST - row.free).max(0);
                (short == 0 || row.income > 0).then(|| (short + row.income - 1) / row.income.max(1))
            })
            .try_fold(0, |most, turns| Some(most.max(turns?)))
    }

    pub(crate) fn covers(&self, kinds: &[SupplyKind]) -> bool {
        kinds.iter().all(|&kind| self.uses(kind) > 0)
    }

    /// Pay for one use of each of `kinds`, or nothing when one is short.
    pub(crate) fn pay(&mut self, kinds: &[SupplyKind]) -> bool {
        let covered = self.covers(kinds);
        if covered {
            self.add(kinds, -COST);
        }
        covered
    }

    fn add(&mut self, kinds: &[SupplyKind], amount: i32) {
        let Some(rows) = &mut self.rows else {
            return;
        };
        for kind in kinds {
            if let Some(row) = rows.get_mut(kind) {
                row.free += amount;
            }
        }
    }
}

/// Drop orders the materials can't pay for, in resolution order: unit upgrades, Siege, then city
/// orders in list order, then aircraft upgrades by aircraft id. Keeping a city's current build is
/// free; replacing it gives back what it had set aside.
pub(crate) fn within_budget(view: &PlayerView, orders: Vec<Order>) -> Vec<Order> {
    let (keep, _) = spend(view, &orders);
    orders
        .into_iter()
        .zip(keep)
        .filter_map(|(o, k)| k.then_some(o))
        .collect()
}

/// Which orders the materials pay for, and what is left after them.
fn spend(view: &PlayerView, orders: &[Order]) -> (Vec<bool>, Stock) {
    let mut stock = Stock::of(view);
    let mut keep = vec![true; orders.len()];
    if stock.rows.is_none() {
        return (keep, stock);
    }
    let rules = view.rule_experiments;
    // Deals are signed before anything is built. What a partner sends may not come (it can
    // spend it first), so only what we give counts.
    for order in orders {
        let Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } = order
        else {
            continue;
        };
        let terms = view
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.id == *proposal && p.proposer != view.me)
            .flat_map(|p| &p.resources);
        for term in terms.filter(|t| t.amount < 0) {
            if let Some(kind) = SupplyKind::from_resource(term.resource) {
                stock.add(&[kind], term.amount);
            }
        }
    }
    for (order, keep) in orders.iter().zip(&mut keep) {
        if let Order::UpgradeUnit { unit } = order
            && let Some(u) = view.units.iter().find(|u| u.id == *unit)
            && let Some(to) = u.upgrade_to
        {
            *keep = stock.pay(&industry::upgrade_supply_needs(rules, u.kind, to));
        }
    }
    for (order, keep) in orders.iter().zip(&mut keep) {
        if matches!(order, Order::UpgradeSiege { .. })
            && let Some(kind) = industry::siege_supply_kind(rules)
        {
            *keep = stock.pay(&[kind]);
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
        if buy && item.is_some_and(|item| bought_build(id, *current, item).is_some()) {
            *current = None;
            continue;
        }
        if !buy && *current == item {
            continue;
        }
        let released = if buy { Vec::new() } else { needs(*current) };
        stock.add(&released, COST);
        *keep = stock.pay(&needs(item));
        if !*keep {
            stock.add(&released, -COST);
        } else if !buy {
            *current = item;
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
            keep[i] = stock.pay(&industry::upgrade_supply_needs(rules, a.kind, opt.to));
        }
    }
    (keep, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off, stockpile};
    use legatum_core::{BuildingKind, CityId, UnitId, UnitKind};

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

    #[test]
    fn a_large_stock_pays_without_income_and_income_counts_towards_plans() {
        let mut v = view(200);
        assert_eq!(Stock::of(&v).uses(SupplyKind::Iron), 20);
        v.stockpiles = vec![stockpile(SupplyKind::Iron, 8, 2)].into();
        let stock = Stock::of(&v);
        assert_eq!(stock.uses(SupplyKind::Iron), 0);
        assert_eq!(stock.uses_soon(SupplyKind::Iron), 2);
    }
}
