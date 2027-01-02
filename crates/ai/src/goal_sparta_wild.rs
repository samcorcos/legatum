//! Faction-goal decisions for Sparta's Honour the Fallen and the Celts' Call the Wild (fogged view).

use crate::goal_actions;
use crate::scripted::Planner;
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{BuildingKind, CityId, Faction, Hex, Order, UnitId, data, goals};

/// Garrison expected for a retired Sparta army, and denial value per missing defender.
const RETIRED_FULL_GARRISON: i32 = 3;
const RETIRED_VALUE_PER_MISSING_UNIT: i32 = 45;
/// Production preference for a military unit in an Agoge city while Honour the Fallen is open.
const AGOGE_TRAINING_BONUS: i32 = 60;
/// A rival goes this much farther for a camp whose clearing undoes a Celts empire's Raise the Warbands.
pub(crate) const DENIAL_CAMP_RANGE: i32 = 4;
/// The longest walk to a Celts's camp, and the health a unit must have to go.
const WILD_APPROACH_STEPS: i32 = 8;
const WILD_ARRIVAL_MIN_HP: i32 = 40;

/// XP a soldier earns in a turn: attacking a city at War gives [`data::XP_CITY_ATTACK`], with
/// some turns lost to marching and healing; at Peace only the odd Barbarian comes near.
const STUDENT_XP_AT_WAR: i32 = 2;
const STUDENT_XP_AT_PEACE_PER_TEN_TURNS: i32 = 3;
/// Turns to walk home to an Agoge, and to build one first.
const RETIRE_WALK_TURNS: i32 = 5;
const AGOGE_BUILD_TURNS: i32 = 10;

fn soldier(u: &UnitView) -> bool {
    let stats = data::unit_stats(u.kind);
    stats.military && u.kind != legatum_core::UnitKind::Scout && !data::is_aircraft(u.kind)
}

/// The soldiers nearest to being the veterans Sparta still owes, most experienced first. Only
/// units one level short or better count: an Agoge trains new ones to that level.
pub(crate) fn students(v: &PlayerView, skip: impl Fn(UnitId) -> bool) -> Vec<&UnitView> {
    let Some(r) = v.actions.retire.as_ref() else {
        return Vec::new();
    };
    let mut out: Vec<&UnitView> = v
        .units
        .iter()
        .filter(|u| u.owner == v.me && soldier(u) && u.level + 1 >= r.level && !skip(u.id))
        .collect();
    out.sort_by_key(|u| (std::cmp::Reverse((u.level >= r.level, u.xp)), u.id));
    out.truncate(usize::from(r.target.saturating_sub(r.retired)));
    out
}

/// Turns until Sparta can have retired the veterans it owes.
pub(crate) fn retire_turns(v: &PlayerView, skip: impl Fn(UnitId) -> bool) -> Option<i32> {
    let r = v.actions.retire.as_ref()?;
    let owed = usize::from(r.target.saturating_sub(r.retired));
    let level_xp = |level: u8| data::PROMOTION_XP[usize::from(level) - 1];
    let (goal, start) = (level_xp(r.level), level_xp(r.level - 1));
    let at_war = v
        .players
        .iter()
        .any(|p| p.alive && !p.id.is_barbarian() && v.at_war(v.me, p.id));
    let train = |xp: i32| {
        let missing = (goal - xp).max(0);
        if at_war {
            missing / STUDENT_XP_AT_WAR
        } else {
            missing * 10 / STUDENT_XP_AT_PEACE_PER_TEN_TURNS
        }
    };
    let build = if r.shrines.is_empty() {
        AGOGE_BUILD_TURNS
    } else {
        0
    };
    // They train side by side, so the last of them sets the time. One still to be recruited
    // starts at the Agoge's level, once there is an Agoge.
    let class = students(v, skip);
    let recruit = if class.len() < owed {
        build + train(start)
    } else {
        0
    };
    let last = class
        .iter()
        .filter(|u| u.level < r.level)
        .map(|u| train(u.xp.map_or(start, |xp| xp as i32)))
        .max()
        .unwrap_or(0);
    Some(RETIRE_WALK_TURNS + last.max(build).max(recruit))
}

impl Planner<'_> {
    // ---------- Sparta: Honour the Veterans ----------

    fn city_has_agoge(c: &CityView) -> bool {
        c.detail
            .as_ref()
            .is_some_and(|d| data::has_building(&d.buildings, BuildingKind::Agoge))
    }

    /// Own cities with an Agoge standing.
    pub(crate) fn agoge_cities(&self) -> Vec<&CityView> {
        self.titled_cities()
            .filter(|c| Self::city_has_agoge(c))
            .collect()
    }

    fn agoge_candidates(&self) -> Vec<CityId> {
        let mut ranked: Vec<_> = self
            .titled_cities()
            .filter_map(|c| {
                let d = c.detail.as_ref().filter(|d| d.resistance <= 0)?;
                Some((std::cmp::Reverse(d.yields.total.production), c.id))
            })
            .collect();
        ranked.sort();
        ranked.into_iter().map(|(_, id)| id).collect()
    }

    /// Best non-resisting city for Sparta's Agoge (highest Production), or None once planned/done.
    pub(crate) fn agoge_site(&self) -> Option<CityId> {
        (self.faction == Faction::Sparta
            && self.view().actions.retire.is_some()
            && !self.agoge_planned())
        .then(|| self.agoge_candidates().into_iter().next())
        .flatten()
    }

    /// An Agoge stands or is being built anywhere in the empire.
    fn agoge_planned(&self) -> bool {
        let agoge = legatum_core::ProductionItem::Building {
            building: BuildingKind::Agoge,
        };
        self.titled_cities().any(|c| {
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

    /// Production value of the Agoge in `c` (Normal Sparta builds in its top 2 Prod hubs for L2 units).
    pub(crate) fn agoge_value(&self, c: &CityView) -> i32 {
        if self.difficulty == legatum_core::AiDifficulty::Normal
            && self.faction == Faction::Sparta
            && !Self::city_has_agoge(c)
            && self
                .agoge_candidates()
                .into_iter()
                .take(2)
                .any(|id| id == c.id)
        {
            return if self.agoge_cities().is_empty() {
                650
            } else {
                420
            };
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
        goal_actions::GREAT_DEED_WEIGHT as i32 * 150
    }

    /// Training preference for Sparta military in an Agoge city (spawns at level 2 / +20% strength).
    pub(crate) fn agoge_training_bonus(&self, c: &CityView, unit: legatum_core::UnitKind) -> i32 {
        if self.faction != Faction::Sparta
            || !Self::city_has_agoge(c)
            || !legatum_core::data::unit_stats(unit).military
        {
            return 0;
        }
        if self.difficulty == legatum_core::AiDifficulty::Normal {
            220
        } else {
            i32::from(self.view().actions.retire.is_some()) * AGOGE_TRAINING_BONUS
        }
    }

    /// Bring veterans to the nearest Agoge city in the retirement window: each as he qualifies
    /// when the rest are in training, otherwise once enough exist.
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
            .filter(|u| {
                u.military
                    && u.level >= r.level
                    && u.kind != legatum_core::UnitKind::Scout
                    && !self.unit_protected_by_allocation(u.id)
            })
            .collect();
        let normal = self.difficulty == legatum_core::AiDifficulty::Normal;
        let skip = |id| self.unit_protected_by_allocation(id);
        if need == 0
            || !goal_actions::enough_to_retire(self.view(), veterans.len(), need, skip)
            || !goal_actions::retire_window(self.view(), normal)
        {
            return;
        }
        let shrines: Vec<Hex> = self.agoge_cities().iter().map(|c| c.pos).collect();
        if shrines.is_empty() {
            return;
        }
        let mut chosen: Vec<_> = veterans
            .into_iter()
            .filter(|u| !self.has_acted(u.id))
            .filter_map(|u| {
                let to = shrines
                    .iter()
                    .copied()
                    .filter(|h| self.ctx.reachable(u.pos, *h))
                    .min_by_key(|h| (u.pos.distance(*h), *h))?;
                Some(((u.pos.distance(to), u.level, u.hp, u.id), u, to))
            })
            .collect();
        if normal {
            chosen.sort_by_key(|(k, _, _)| *k);
            chosen.truncate(need);
        }
        for (_, u, to) in chosen {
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

    /// The Celts want their camps now: the Wild decides the game (or it is late). While true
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
                &self.decisions,
                self.difficulty == legatum_core::AiDifficulty::Normal,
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

    /// Rival Celts camp whose clearing denies or blocks Raise the Warbands, or leaves the Celts a
    /// place less to hire soldiers.
    pub(crate) fn wild_camp_denial(&self, camp: Hex) -> bool {
        let v = self.view();
        if crate::hire::arms_a_rival(v, camp) {
            return true;
        }
        let Some(owner) = v.tile(camp).and_then(|t| t.owner) else {
            return false;
        };
        v.team_of(owner) != v.team
            && v.players
                .iter()
                .any(|p| p.id == owner && p.faction == Faction::Celts && self.wild_goal_near(p))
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

    /// The next step toward a camp in a Celts's land, for a rival undoing the deed: a short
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
