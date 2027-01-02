//! Stockpiles used by the razing forecast. Builds reserve materials, and purchases, upgrades and siege orders spend them.

use legatum_core::experiments::RuleExperiments;
use legatum_core::industry::{self, Cost, SupplyKind};
use legatum_core::kind_set::KindSet;
use legatum_core::stockpile::{self, Stock, StockpileView, amount_of};
use legatum_core::types::{BuildingKind, Faction, ProductionItem};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, TechId, UnitKind};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct PlannedStock<'v> {
    rules: RuleExperiments,
    faction: Faction,
    techs: KindSet<TechId>,
    /// The viewer's stockpiles as the turn began: their income and hint word the refusals. Empty in a view built
    /// without them, where nothing is refused.
    rows: &'v [StockpileView],
    held: Stock,
    /// What each of the viewer's cities is building. Their materials are set aside.
    builds: BTreeMap<CityId, ProductionItem>,
}

impl<'v> PlannedStock<'v> {
    pub fn from_view(view: &'v PlayerView) -> Self {
        let own = view.cities.iter().filter(|c| c.owner == view.me);
        Self {
            rules: view.rule_experiments,
            faction: view.faction_of(view.me),
            techs: view.research.known.iter().copied().collect(),
            rows: &view.stockpiles,
            held: view.stockpiles.iter().map(|s| (s.kind, s.held)).collect(),
            builds: own
                .filter_map(|c| Some((c.id, c.detail.as_ref()?.producing?)))
                .collect(),
        }
    }

    pub fn held(&self, kind: SupplyKind) -> i32 {
        self.held.get(&kind).copied().unwrap_or(0)
    }

    fn costs(&self, item: ProductionItem) -> Vec<Cost> {
        industry::item_costs(self.rules, self.faction, &self.techs, item)
    }

    /// Set aside for builds in progress, outside `except` (a city whose build is replaced).
    pub fn set_aside(&self, kind: SupplyKind, except: Option<CityId>) -> i32 {
        let builds = self.builds.iter();
        builds
            .filter(|&(&city, _)| Some(city) != except)
            .map(|(_, &item)| amount_of(&self.costs(item), kind))
            .sum()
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
            row.map_or(&[], |row| &row.coming),
            row.map_or("", |row| &row.hint),
        ))
    }

    fn can_pay(&self, item: ProductionItem, except: Option<CityId>) -> bool {
        self.short(&self.costs(item), except).is_none()
    }

    pub(crate) fn can_start(&self, city: CityId, item: ProductionItem) -> bool {
        self.can_pay(item, Some(city))
    }

    fn bought_build(&self, city: CityId, item: ProductionItem) -> Option<CityId> {
        stockpile::bought_build(city, self.builds.get(&city).copied(), item)
    }

    pub(crate) fn can_buy(&self, city: CityId, item: ProductionItem) -> bool {
        self.can_pay(item, self.bought_build(city, item))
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

    pub(crate) fn pay(&mut self, costs: &[Cost]) {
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

    /// Whether the stock covers `costs`, already worked out by the view.
    pub(crate) fn covers(&self, costs: &[Cost]) -> bool {
        self.short(costs, None).is_none()
    }

    pub(crate) fn pay_siege(&mut self) {
        if let Some(cost) = industry::siege_cost(self.rules) {
            self.pay(&[cost]);
        }
    }

    /// A free technology can waive what a building needs (Fusion Power).
    pub(crate) fn learn(&mut self, tech: TechId) {
        self.techs.insert(tech);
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
