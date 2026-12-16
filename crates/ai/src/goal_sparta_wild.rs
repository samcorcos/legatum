//! Faction-goal decisions for Sparta's Honour the Fallen and the Celts' Call the Wild (fogged view).

use crate::goal_actions;
use crate::scripted::Planner;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{BuildingKind, CityId, Faction, Hex, Order, VpSource, data, goals};

/// Garrison expected for a retired Sparta army, and denial value per missing defender.
const RETIRED_FULL_GARRISON: i32 = 3;
const RETIRED_VALUE_PER_MISSING_UNIT: i32 = 45;
/// Production preference for a military unit in an Agoge city while Honour the Fallen is open.
const AGOGE_TRAINING_BONUS: i32 = 60;
/// A rival goes this much farther for a camp whose clearing takes 2 VP from a Celts empire.
pub(crate) const DENIAL_CAMP_RANGE: i32 = 4;
/// The longest walk to a Celts's camp, and the health a unit must have to go.
const WILD_APPROACH_STEPS: i32 = 8;
const WILD_ARRIVAL_MIN_HP: i32 = 40;

impl Planner<'_> {
    // ---------- Sparta: Honour the Fallen ----------

    fn city_has_agoge(c: &CityView) -> bool {
        c.detail
            .as_ref()
            .is_some_and(|d| data::has_building(&d.buildings, BuildingKind::Agoge))
    }

    /// Own cities with an Agoge standing.
    pub(crate) fn agoge_cities(&self) -> Vec<&CityView> {
        self.ctx
            .own_cities
            .iter()
            .copied()
            .filter(|c| Self::city_has_agoge(c))
            .collect()
    }

    /// Best non-resisting city for Sparta's Agoge (highest Production), or None once planned/done.
    pub(crate) fn agoge_site(&self) -> Option<CityId> {
        if self.faction != Faction::Sparta
            || self.view().actions.retire.is_none()
            || self.agoge_planned()
        {
            return None;
        }
        self.ctx
            .own_cities
            .iter()
            .filter(|c| c.detail.as_ref().is_some_and(|d| d.resistance <= 0))
            .max_by_key(|c| {
                (
                    c.detail.as_ref().map_or(0, |d| d.yields.total.production),
                    std::cmp::Reverse(c.id),
                )
            })
            .map(|c| c.id)
    }

    /// An Agoge stands or is being built anywhere in the empire.
    fn agoge_planned(&self) -> bool {
        let agoge = legatum_core::ProductionItem::Building {
            building: BuildingKind::Agoge,
        };
        self.ctx.own_cities.iter().any(|c| {
            Self::city_has_agoge(c)
                || c.detail
                    .as_ref()
                    .is_some_and(|d| d.producing == Some(agoge))
                || self.orders.iter().any(|o| {
                    matches!(o, Order::SetProduction { city, item } | Order::BuyItem { city, item }
                        if *city == c.id && *item == agoge)
                })
        })
    }

    /// Production value of the Agoge in `c`.
    /// Normal/Easy build one Agoge once past 25% of the game or a veteran exists.
    /// Hard Sparta builds Agoges in its top 2 Production hubs (every unit trained there spawns at
    /// level 2 / +20% combat strength even after Honour the Veterans is completed).
    pub(crate) fn agoge_value(&self, c: &CityView) -> i32 {
        if self.difficulty == legatum_core::AiDifficulty::Hard
            && self.faction == Faction::Sparta
            && !Self::city_has_agoge(c)
            && c.detail.as_ref().is_some_and(|d| d.resistance <= 0)
        {
            let mut ranked: Vec<(i32, CityId)> = self
                .ctx
                .own_cities
                .iter()
                .filter(|city| city.detail.as_ref().is_some_and(|d| d.resistance <= 0))
                .map(|city| {
                    (
                        city.detail
                            .as_ref()
                            .map_or(0, |d| d.yields.total.production),
                        city.id,
                    )
                })
                .collect();
            ranked.sort_by_key(|(prod, id)| (std::cmp::Reverse(*prod), *id));
            if ranked.iter().take(2).any(|(_, id)| *id == c.id) {
                return if self.agoge_cities().is_empty() {
                    650
                } else {
                    420
                };
            }
            return 0;
        }
        if self.agoge_site() != Some(c.id) {
            return 0;
        }
        let early = self.view().turn * 100 < legatum_core::data::EXPECTED_GAME_TURNS * 25;
        let veteran = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.level >= goals::SPARTA_RETIRE_LEVEL);
        if early && !veteran {
            return 0;
        }
        goals::spec(Faction::Sparta).vp as i32 * 150
    }

    /// Training preference for Sparta military in an Agoge city (spawns at level 2 / +20% strength).
    pub(crate) fn agoge_training_bonus(&self, c: &CityView, unit: legatum_core::UnitKind) -> i32 {
        if self.faction == Faction::Sparta
            && Self::city_has_agoge(c)
            && legatum_core::data::unit_stats(unit).military
        {
            if self.difficulty == legatum_core::AiDifficulty::Hard {
                220
            } else if self.view().actions.retire.is_some() {
                AGOGE_TRAINING_BONUS
            } else {
                0
            }
        } else {
            0
        }
    }

    /// Bring veterans to the nearest Agoge city in the retirement window once enough exist.
    pub(crate) fn gather_veterans(&mut self) {
        let Some(r) = self.view().actions.retire.clone() else {
            return;
        };
        let need = usize::from(r.target.saturating_sub(r.retired));
        let veterans: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.military && u.level >= r.level && u.kind != legatum_core::UnitKind::Scout)
            .collect();
        if need == 0
            || veterans.len() < need
            || !goal_actions::retire_window(
                self.view(),
                self.decisions.goal_open_end > 0,
                self.difficulty == legatum_core::AiDifficulty::Hard,
            )
        {
            return;
        }
        let shrines: Vec<Hex> = self.agoge_cities().iter().map(|c| c.pos).collect();
        if shrines.is_empty() {
            return;
        }
        let mut chosen: Vec<(i32, u8, i32, &UnitView, Hex)> = veterans
            .into_iter()
            .filter(|u| !self.has_acted(u.id))
            .filter_map(|u| {
                let to = shrines
                    .iter()
                    .copied()
                    .filter(|h| self.ctx.reachable(u.pos, *h))
                    .min_by_key(|h| (u.pos.distance(*h), *h))?;
                Some((u.pos.distance(to), u.level, u.hp, u, to))
            })
            .collect();
        chosen.sort_by_key(|(dist, lvl, hp, u, _)| (*dist, *lvl, *hp, u.id));
        let limit = if self.difficulty == legatum_core::AiDifficulty::Hard {
            need
        } else {
            chosen.len()
        };
        for (_, _, _, u, to) in chosen.into_iter().take(limit) {
            if to == u.pos {
                self.mil_dest.insert(to);
                self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            } else {
                self.go_to(u, to);
            }
        }
    }

    // ---------- rivals: punishing a retired army ----------

    /// Denial value of a thin garrison in a Sparta city after Honour the Fallen is done.
    pub(crate) fn retired_army_weakness_value(&self, city: &CityView) -> i32 {
        let v = self.view();
        if v.team_of(city.owner) == v.team
            || !v
                .players
                .iter()
                .any(|p| p.id == city.owner && p.faction == Faction::Sparta && p.faction_goal_done)
        {
            return 0;
        }
        let garrison = v
            .units
            .iter()
            .filter(|u| {
                u.owner == city.owner
                    && u.military
                    && u.kind != legatum_core::UnitKind::Scout
                    && u.pos.distance(city.pos) <= 1
            })
            .count() as i32;
        (RETIRED_FULL_GARRISON - garrison).max(0) * RETIRED_VALUE_PER_MISSING_UNIT
    }

    // ---------- Celts: Call the Wild ----------

    /// The Celts want their camps now: the Wild's 2 VP decide the game (or it is late). While true
    /// they keep one camp in every city and settle nothing new.
    pub(crate) fn wild_wanted(&self) -> bool {
        self.faction == Faction::Celts
            && (self.orders.iter().any(|o| {
                matches!(
                    o,
                    Order::Action {
                        action: legatum_core::orders::Action::CallTheWild,
                    }
                )
            }) || goal_actions::wild_window(
                self.view(),
                self.decisions.goal_open_end > 0,
                &self.decisions,
                self.difficulty == legatum_core::AiDifficulty::Hard,
                goal_actions::queued_instant_age_card_vp(self.view(), &self.orders),
            ))
    }

    /// Whether this empire may found another city without lapsing an active Wild hold.
    pub(crate) fn wild_allows_settling(&self) -> bool {
        // Gene `celts_playbook` part 2: the next call covers a new city, so founding only waits
        // while the goal decides the hold (the new city would lapse it below the target).
        if self.celts_playbook(crate::celts_playbook::WILD) {
            let v = self.view();
            let held = v.faction_goal.as_ref().is_some_and(|g| g.done);
            return !(held && goal_actions::standing(v).is_some_and(|(vp, target)| vp >= target));
        }
        !(self.wild_wanted()
            && self
                .view()
                .actions
                .wild
                .as_ref()
                .is_some_and(|w| w.with_camp > 0))
    }

    /// Rival Celts camp whose clearing denies or blocks Raise the Warbands (+2 VP).
    pub(crate) fn wild_camp_denial(&self, camp: Hex) -> bool {
        let v = self.view();
        let Some(owner) = v.tile(camp).and_then(|t| t.owner) else {
            return false;
        };
        v.team_of(owner) != v.team
            && v.players.iter().any(|p| {
                p.id == owner
                    && p.faction == Faction::Celts
                    && (p.vp_sources.iter().any(
                        |(src, _)| matches!(src, VpSource::FactionGoal { of } if *of == owner),
                    ) || self.wild_goal_near(p))
            })
    }

    /// A Celts empire one camp short of Call the Wild: the camps we know in its territory number at
    /// least its cities less one. Public information only (its cities, tile owners, camps seen).
    fn wild_goal_near(&self, celts: &legatum_core::view::PlayerPublic) -> bool {
        let v = self.view();
        let known = v
            .barbarian_camps
            .iter()
            .filter(|c| v.tile(c.pos).and_then(|t| t.owner) == Some(celts.id))
            .count() as i64;
        celts.cities > 0 && known >= i64::from(celts.cities) - 1
    }

    /// The next step toward a camp in a Celts's land, for a rival taking its 2 VP away: a short
    /// walk of at most `WILD_APPROACH_STEPS` steps by a unit that is healthy enough to fight there.
    pub(crate) fn wild_camp_approach(&self, u: &UnitView, to: Hex) -> Option<Hex> {
        let path = legatum_core::path::find_path(self.movement_map(), u.pos, to, |h| {
            self.ctx
                .move_cost(h)
                .filter(|_| h == to || self.free_tile_for(u, h))
        })?;
        if path.len() as i32 > WILD_APPROACH_STEPS || u.hp < WILD_ARRIVAL_MIN_HP {
            return None;
        }
        path.first().copied()
    }

    /// The city of ours whose territory holds `at`: the city the goal counts a camp there for
    /// (`goals::wild_camp_cities`). The nearest city is not the same: territory is claimed, not
    /// drawn by distance, and clearing a camp on that guess left cities with none.
    pub(crate) fn territory_city(&self, at: Hex) -> Option<legatum_core::CityId> {
        self.ctx
            .own_cities
            .iter()
            .find(|c| c.detail.as_ref().is_some_and(|d| d.territory.contains(&at)))
            .map(|c| c.id)
    }
}

#[cfg(test)]
#[path = "goal_sparta_wild_tests.rs"]
mod tests;
