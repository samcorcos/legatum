//! Faction-goal decisions for Germany's Ruhr Foundries and Byzantium's Walls of Constantinople
//! (which replaced the Heir in rules 81; the module keeps its old name). Both are valued against
//! their VP and opportunity cost; rivals price denial from public facts.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{BuildingKind, Faction, Order, ProductionItem, VpSource, data, goals};

const LAST_FACTORY_VALUE_PER_VP: i32 = 1500;
/// Denial value of a VP Byzantium's goal would lose: a capture of Constantinople destroys the
/// Walls and their 2 VP (the captor gains none of them).
const WALLS_DENIAL_VALUE_PER_VP: i32 = 100;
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
        self.ctx.site_score.iter().enumerate().any(|(i, score)| {
            let h = self.ctx.hex_at(i);
            score.is_some_and(|s| s >= self.decisions.settler_min_site_score)
                && self.ctx.own_cities.iter().any(|home| {
                    home.pos.distance(h) <= self.decisions.settler_max_site_distance
                        && self.ctx.reachable(home.pos, h)
                })
                && !self.ctx.in_danger(h)
        })
    }

    /// Germany's Ruhr Foundries goal scores (an ablation can switch it off).
    pub(crate) fn germany_goal_on(&self) -> bool {
        !goals::rule_switched_off(self.view().rule_experiments, goals::GoalRule::Factories)
    }

    fn forge_planning(&self) -> bool {
        self.faction == Faction::Germany
            && self.germany_goal_on()
            && self
                .view()
                .research
                .known
                .contains(&legatum_core::TechId::IronWorking)
    }

    pub(crate) fn forge_open(&self) -> bool {
        self.forge_planning()
            && self
                .view()
                .research
                .known
                .contains(&legatum_core::TechId::IronWorking)
    }

    /// The goal value of expansion before the minimum Foundry cities, as a negative cost.
    /// It grows with the completed share; ordinary city value remains in the caller.
    pub(crate) fn factory_goal_expansion_cost(&self) -> i32 {
        if !self.forge_open() || self.ctx.own_cities.len() as i32 >= data::GERMANY_GOAL_CITIES {
            return 0;
        }
        -LAST_FACTORY_VALUE_PER_VP
            * goals::spec_in(self.view().rule_experiments, self.faction).vp as i32
            * (1 + self.foundries_held_or_bought())
            / data::GERMANY_GOAL_CITIES
    }

    /// Each needed Foundry earns a share of the held 2 VP. A prerequisite carries part of
    /// that share because it makes the final Foundry possible; ordinary yields are priced
    /// separately. The Foundry gets its whole share, including in the last city.
    pub(crate) fn factory_goal_stage_value(
        &self,
        c: &CityView,
        building: BuildingKind,
        turns: i32,
    ) -> i32 {
        if !self.forge_planning()
            || self.foundries_to_goal() == 0
            || self.city_has_factory(c)
            || turns < 0
            || turns + 10 > self.turns_remaining()
        {
            return 0;
        }
        let d = c.detail.as_ref().expect("own city detail");
        let percent = match building {
            BuildingKind::Granary
                if self.difficulty == legatum_core::AiDifficulty::Hard
                    && c.population < 4
                    && data::has_building(&d.buildings, BuildingKind::Workshop)
                    && !data::has_building(&d.buildings, BuildingKind::Granary) =>
            {
                25
            }
            BuildingKind::Workshop if !data::has_building(&d.buildings, BuildingKind::Workshop) => {
                35
            }
            BuildingKind::Forge if self.forge_open() => 100,
            _ => 0,
        };
        let share = if self.forge_open() {
            self.factory_goal_value(c, turns)
        } else {
            LAST_FACTORY_VALUE_PER_VP
                * goals::spec_in(self.view().rule_experiments, self.faction).vp as i32
                / self.foundries_to_goal()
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
        let vp = goals::spec_in(self.view().rule_experiments, self.faction).vp as i32;
        let missing = self.foundries_to_goal();
        LAST_FACTORY_VALUE_PER_VP * vp / missing
    }

    /// One spare Iron has a goal payoff when the remaining Foundries need it.
    /// The same share is the opportunity cost of spending that slot on another item.
    pub(crate) fn factory_goal_supply_value(
        &self,
        resource: legatum_core::resources::Resource,
    ) -> i32 {
        use legatum_core::resources::Resource::Iron;
        if !self.forge_planning() || self.foundries_to_goal() == 0 || resource != Iron {
            return 0;
        }
        let need = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| !self.city_has_factory(c))
            .count() as i32;
        let need = need.min(self.foundries_to_goal());
        let spare = self
            .view()
            .supply
            .iter()
            .find(|s| s.resource == resource)
            .map_or(0, |s| s.spare);
        if need <= spare {
            0
        } else {
            LAST_FACTORY_VALUE_PER_VP
                * goals::spec_in(self.view().rule_experiments, self.faction).vp as i32
                / self.foundries_to_goal()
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

    /// A held goal is certain to fall if Germany has exactly `GERMANY_GOAL_CITIES` cities. With
    /// more cities, taking one moves Germany closer to the threshold.
    pub(crate) fn forge_denial_value(&self, city: &CityView) -> i32 {
        if city
            .detail
            .as_ref()
            .is_some_and(|d| !data::has_building(&d.buildings, BuildingKind::Forge))
        {
            return 0;
        }
        let holds = self.view().players.iter().any(|p| {
            p.id == city.owner
                && p.faction == Faction::Germany
                && holds_goal(p.vp_sources.as_slice(), city.owner)
        });
        if !holds {
            return 0;
        }
        let cities = self
            .view()
            .players
            .iter()
            .find(|p| p.id == city.owner)
            .unwrap()
            .cities as i32;
        let target = data::GERMANY_GOAL_CITIES;
        50 * goals::spec_in(self.view().rule_experiments, Faction::Germany).vp as i32
            * target
            * target
            / cities.max(target).pow(2)
    }

    // ---------- Byzantium: the Walls of Constantinople ----------

    /// The Walls of Constantinople are worth building in `c` (core already refuses them outside
    /// our own original capital): the goal's 2 VP for as long as the city holds, and a bar that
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
        let base = goals::spec(Faction::Byzantium).vp as i32 * WALLS_BUILD_VALUE_PER_VP;
        // Hard Byzantium: defer the 600-Production Walls of Constantinople until Constantinople
        // can finish it in <= 24 turns (or turn >= 95) so a 40-turn build at T50-T90 does not
        // freeze early expansion, Science, and Gold infrastructure; once ready or started, scale
        // by build duration so short Farms/routine builds do not interrupt it.
        if self.difficulty == legatum_core::AiDifficulty::Hard {
            let already_started = c.detail.as_ref().is_some_and(|d| {
                d.producing
                    == Some(legatum_core::ProductionItem::Building {
                        building: BuildingKind::WallsOfConstantinople,
                    })
            });
            if already_started {
                return base.max(450 * turns.clamp(1, 28));
            }
            if turns > 24 && self.view().turn < 95 {
                return 0;
            }
            return base.max(375 * turns.clamp(1, 24));
        }
        base
    }

    /// What taking `city` denies through the Walls of Constantinople: their goal VP, which the
    /// capture destroys. Public (`CityView::constantinople_walls`); 0 for our own team's city.
    pub(crate) fn constantinople_walls_denial(&self, city: &CityView) -> i32 {
        if !city.constantinople_walls || self.view().team_of(city.owner) == self.view().team {
            return 0;
        }
        goals::spec(Faction::Byzantium).vp as i32 * WALLS_DENIAL_VALUE_PER_VP
    }

    /// Denial value of making war on `team`: it scores a faction goal a capture would end or take
    /// (the Walls of Constantinople, the Yam Relay Station, a goal city). Public: `vp_sources` carries `FactionGoal { of }`
    /// for the holder.
    pub(crate) fn held_goal_denial(&self, against: legatum_core::TeamId) -> i32 {
        let v = self.view();
        v.players
            .iter()
            .filter(|p| v.team_of(p.id) == against)
            .flat_map(|p| p.vp_sources.iter())
            .map(|(src, _)| match src {
                VpSource::FactionGoal { of }
                    if v.players
                        .iter()
                        .any(|q| q.id == *of && q.faction == Faction::Byzantium) =>
                {
                    goals::spec(Faction::Byzantium).vp as i32 * WALLS_DENIAL_VALUE_PER_VP
                }
                VpSource::FactionGoal { of } => {
                    self.hall_goal_denial(*of) + self.goal_city_goal_denial(*of)
                }
                _ => 0,
            })
            .sum()
    }
}

fn holds_goal(sources: &[(VpSource, u32)], of: legatum_core::PlayerId) -> bool {
    sources
        .iter()
        .any(|(src, _)| matches!(src, VpSource::FactionGoal { of: o } if *o == of))
}

#[cfg(test)]
#[path = "goal_forge_heir_tests.rs"]
mod tests;
