//! Faction-goal decisions for Germany's Ruhr Foundries and Byzantium's Walls of Constantinople
//! (which replaced the Heir in rules 81; the module keeps its old name). Both are valued against
//! their VP and opportunity cost; rivals price denial from public facts.

use crate::goal_actions::GREAT_DEED_WEIGHT;
use crate::scripted::Planner;
use legatum_core::resources::Resource;
use legatum_core::view::CityView;
use legatum_core::{
    AiDifficulty, BuildingKind, Faction, Order, ProductionItem, TechId, data, goals,
};

const LAST_FACTORY_VALUE_PER_VP: i32 = 1500;
/// What the Walls of Constantinople are worth to build, per VP of the goal: the Heir's old
/// training value, since both are Byzantium's whole goal.
const WALLS_BUILD_VALUE_PER_VP: i32 = 1500;

impl Planner<'_> {
    fn city_has_factory(&self, c: &CityView) -> bool {
        c.detail.as_ref().is_some_and(|d| data::has_building(&d.buildings, BuildingKind::Forge))
            || self.orders.iter().any(|o| matches!(o,
                Order::BuyItem { city, item: ProductionItem::Building { building: BuildingKind::Forge } }
                if *city == c.id))
    }

    pub(crate) fn factories_missing(&self) -> usize {
        self.ctx
            .own_cities
            .iter()
            .filter(|c| !self.city_has_factory(c))
            .count()
    }

    fn foundries_held_or_bought(&self) -> i32 {
        self.ctx.own_cities.len() as i32 - self.factories_missing() as i32
    }

    fn foundry_goal_target(&self) -> i32 {
        (self.ctx.own_cities.len() as i32).max(data::GERMANY_GOAL_CITIES)
    }

    fn foundries_to_goal(&self) -> i32 {
        (self.foundry_goal_target() - self.foundries_held_or_bought()).max(0)
    }

    pub(crate) fn expansion_room(&self) -> bool {
        self.count_good_sites(1) > 0
    }

    /// Germany's Ruhr Foundries goal scores (an ablation can switch it off).
    pub(crate) fn germany_goal_on(&self) -> bool {
        crate::missions::goal_on(self.view(), goals::GoalRule::Factories)
    }

    pub(crate) fn forge_open(&self) -> bool {
        self.faction == Faction::Germany
            && self.germany_goal_on()
            && self.view().research.known.contains(&TechId::IronWorking)
    }

    /// Goal value of expansion before the minimum Foundry cities, as a negative cost.
    pub(crate) fn factory_goal_expansion_cost(&self) -> i32 {
        if !self.forge_open() || self.ctx.own_cities.len() as i32 >= data::GERMANY_GOAL_CITIES {
            return 0;
        }
        -LAST_FACTORY_VALUE_PER_VP
            * self.great_deed_points()
            * (1 + self.foundries_held_or_bought())
            / data::GERMANY_GOAL_CITIES
    }

    /// Share of the great deed's weight earned by each Foundry and its prerequisites (Workshop/Granary).
    pub(crate) fn factory_goal_stage_value(
        &self,
        c: &CityView,
        building: BuildingKind,
        turns: i32,
    ) -> i32 {
        let share = self.factory_goal_value(c, turns);
        if share == 0 {
            return 0;
        }
        let d = c.detail.as_ref().expect("own city detail");
        let hard = self.difficulty == AiDifficulty::Hard;
        let has = data::has_building(&d.buildings, building);
        let percent = match building {
            BuildingKind::Granary if hard && c.population < 4 && !has => 50,
            BuildingKind::Workshop if !has => i32::from(hard) * 30 + 35,
            BuildingKind::Forge => 100,
            _ => 0,
        };
        share * percent / 100
    }

    pub(crate) fn factory_goal_value(&self, c: &CityView, turns: i32) -> i32 {
        if !self.forge_open()
            || self.city_has_factory(c)
            || self.foundries_to_goal() == 0
            || turns < 0
            || turns + 10 > self.turns_remaining()
        {
            return 0;
        }
        let vp = self.great_deed_points();
        let missing = self.foundries_to_goal();
        LAST_FACTORY_VALUE_PER_VP * vp / missing
    }

    /// One spare Iron has a goal payoff when the remaining Foundries need it.
    /// The same share is the opportunity cost of spending that slot on another item.
    pub(crate) fn factory_goal_supply_value(&self, resource: Resource) -> i32 {
        if !self.forge_open() || self.foundries_to_goal() == 0 || resource != Resource::Iron {
            return 0;
        }
        let need = (self.factories_missing() as i32).min(self.foundries_to_goal());
        let spare = self
            .view()
            .supply
            .iter()
            .find(|s| s.resource == resource)
            .map_or(0, |s| s.spare);
        if need <= spare {
            0
        } else {
            LAST_FACTORY_VALUE_PER_VP * self.great_deed_points() / self.foundries_to_goal()
        }
    }

    pub(crate) fn factory_completes_goal(&self, city: &CityView, building: BuildingKind) -> bool {
        self.faction == Faction::Germany
            && self.germany_goal_on()
            && building == BuildingKind::Forge
            && self.ctx.own_cities.len() as i32 >= data::GERMANY_GOAL_CITIES
            && self.foundries_held_or_bought() == self.foundry_goal_target() - 1
            && self
                .ctx
                .own_cities
                .iter()
                .any(|c| c.id == city.id && !self.city_has_factory(c))
    }

    // ---------- Byzantium: the Walls of Constantinople ----------

    /// The Walls of Constantinople are worth building in `c` (core already refuses them outside
    /// our own original capital): the great deed for as long as the city holds, and a bar that
    /// buys the capital time while the fall of Constantinople hangs on it. Not when they would
    /// finish too late to score.
    pub(crate) fn constantinople_walls_value(&self, c: &CityView, turns: i32) -> i32 {
        if self.faction != Faction::Byzantium
            || c.constantinople_walls
            || turns < 0
            || turns + 10 > self.turns_remaining()
        {
            return 0;
        }
        let base = GREAT_DEED_WEIGHT as i32 * WALLS_BUILD_VALUE_PER_VP;
        // Hard Byzantium: defer the 600-Production Walls of Constantinople until Constantinople
        // can finish it in <= 12 turns (or turn >= 150) so a 24-turn build at T95-T118 does not
        // freeze midgame expansion, Science, Gold, and army infrastructure; once ready or started,
        // scale by build duration so short Farms/routine builds do not interrupt it.
        if self.difficulty == AiDifficulty::Hard {
            let already_started = c.detail.as_ref().is_some_and(|d| {
                d.producing
                    == Some(ProductionItem::Building {
                        building: BuildingKind::WallsOfConstantinople,
                    })
            });
            if already_started {
                return base.max(450 * turns.clamp(1, 28));
            }
            if turns > 12 && self.view().turn < 150 {
                return 0;
            }
            return base.max(375 * turns.clamp(1, 24));
        }
        base
    }
}

#[cfg(test)]
#[path = "goal_forge_heir_tests.rs"]
mod tests;
