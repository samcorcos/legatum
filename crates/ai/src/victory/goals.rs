//! Paid, view-derived faction objectives shared by construction, movement and diplomacy.
//! Plans are recomputed each turn; a captured city or blocked route invalidates the plan.

use crate::scripted::Planner;
use legatum_core::kind_set::KindSet;
use legatum_core::view::CityView;
use legatum_core::{
    AiDifficulty, BuildingKind, CityId, Faction, Order, ProductionItem, TechId, UnitKind, data,
};

fn building(building: BuildingKind) -> ProductionItem {
    ProductionItem::Building { building }
}

/// What a faction-goal item needs before this city can start it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GoalNeed {
    Build(ProductionItem),
    Research(TechId),
    Wait,
}

/// Research value per goal VP of a technology the pending goal's buildings need.
const GOAL_TECH_VALUE_PER_VP: i32 = 150;

impl Planner<'_> {
    /// The first thing to start toward `item` in `city`, walking its requirement chain.
    pub(crate) fn goal_need(&self, city: &CityView, item: ProductionItem) -> GoalNeed {
        self.goal_chain(city, item)
    }

    fn goal_chain(&self, city: &CityView, item: ProductionItem) -> GoalNeed {
        let d = city.detail.as_ref().expect("own city");
        if let ProductionItem::Building { building: b } = item
            && data::has_building(&d.buildings, b)
        {
            return GoalNeed::Wait;
        }
        if d.options.iter().any(|o| o.item == item) {
            return GoalNeed::Build(item);
        }
        if let Some(tech) = data::item_requires_for_rules(self.view().rule_experiments, item)
            && !self.view().research.known.contains(&tech)
        {
            return GoalNeed::Research(tech);
        }
        if let ProductionItem::Building { building: b } = item
            && let Some(previous) = data::building_predecessor(b)
            && !d.buildings.contains(&previous)
        {
            return self.goal_chain(city, building(previous));
        }
        GoalNeed::Wait
    }

    /// Every item the pending goal still needs somewhere in the empire, and named techs.
    fn goal_items(&self) -> (Vec<ProductionItem>, Vec<legatum_core::TechId>) {
        if self.goal_pending() && self.faction == legatum_core::Faction::India {
            return (
                vec![
                    building(BuildingKind::Market),
                    building(BuildingKind::ImperialDiwan),
                ],
                Vec::new(),
            );
        }
        (Vec::new(), Vec::new())
    }

    /// Technologies the pending goal's items wait on, with their unresearched prerequisites.
    pub(crate) fn goal_techs(&self) -> &KindSet<legatum_core::TechId> {
        self.goal_techs.get_or_init(|| {
            let known = &self.view().research.known;
            let (items, named) = self.goal_items();
            let mut techs = KindSet::new();
            let rules = self.view().rule_experiments;
            for tech in items
                .into_iter()
                .filter_map(|item| data::item_requires_for_rules(rules, item))
                .chain(named)
            {
                crate::investment::prerequisites(tech, known, &mut techs);
            }
            techs
        })
    }

    /// Research value of a technology the pending faction goal needs; 0 for any other.
    pub(crate) fn goal_tech_priority(&self, tech: legatum_core::TechId) -> i32 {
        if self.goal_techs().contains(&tech) {
            legatum_core::goals::spec(self.faction).vp as i32 * GOAL_TECH_VALUE_PER_VP
        } else {
            0
        }
    }

    /// A goal is paid through normal quotes, reserve, upkeep and purchase limits. Begin
    /// before the endgame; no free building, upgrade, resource, population or army slot.
    pub(crate) fn plan_faction_goal(&mut self) {
        let mut steps = Vec::new();
        self.hall_steps(&mut steps);
        self.diwan_steps(&mut steps);
        let mut bought = false;
        for (id, mut item) in steps {
            let Some((ci, city)) = self
                .ctx
                .own_cities
                .iter()
                .enumerate()
                .find(|(_, c)| c.id == id)
            else {
                continue;
            };
            let Some(d) = city.detail.as_ref() else {
                continue;
            };
            if d.resistance > 0 || self.ctx.threat[ci] > self.local_defense(city)
                || self.orders.iter().any(|o| matches!(o, Order::SetProduction { city, .. } | Order::BuyItem { city, .. } if *city == id)) { continue; }
            match self.goal_need(city, item) {
                GoalNeed::Build(first) => item = first,
                GoalNeed::Research(_) | GoalNeed::Wait => continue,
            }
            let Some(opt) = d.options.iter().find(|o| o.item == item) else {
                continue;
            };
            let military = matches!(item, ProductionItem::Unit { unit } if self.view().rule_experiments.unit_stats_for(self.faction, unit).military);
            let minimum = self.ctx.own_cities.len()
                + usize::from(
                    self.difficulty == AiDifficulty::Hard && self.ctx.own_cities.len() >= 3,
                );
            if !military
                && self.goal_unit_pipeline(|u| {
                    self.view()
                        .rule_experiments
                        .unit_stats_for(self.faction, u)
                        .military
                        && u != UnitKind::Scout
                }) < minimum
            {
                continue;
            }
            let upkeep = if matches!(item, ProductionItem::Unit { unit } if data::pays_upkeep(unit))
            {
                self.marginal_military_upkeep()
            } else {
                0
            };
            let reserve = self.goal_reserve(upkeep);
            let india_diwan =
                self.faction == Faction::India && item == building(BuildingKind::ImperialDiwan);
            if (self.gold_left < reserve && !india_diwan)
                || opt.turns < 1
                || opt.turns > self.turns_remaining()
            {
                continue;
            }
            if !bought
                && opt.turns > 1
                && opt.buy_block.is_none()
                && (!military || self.ctx.threat[ci] == 0 && self.military_purchase_available())
                && let Some(cost) = opt
                    .buy_cost
                    .filter(|c| *c > 0 && self.gold_left - c >= reserve)
            {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city: id, item });
                bought = true;
            } else if d.producing.is_none()
                || self.campaigns.plan.posture == Some(crate::plan::Posture::Goal)
                    && d.producing != Some(item)
                || d.producing != Some(item) && self.hall_takes_over(id, item)
                || india_diwan
                    && d.producing != Some(item)
                    && d.turns_to_complete.is_none_or(|turns| turns > 3)
            {
                self.orders.push(Order::SetProduction { city: id, item });
            }
        }
        self.plan_inca_granaries();
    }

    /// Hard Inca: when within 2 VP of winning (or holding a Victory Hold), divert the
    /// fewest safe cities to `IndustryProject::Food` if they can reach/hold the `+100`
    /// net Food threshold for the live `+2 VP` Imperial Granaries goal.
    fn plan_inca_granaries(&mut self) {
        if self.faction != Faction::Inca
            || self.difficulty != AiDifficulty::Hard
            || !self.no_gold()
            || legatum_core::goals::rule_switched_off(
                self.view().rule_experiments,
                legatum_core::goals::spec(Faction::Inca).rule,
            )
        {
            return;
        }
        let closing = self.view().standings.iter().any(|s| {
            s.team == self.view().team
                && (s.victory_hold.is_some() || s.target.saturating_sub(s.vp) <= 2)
        });
        let target_food = legatum_core::goals::INCA_GRANARIES_NET_FOOD + 5;
        if !closing || (!self.goal_pending() && self.inca_net_food() >= target_food) {
            return;
        }
        let food_project = ProductionItem::Project {
            project: legatum_core::IndustryProject::Food,
        };
        let pct = self
            .view()
            .rule_experiments
            .project_percent(Faction::Inca, legatum_core::IndustryProject::Food);
        if pct <= 0 {
            return;
        }
        let mut base_food = self.inca_net_food();
        let mut candidates: Vec<(i32, CityId)> = Vec::new();
        for (ci, c) in self.ctx.own_cities.iter().enumerate() {
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            if d.resistance > 0 {
                continue;
            }
            let made = d.yields.total.production.max(0) * pct / 100;
            if d.producing == Some(food_project) {
                base_food -= made;
            }
            if made <= 0
                || self.ctx.threat[ci] > 0
                || matches!(d.producing, Some(ProductionItem::Wonder { .. }))
                || !d.options.iter().any(|o| o.item == food_project)
                || self.orders.iter().any(|o| {
                    matches!(o, Order::SetProduction { city, .. } | Order::BuyItem { city, .. } if *city == c.id)
                })
            {
                continue;
            }
            candidates.push((made, c.id));
        }
        let need = target_food - base_food;
        if need <= 0 {
            return;
        }
        candidates.sort_by_key(|(made, id)| (std::cmp::Reverse(*made), *id));
        if candidates.iter().map(|(made, _)| *made).sum::<i32>() < need {
            return;
        }
        let mut gained = 0;
        for (made, id) in candidates {
            self.orders.push(Order::SetProduction {
                city: id,
                item: food_project,
            });
            gained += made;
            if gained >= need {
                break;
            }
        }
    }

    fn diwan_steps(&self, steps: &mut Vec<(CityId, ProductionItem)>) {
        if self.faction != Faction::India
            || self.difficulty != AiDifficulty::Hard
            || self.decisions.india_diwan_commit == 0
            || !self.goal_pending()
            || self.view().turn < self.decisions.india_diwan_defer_turn.max(55) as u32
        {
            return;
        }
        let missing_offices: Vec<CityId> = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| !data::has_building(&d.buildings, BuildingKind::Market))
            })
            .map(|c| c.id)
            .collect();
        if !missing_offices.is_empty() {
            // Route 1-3 remaining offices so surplus Gold can buy them.
            if missing_offices.len() <= 3
                && self.ctx.own_cities.len() >= 3
                && self.view().research.known.contains(&TechId::Currency)
            {
                let office = building(BuildingKind::Market);
                steps.extend(missing_offices.into_iter().map(|id| (id, office)));
            }
            return;
        }
        let diwan = building(BuildingKind::ImperialDiwan);
        if self.ctx.own_cities.iter().any(|c| {
            c.detail
                .as_ref()
                .is_some_and(|d| d.producing == Some(diwan))
        }) {
            return;
        }
        if let Some((id, _)) = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .filter_map(|(ci, city)| {
                let opt = city
                    .detail
                    .as_ref()?
                    .options
                    .iter()
                    .find(|o| o.item == diwan)?;
                (self.ctx.threat[ci] <= self.local_defense(city))
                    .then_some((city.id, (self.threat_exposure(city), opt.turns, city.id)))
            })
            .min_by_key(|(_, rank)| *rank)
        {
            steps.push((id, diwan));
        }
    }

    fn goal_reserve(&self, upkeep: i32) -> i32 {
        self.gold_reserve()
            .max((-self.view().economy.gold_per_turn.total + upkeep).max(0) * 40)
    }

    fn goal_unit_pipeline(&self, qualifies: impl Fn(UnitKind) -> bool) -> usize {
        let item = |i| matches!(i, ProductionItem::Unit { unit } if qualifies(unit));
        self.ctx
            .own_units
            .iter()
            .filter(|u| qualifies(u.kind))
            .count()
            + self
                .ctx
                .own_cities
                .iter()
                .map(|c| {
                    let pending = self.orders.iter().rev().find_map(|o| match o {
                        Order::SetProduction { city, item } if *city == c.id => Some(*item),
                        _ => None,
                    });
                    if let Some(next) = pending {
                        usize::from(item(next))
                    } else if let Some(d) = c.detail.as_ref() {
                        d.producing
                            .into_iter()
                            .chain(d.production_queue.iter().copied())
                            .filter(|i| item(*i))
                            .count()
                    } else {
                        0
                    }
                })
                .sum::<usize>()
            + self
                .orders
                .iter()
                .filter(|o| matches!(o, Order::BuyItem { item: i, .. } if item(*i)))
                .count()
    }
}

#[cfg(test)]
#[path = "goals_tests.rs"]
mod tests;
