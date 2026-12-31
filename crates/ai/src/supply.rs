//! Materials: every brain sees only production it can pay for, and its final order list never
//! spends more of a material than the empire has free. This is a rules requirement, not tuning:
//! a start, purchase or upgrade without the materials is an invalid order.

use legatum_core::diplomacy::{PeaceProposal, ResourceTerm};
use legatum_core::kind_set::KindSet;
use legatum_core::stockpile::{
    COST, bought_build, comes_in_beside, has_input, works_inputs, works_take,
};
use legatum_core::view::ProductionOption;
use legatum_core::{Order, PlayerView, ProductionItem, SupplyKind, TechId, industry};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Turns of income a plan counts on: about what a city needs to train a unit. A use the income
/// covers by then does not have to be saved for.
pub(crate) const PLAN_TURNS: i32 = 10;

/// What the view's owner pays for `item`, [`COST`] of each.
pub(crate) fn item_needs(view: &PlayerView, item: ProductionItem) -> Vec<SupplyKind> {
    industry::item_supply_kinds(view.rule_experiments, &techs_for(view, item), item)
}

/// Whether `item` starts whatever the stock: it costs no materials and is no works.
pub(crate) fn starts_freely(view: &PlayerView, item: ProductionItem) -> bool {
    item_needs(view, item).is_empty()
        && works_inputs(view.rule_experiments, &techs_for(view, item), item).is_empty()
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
    /// Haber–Bosch Plants being built or bought this turn.
    plants: i32,
}

#[derive(Clone, Copy, Default)]
struct Row {
    keep: i32,
    free: i32,
    income: i32,
    /// What comes in before any works take from it.
    comes_in: i32,
    /// What works take in a turn: those that stand and those being built.
    claimed: i32,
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
                    keep: s.keep,
                    income: s.income.total,
                    comes_in: s.comes_in,
                    claimed: s.works_take,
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
            if let Some(row) =
                SupplyKind::from_resource(term.resource).and_then(|kind| rows.get_mut(&kind))
            {
                row.free -= term.amount;
            }
        }
        let mut stock = Self {
            rows: (!rows.is_empty()).then_some(rows),
            plants: 0,
        };
        let own = view.cities.iter().filter(|c| c.owner == view.me);
        for item in own.filter_map(|c| c.detail.as_ref()?.producing) {
            stock.claim(view, item, 1);
        }
        stock
    }

    /// What is left once `orders` (trimmed by [`within_budget`]) have paid.
    pub(crate) fn after(view: &PlayerView, orders: &[Order]) -> Self {
        spend(view, orders).1
    }

    fn row(&self, kind: SupplyKind) -> Row {
        self.rows.as_ref().map_or(
            Row {
                free: i32::MAX / 2,
                ..Row::default()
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

    /// Whether `item`, if it is new works, has every input in stock or coming in.
    fn feeds(&self, view: &PlayerView, item: ProductionItem) -> bool {
        let steel = self.row(SupplyKind::Steel).comes_in;
        works_inputs(view.rule_experiments, &techs_for(view, item), item)
            .into_iter()
            .all(|kind| {
                let row = self.row(kind);
                let comes_in = comes_in_beside(kind, row.comes_in, steel, self.plants);
                has_input(row.free, row.keep, comes_in, row.claimed)
            })
    }

    /// Works being built (`sign` 1) take their inputs from what later works count on; works no
    /// longer being built (`sign` -1) don't.
    fn claim(&mut self, view: &PlayerView, item: ProductionItem, sign: i32) {
        if item == industry::PLANT {
            self.plants += sign;
        }
        for (kind, n) in works_take(view.rule_experiments, &techs_for(view, item), item) {
            if let Some(row) = self.rows.as_mut().and_then(|rows| rows.get_mut(&kind)) {
                row.claimed += sign * n;
            }
        }
    }

    /// Bought works stand at once, so their inputs no longer add to the stock.
    fn run_bought(&mut self, view: &PlayerView, item: ProductionItem) {
        for (kind, n) in works_take(view.rule_experiments, &techs_for(view, item), item) {
            if let Some(row) = self.rows.as_mut().and_then(|rows| rows.get_mut(&kind)) {
                row.income -= n;
            }
        }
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

/// What we hand over at once for our cities if `p` is signed.
fn lump(view: &PlayerView, p: &PeaceProposal) -> Option<ResourceTerm> {
    let pay = crate::payment::ours(p.settlement.as_ref(), view.me)?;
    pay.resource.filter(|_| pay.at_once)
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
            let sold = p.resources.iter().filter(|t| t.amount < 0);
            let sold = sold.map(|t| (t.resource, -t.amount));
            for (resource, n) in sold.chain(lump(view, p).map(|t| (t.resource, t.amount))) {
                if let Some(kind) = SupplyKind::from_resource(resource) {
                    stock.add(&[kind], -n);
                }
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
        if let Order::SetResearch {
            tech: legatum_core::TechId::RecursiveAi,
        } = order
            && view.research.again.is_some()
        {
            *keep = stock.pay(&[SupplyKind::Microchips]);
            continue;
        }
        let (id, item, buy) = match order {
            Order::SetReserve { kind, keep } => {
                if let Some(row) = stock.rows.as_mut().and_then(|rows| rows.get_mut(kind)) {
                    row.keep = *keep;
                }
                continue;
            }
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
            stock.run_bought(view, item);
            continue;
        }
        if !buy && *current == item {
            continue;
        }
        let released = if buy { None } else { *current };
        stock.add(&needs(released), COST);
        if let Some(old) = released {
            stock.claim(view, old, -1);
        }
        *keep = item.is_none_or(|item| stock.feeds(view, item)) && stock.pay(&needs(item));
        if !*keep {
            stock.add(&needs(released), -COST);
            if let Some(old) = released {
                stock.claim(view, old, 1);
            }
            continue;
        }
        if let Some(item) = item {
            stock.claim(view, item, 1);
            if buy {
                stock.run_bought(view, item);
            }
        }
        if !buy {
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

    /// Core's rule for new works (#4174), for the builds after the first one in a turn too.
    #[test]
    fn new_works_need_inputs_the_builds_before_them_leave() {
        let building = |building| ProductionItem::Building { building };
        let works = building(BuildingKind::MunitionsWorks);
        let mut v = view(0);
        v.rule_experiments.industry = true;
        let mut stocks = |niter, niter_income| {
            v.stockpiles = vec![
                stockpile(SupplyKind::Niter, niter, niter_income),
                stockpile(SupplyKind::Coal, 50, 0),
            ]
            .into();
            v.clone()
        };
        // Works leave the last 10 alone, so 10 in stock with nothing coming in feeds none.
        assert!(within_budget(&stocks(10, 0), vec![set(1, works)]).is_empty());
        let save = Order::SetReserve {
            kind: SupplyKind::Niter,
            keep: 30,
        };
        let build = set(1, works);
        let orders = vec![save.clone(), build.clone()];
        assert_eq!(within_budget(&stocks(20, 0), orders.clone()), orders[..1]);
        assert_eq!(within_budget(&stocks(20, 1), orders.clone()), orders);
        let later = vec![build, save];
        assert_eq!(within_budget(&stocks(20, 0), later.clone()), later);
        let both = vec![set(1, works), set(2, works)];
        // The first works take up to 2 of each a turn, so the second need more than that.
        for (niter, income, fed) in [(12, 0, 1), (13, 0, 2), (0, 2, 1), (0, 3, 2)] {
            let kept = within_budget(&stocks(niter, income), both.clone());
            assert_eq!(kept, both[..fed], "{niter} Niter, +{income}");
        }
        // Fertilizer Works cost Niter, come first and leave too little for the Munitions Works.
        let fertilizer = building(BuildingKind::FertilizerWorks);
        let farms = vec![set(1, fertilizer), set(2, works)];
        assert_eq!(within_budget(&stocks(20, 0), farms.clone()), farms[..1]);
        assert_eq!(within_budget(&stocks(21, 0), farms.clone()), farms);
        // Works bought this turn already use the Niter that comes in.
        let buy = Order::BuyItem {
            city: CityId(1),
            item: works,
        };
        let bought = vec![buy, set(2, works)];
        assert_eq!(within_budget(&stocks(0, 2), bought.clone()), bought[..1]);
        assert_eq!(within_budget(&stocks(0, 3), bought.clone()), bought);
    }

    /// The Steel a Haber–Bosch Plant stops makes no Machines for a Chip Fab.
    #[test]
    fn a_chip_fab_does_not_count_machines_a_plant_stops() {
        let fab = ProductionItem::Building {
            building: BuildingKind::ChipFab,
        };
        let mut v = view(0);
        v.rule_experiments.industry = true;
        let orders = vec![set(1, industry::PLANT), set(2, fab)];
        for (steel, fed) in [(1, 1), (2, 2)] {
            v.stockpiles = vec![
                stockpile(SupplyKind::Silicon, 50, 0),
                stockpile(SupplyKind::Oil, 50, 0),
                stockpile(SupplyKind::Steel, 0, steel),
                stockpile(SupplyKind::Machines, 0, 1),
            ]
            .into();
            assert_eq!(within_budget(&v, orders[1..].to_vec()), orders[1..]);
            let kept = within_budget(&v, orders.clone());
            assert_eq!(kept, orders[..fed], "+{steel} Steel");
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
}
