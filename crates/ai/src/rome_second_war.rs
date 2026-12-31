//! Normal Rome's next open-city war after its first victim.
//! The choice and the assault use only the acting seat's player view.
use crate::plan::{Plan, PlanKind};
use crate::scripted::Planner;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{AiDifficulty, Faction, Order, TeamId, UnitClass, data};

const FIRST_TURN: u32 = 51;
const LAST_TURN: u32 = 100;
const FIT_HP: i32 = 50;
const NEIGHBOUR_RANGE: i32 = 10;
const SOFT_DEFENDERS: usize = 1;
const HIT_HP_AFTER: i32 = 20;
const HIT_MAX_LOSS: u32 = 10;
const STORM_MAX_LOSS: u32 = 25;
const STORM_MIN_DAMAGE: i32 = 40;

impl Planner<'_> {
    pub(crate) fn rome_second_on(&self) -> bool {
        self.conquest_opening_faction()
            && self.difficulty == AiDifficulty::Normal
            && self.view().turn <= LAST_TURN
            && (self.view().turn >= FIRST_TURN
                || (self.conquest_opening_faction()
                    && self.view().turn >= 25
                    && !self.rome_opening_active()
                    && self.campaigns.rome_victim.is_none())
                || self.campaigns.rome_walled_peace_window)
    }

    fn rome_second_fit(&self, unit: &UnitView) -> bool {
        unit.owner == self.view().me
            && data::unit_class(unit.kind) == Some(UnitClass::Melee)
            && unit.hp >= FIT_HP
            && unit.occupation_lock.is_none()
            && self.roman_unit_can_leave(unit)
    }

    fn rome_second_reaches(&self, city: &CityView) -> bool {
        let at_war = self.view().at_war(self.view().me, city.owner);
        self.ctx.own_units.iter().any(|unit| {
            unit.owner == self.view().me
                && data::unit_class(unit.kind) == Some(UnitClass::Melee)
                && unit.occupation_lock.is_none()
                && self.roman_unit_can_leave(unit)
                && (self.ctx.reachable(unit.pos, city.pos)
                    || city
                        .pos
                        .ring(if at_war { 1 } else { 3 })
                        .iter()
                        .any(|tile| {
                            self.ctx.reachable(unit.pos, *tile)
                                && self.view().tile(*tile).is_some_and(|t| {
                                    t.terrain.is_some()
                                        && self.view().passage_allowed(
                                            self.view().me,
                                            unit.kind,
                                            t.owner,
                                        )
                                })
                        }))
        })
    }

    fn rome_second_visible_defenders(&self, city: &CityView) -> usize {
        self.view()
            .units
            .iter()
            .filter(|unit| {
                (unit.owner == city.owner && unit.military && unit.pos.distance(city.pos) <= 4)
                    || crate::analysis::defends_city(self.view(), unit, city)
            })
            .count()
    }

    fn rome_unit_covers_walls(&self, u: &UnitView, walls_level: u8) -> bool {
        legatum_core::forecast::siege_cover(self.view(), u) >= walls_level.max(1)
    }

    fn rome_siege_covers(&self, city: &CityView) -> bool {
        if !self.conquest_opening_faction() || !city.walls {
            return false;
        }
        self.ctx
            .own_units
            .iter()
            .filter(|u| self.rome_second_fit(u) && self.rome_unit_covers_walls(u, city.walls_level))
            .count()
            >= 2
    }

    fn rome_second_soft(&self, city: &CityView) -> bool {
        let v = self.view();
        let at_war = v.at_war(v.me, city.owner);
        let fresh_neighbour = self
            .ctx
            .own_units
            .iter()
            .filter(|unit| self.rome_second_fit(unit))
            .any(|unit| unit.pos.distance(city.pos) <= NEIGHBOUR_RANGE)
            && self.rome_second_visible_defenders(city) <= SOFT_DEFENDERS;
        !city.owner.is_barbarian()
            && !v.same_team(v.me, city.owner)
            && (!city.walls || self.rome_siege_covers(city))
            && (at_war
                || (fresh_neighbour
                    && crate::opportunity::legal_declaration(v, v.team_of(city.owner))))
            && self.rome_second_reaches(city)
    }

    fn rome_second_score(&self, city: &CityView) -> (bool, bool, i32, legatum_core::CityId) {
        let v = self.view();
        let faction = v.faction_of(city.owner);
        let visible_military = self.rome_second_visible_defenders(city) as i32;
        let known_cities = v
            .cities
            .iter()
            .filter(|other| other.owner == city.owner)
            .count() as i32;
        let distance = self
            .ctx
            .own_units
            .iter()
            .filter(|unit| self.rome_second_fit(unit))
            .map(|unit| unit.pos.distance(city.pos))
            .min()
            .unwrap_or(i32::MAX / 4);
        let preferred = if self.faction == Faction::Rome {
            matches!(
                faction,
                Faction::Athens | Faction::Aztecs | Faction::Germany | Faction::Switzerland
            )
        } else {
            matches!(
                faction,
                Faction::Athens | Faction::India | Faction::Switzerland
            )
        };
        let colony_bonus =
            6 * i32::from(self.faction == Faction::Rome && !city.is_capital && !city.walls);
        (
            faction == Faction::Sparta,
            faction == Faction::Mongols,
            distance + 4 * visible_military + 2 * known_cities + 5 * i32::from(city.walls_building)
                - 3 * i32::from(preferred)
                - colony_bonus,
            city.id,
        )
    }

    pub(crate) fn choose_rome_second_war(&mut self) {
        if let Some(victim) = self.campaigns.rome_victim {
            let team = self.view().team_of(victim);
            if self.rome_walled_peace(team) || self.rome_walled_no_siege_peace(team) {
                self.campaigns.rome_walled_peace_window = true;
            }
        }
        if !self.rome_second_on() {
            return;
        }
        if self.active_plan_targets_rival_hold() {
            self.campaigns.rome_second_target = None;
            self.campaigns.rome_second_enemy = None;
            return;
        }
        let v = self.view();
        let fit = self
            .ctx
            .own_units
            .iter()
            .filter(|unit| self.rome_second_fit(unit))
            .count();
        let soft: Vec<_> = v
            .cities
            .iter()
            .filter(|city| {
                self.rome_second_soft(city) && !self.rome_override_blocked_by_rival_hold(city)
            })
            .collect();
        // Finish a reachable open city of the opening victim first (Normal Rome hands it here post-T50).
        let victim_open = self.campaigns.rome_victim.and_then(|victim| {
            v.players
                .iter()
                .any(|p| p.id == victim && p.alive)
                .then(|| {
                    soft.iter()
                        .copied()
                        .filter(|city| city.owner == victim)
                        .min_by_key(|city| self.rome_second_score(city))
                })
                .flatten()
        });
        if victim_open.is_some() && (self.faction != Faction::Rome || self.rome_opening_active()) {
            self.campaigns.rome_second_target = None;
            self.campaigns.rome_second_enemy = None;
            return;
        }
        let unfinished_victim = (self.faction == Faction::Rome)
            .then_some(victim_open)
            .flatten();
        let soft_colony = (self.faction == Faction::Rome && fit >= 3)
            .then(|| {
                soft.iter()
                    .copied()
                    .filter(|city| !city.is_capital && !city.walls)
                    .min_by_key(|city| self.rome_second_score(city))
            })
            .flatten();
        if fit < 4
            && soft_colony.is_none()
            && self.campaigns.rome_second_enemy.is_none()
            && unfinished_victim.is_none()
        {
            return;
        }
        let prior_enemy = self.campaigns.rome_second_enemy;
        let committed = unfinished_victim.or_else(|| {
            soft.iter()
                .copied()
                .filter(|city| prior_enemy == Some(v.team_of(city.owner)))
                .min_by_key(|city| self.rome_second_score(city))
        });
        let chosen = if fit >= 4 {
            committed
                .or_else(|| {
                    soft.iter()
                        .copied()
                        .filter(|city| v.at_war(v.me, city.owner))
                        .min_by_key(|city| self.rome_second_score(city))
                })
                .or_else(|| {
                    soft.iter()
                        .copied()
                        .min_by_key(|city| self.rome_second_score(city))
                })
        } else {
            committed.or(soft_colony)
        };
        let Some(city) = chosen else {
            self.campaigns.rome_second_target = None;
            self.campaigns.rome_second_enemy = None;
            return;
        };
        if self.faction == Faction::Rome
            && !v.at_war(v.me, city.owner)
            && self.ctx.own_cities.len() <= 3
            && self.ctx.own_units.iter().any(|u| {
                data::unit_class(u.kind) == Some(UnitClass::Melee)
                    && u.level >= 1
                    && u.occupation_lock.is_none()
                    && (u.hp < data::UNIT_HP || self.campaigns.rome_found_sites.contains_key(&u.id))
            })
        {
            self.campaigns.rome_second_target = None;
            self.campaigns.rome_second_enemy = None;
            return;
        }
        let enemy = v.team_of(city.owner);
        let kind = PlanKind::Campaign {
            against: enemy,
            target: city.id,
        };
        let start = self
            .campaigns
            .plan
            .active
            .as_ref()
            .filter(|plan| plan.kind == kind)
            .map_or(v.turn, |plan| plan.start_turn);
        self.campaigns.rome_second_target = Some(city.id);
        self.campaigns.rome_second_enemy = Some(enemy);
        if self
            .campaigns
            .active
            .as_ref()
            .is_some_and(|active| active.target != city.id)
        {
            self.campaigns.active = None;
        }
        self.campaign_withdraw.clear();
        self.campaigns.plan.active = Some(Plan {
            kind,
            start_turn: start,
            review_turn: v.turn + 1,
            reserve: 0,
            value: 0,
            terms: vec![("Roman second war".into(), 0)],
            breach: false,
            misses: 0,
        });
    }

    fn rome_second_city(&self) -> Option<&CityView> {
        let target = self.campaigns.rome_second_target?;
        self.view().cities.iter().find(|city| {
            city.id == target
                && (!city.walls || self.rome_siege_covers(city))
                && Some(self.view().team_of(city.owner)) == self.campaigns.rome_second_enemy
        })
    }

    pub(crate) fn rome_second_declaration(&self) -> Option<Order> {
        let city = self.rome_second_city()?;
        let v = self.view();
        let against = v.team_of(city.owner);
        if v.teams_at_war(v.team, against) {
            return None;
        }
        // The army marches up at Peace first: a war declared from afar only warns the victim,
        // and calls in its allies, for no attack.
        let staged = self
            .ctx
            .own_units
            .iter()
            .filter(|unit| {
                self.rome_second_fit(unit)
                    && unit.pos.distance(city.pos) <= 4
                    && (!city.walls || self.rome_unit_covers_walls(unit, city.walls_level))
            })
            .count();
        if staged < 2 {
            return None;
        }
        v.diplomacy
            .actions
            .iter()
            .find(|action| {
                action.blocked_reason.is_none()
                    && action.order
                        == Order::DeclareWar {
                            against,
                            breach: false,
                        }
            })
            .map(|action| action.order.clone())
    }

    pub(crate) fn rome_second_refuses_peace(&self, against: TeamId) -> bool {
        self.rome_second_on()
            && self.campaigns.rome_second_enemy == Some(against)
            && self
                .rome_second_city()
                .is_some_and(|city| self.rome_second_reaches(city))
    }

    pub(crate) fn rome_second_assault(&mut self, army: &[&UnitView]) {
        if !self.rome_second_on() {
            return;
        }
        let Some(city) = self.rome_second_city() else {
            return;
        };
        let (pos, hp, owner, visible, walled, walls_level) = (
            city.pos,
            city.hp,
            city.owner,
            city.visible,
            city.walls,
            city.walls_level,
        );
        if !visible || !self.view().at_war(self.view().me, owner) {
            return;
        }
        let mut wing: Vec<_> = self
            .free(army)
            .into_iter()
            .filter(|unit| {
                data::unit_class(unit.kind) == Some(UnitClass::Melee)
                    && unit.occupation_lock.is_none()
                    && self.roman_unit_can_leave(unit)
                    && !self.last_garrison_under_attack(unit)
                    && (!walled || hp <= 0 || self.rome_unit_covers_walls(unit, walls_level))
                    && unit.pos.distance(pos) <= unit.max_moves.max(1)
                    && self.reaches_this_turn(unit, pos)
            })
            .filter_map(|unit| {
                let forecast = self.melee_forecast(unit, pos)?;
                let hit_hp_after = if self.faction == Faction::Rome {
                    if unit.level >= 1 && self.rome_wants_more_cities() {
                        50
                    } else {
                        35
                    }
                } else {
                    HIT_HP_AFTER
                };
                let fit = if hp > 0 {
                    forecast.loss_chance <= HIT_MAX_LOSS
                        && unit.hp - forecast.expected_damage_to_attacker >= hit_hp_after
                } else {
                    forecast.loss_chance <= STORM_MAX_LOSS
                };
                fit.then_some((
                    unit.id,
                    forecast.win_chance,
                    forecast.loss_chance,
                    forecast.expected_damage_to_defender,
                    forecast.expected_damage_to_attacker,
                ))
            })
            .collect();
        let garrisoned = self
            .view()
            .units
            .iter()
            .any(|unit| crate::analysis::defends_city(self.view(), unit, city));
        if self.faction == Faction::Rome && hp > 40 && wing.len() == 1 && wing[0].4 > 15 {
            return;
        }
        // Synchronized wave assault: avoid trickling 1-2 melee into a healthy city when an
        // unassigned, covering reinforcement can reach a free ring-1 staging hex this turn
        // (inherently bounded to 1 turn and sharing `march_rome_second_war`'s eligibility/route).
        if self.faction == Faction::Rome && hp > 50 && wing.len() < 3 {
            let wing_ids: Vec<_> = wing.iter().map(|(id, _, _, _, _)| *id).collect();
            let joining_soon = self.free(army).into_iter().any(|u| {
                !wing_ids.contains(&u.id)
                    && self.rome_second_fit(u)
                    && !self.last_garrison_under_attack(u)
                    && (!walled || self.rome_unit_covers_walls(u, walls_level))
                    && u.pos.distance(pos) > 1
                    && u.pos.distance(pos) <= 3
                    && self
                        .rome_second_march_spot(u, pos, 1)
                        .is_some_and(|spot| self.reaches_this_turn(u, spot))
            });
            if joining_soon {
                return;
            }
        }
        if hp == 0
            && garrisoned
            && wing.iter().map(|(_, _, _, damage, _)| damage).sum::<i32>() < STORM_MIN_DAMAGE
            && !wing.iter().any(|(_, win, _, _, _)| *win >= 50)
        {
            return;
        }
        wing.sort_by_key(|(id, win, loss, _, _)| (std::cmp::Reverse(*win), *loss, *id));
        for (id, _, _, _, _) in wing {
            self.unit_order(id, Order::MoveUnit { unit: id, to: pos });
        }
    }

    fn rome_second_march_spot(
        &self,
        unit: &UnitView,
        target: legatum_core::Hex,
        radius: i32,
    ) -> Option<legatum_core::Hex> {
        target
            .ring(radius)
            .into_iter()
            .filter(|tile| {
                self.ctx.reachable(unit.pos, *tile)
                    && self.free_tile_for(unit, *tile)
                    && self.view().tile(*tile).is_some_and(|t| {
                        t.terrain.is_some()
                            && self
                                .view()
                                .passage_allowed(self.view().me, unit.kind, t.owner)
                    })
            })
            .min_by_key(|tile| (unit.pos.distance(*tile), *tile))
    }

    pub(crate) fn march_rome_second_war(&mut self, army: &[&UnitView]) {
        if !self.rome_second_on() {
            return;
        }
        let Some(city) = self.rome_second_city() else {
            return;
        };
        let target = city.pos;
        let radius = if self.view().at_war(self.view().me, city.owner) {
            1
        } else {
            3
        };
        for unit in self.free(army) {
            if !self.rome_second_fit(unit) || self.last_garrison_under_attack(unit) {
                continue;
            }
            if unit.pos.distance(target) <= radius {
                continue;
            }
            if let Some(spot) = self.rome_second_march_spot(unit, target, radius) {
                self.go_to(unit, spot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off, planner};
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    use legatum_core::{CityId, PlayerId, PlayerView, TeamId, UnitKind};

    fn view() -> PlayerView {
        let mut v = ViewBuilder::new(30, 20)
            .faction(Faction::Rome)
            .city(1, ME, off(5, 8), 3)
            .city(2, PlayerId(2), off(12, 8), 3)
            .city(3, PlayerId(3), off(10, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(7, 7))
            .unit(2, ME, UnitKind::Spearman, off(7, 8))
            .unit(3, ME, UnitKind::Spearman, off(7, 9))
            .unit(4, ME, UnitKind::Spearman, off(6, 8))
            .build();
        v.turn = 60;
        v.players[2].faction = Faction::Switzerland;
        v.players[3].faction = Faction::Sparta;
        v.diplomacy.legacy = false;
        for team in [TeamId(2), TeamId(3)] {
            v.diplomacy.actions.push(DiplomaticAction {
                new_wars: vec![],
                calls: vec![],
                also_agree: vec![],
                order: Order::DeclareWar {
                    against: team,
                    breach: false,
                },
                effective_turn: v.turn,
                cost: 0,
                blocked_reason: None,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
            });
        }
        v
    }

    #[test]
    fn second_war_uses_four_fit_melee_and_defers_sparta() {
        let mut v = view();
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, Some(CityId(2)));
        // Units are 5 hexes away: Rome stages before declaring war.
        assert_eq!(p.rome_second_declaration(), None);
        for id in [1, 2] {
            v.units.iter_mut().find(|u| u.id.0 == id).unwrap().pos = off(9, 8);
        }
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, Some(CityId(2)));
        assert_eq!(
            p.rome_second_declaration(),
            Some(Order::DeclareWar {
                against: TeamId(2),
                breach: false,
            })
        );
        let mut v = view();
        v.units.retain(|unit| unit.id.0 != 4);
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, None);
    }

    #[test]
    fn a_fresh_war_requires_a_lightly_defended_city() {
        let mut v = view();
        for (id, pos) in [(5, off(11, 8)), (6, off(12, 9))] {
            let mut unit = v.units[0].clone();
            unit.id = legatum_core::UnitId(id);
            unit.owner = PlayerId(2);
            unit.pos = pos;
            v.units.push(unit);
        }
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, Some(CityId(3)));
    }

    #[test]
    fn an_open_city_of_the_second_enemy_blocks_peace() {
        let mut v = view();
        v.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert!(p.rome_second_refuses_peace(TeamId(2)));
        assert!(!p.rome_second_refuses_peace(TeamId(3)));
        let memory = p.campaigns.clone();
        v.units.retain(|unit| unit.id.0 != 4);
        let mut continued = planner(&v, 9);
        continued.difficulty = AiDifficulty::Normal;
        continued.campaigns = memory;
        continued.choose_rome_second_war();
        assert!(continued.rome_second_refuses_peace(TeamId(2)));
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .walls = true;
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.choose_rome_second_war();
        assert!(!p.rome_second_refuses_peace(TeamId(2)));
    }

    #[test]
    fn turn_51_hands_unfinished_opening_victim_to_second_war() {
        let mut v = view();
        v.turn = 51;
        // Leave only 2 fit melee (below the 4-unit fresh-war threshold) at war with the opening victim.
        v.units.retain(|u| u.id.0 <= 2);
        v.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::War,
            effective_turn: 20,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.rome_opening_finish = 1;
        p.campaigns.rome_victim = Some(PlayerId(2));
        p.choose_rome_opening();
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, Some(CityId(2)));
        assert_eq!(p.campaigns.rome_second_enemy, Some(TeamId(2)));
        assert!(p.rome_second_refuses_peace(TeamId(2)));
    }

    /// Playtest 2026-12-27: Normal Sparta, at War with a neighbour, declared on a new open colony
    /// nine hexes from its nearest city, never attacked it, and made Peace four turns later.
    #[test]
    fn sparta_marches_to_a_far_colony_before_declaring() {
        let mut v = view();
        v.players[0].faction = Faction::Sparta;
        v.cities.retain(|c| c.id != CityId(3));
        v.cities[1].pos = off(15, 8);
        v.cities[1].population = 1;
        let plan = |v: &PlayerView| {
            let mut p = planner(v, 9);
            p.difficulty = AiDifficulty::Normal;
            p.choose_rome_second_war();
            assert_eq!(p.campaigns.rome_second_target, Some(CityId(2)));
            p.plan_diplomacy();
            let declared = p
                .orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. }));
            p.orders.clear();
            let army: Vec<_> = v.units.iter().collect();
            p.march_rome_second_war(&army);
            (declared, p.orders.len())
        };
        let (declared, marching) = plan(&v);
        assert!(!declared, "no unit is within four hexes of the colony");
        assert!(marching > 0, "the army marches up at Peace instead");
        v.units[0].pos = off(12, 8);
        assert!(!plan(&v).0, "one unit is not an assault");
        v.units[1].pos = off(12, 9);
        assert!(
            plan(&v).0,
            "two at the door: the opportunistic war still opens"
        );
    }

    #[test]
    fn sparta_still_defers_living_opening_victim_at_turn_51() {
        let mut v = view();
        v.turn = 51;
        v.players[0].faction = Faction::Sparta;
        v.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::War,
            effective_turn: 20,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p = planner(&v, 9);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.rome_opening_finish = 1;
        p.campaigns.rome_victim = Some(PlayerId(2));
        p.choose_rome_opening();
        p.choose_rome_second_war();
        assert_eq!(p.campaigns.rome_second_target, None);
        assert_eq!(p.campaigns.rome_second_enemy, None);
    }

    #[test]
    fn mixed_builtin_and_bought_siege_uses_core_siege_cover_for_target_staging_and_assault() {
        // CityId(3) is a level-2 walled city. Unit 1 is built-in Siege Infantry (covers tier 3
        // even without Siege tech), Unit 2 is a bought-Siege Legionary (covers tier 1 with
        // Mathematics, tier 2 with Engineering), and Unit 3 is an uncovered Spearman.
        let mut v = view();
        v.turn = 60;
        v.cities.retain(|c| c.id != CityId(2));
        let target = v.cities.iter_mut().find(|c| c.id == CityId(3)).unwrap();
        target.walls = true;
        target.walls_level = 2;
        target.visible = true;
        let tpos = target.pos;
        v.units.clear();
        let make_unit = |id: u32, kind: UnitKind, pos: legatum_core::Hex, siege: bool| {
            let mut b = crate::fixture::ViewBuilder::new(2, 2)
                .unit(id, legatum_core::PlayerId(0), kind, pos)
                .build();
            let mut u = b.units.pop().unwrap();
            u.siege = siege;
            u
        };
        let adj1 = legatum_core::Hex::new(tpos.q - 1, tpos.r);
        let adj2 = legatum_core::Hex::new(tpos.q, tpos.r - 1);
        let adj3 = legatum_core::Hex::new(tpos.q + 1, tpos.r);
        let far = legatum_core::Hex::new(tpos.q - 2, tpos.r);
        v.units.push(make_unit(1, UnitKind::Infantry, adj1, false));
        v.units.push(make_unit(2, UnitKind::Phalangite, adj2, true));
        v.units.push(make_unit(3, UnitKind::Spearman, adj3, false));
        v.units.push(make_unit(4, UnitKind::Spearman, far, false));
        v.research.known = vec![legatum_core::TechId::Mathematics];

        // With only Mathematics, bought Siege is tier 1 (< walls_level 2), so only Infantry
        // covers the city (1 < 2) -> target must be rejected.
        let mut p_low = planner(&v, 9);
        p_low.difficulty = AiDifficulty::Normal;
        p_low.choose_rome_second_war();
        assert_eq!(
            p_low.campaigns.rome_second_target, None,
            "tier-1 bought Siege must not satisfy level-2 walls"
        );

        // With Machinery known, bought Siege reaches tier 2, so the mixed force (built-in
        // Infantry + bought-Siege Legionary) covers level-2 walls for target selection and staging.
        v.research.known.push(legatum_core::TechId::Machinery);
        let mut p_ok = planner(&v, 9);
        p_ok.difficulty = AiDifficulty::Normal;
        p_ok.choose_rome_second_war();
        assert_eq!(p_ok.campaigns.rome_second_target, Some(CityId(3)));
        assert!(
            matches!(
                p_ok.rome_second_declaration(),
                Some(Order::DeclareWar {
                    against: TeamId(3),
                    breach: false
                })
            ),
            "two covering units (built-in + bought) staged within 4 hexes should declare"
        );

        // Move bought-Siege unit 2 out of staging range (dist > 4): only 1 covering unit remains
        // staged even though uncovered Spearman unit 3 is adjacent -> declaration must wait.
        v.units
            .iter_mut()
            .find(|u| u.id == legatum_core::UnitId(2))
            .unwrap()
            .pos = legatum_core::Hex::new(tpos.q - 6, tpos.r);
        let mut p_wait = planner(&v, 9);
        p_wait.difficulty = AiDifficulty::Normal;
        p_wait.choose_rome_second_war();
        assert_eq!(p_wait.campaigns.rome_second_target, Some(CityId(3)));
        assert_eq!(
            p_wait.rome_second_declaration(),
            None,
            "uncovered adjacent unit must not satisfy walled staging"
        );

        // At war with all three adjacent, assault orders only the two covering units (1 and 2),
        // skipping the uncovered Spearman (3).
        v.units
            .iter_mut()
            .find(|u| u.id == legatum_core::UnitId(2))
            .unwrap()
            .pos = adj2;
        v.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(3),
            state: RelationState::War,
            effective_turn: 59,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p_war = planner(&v, 9);
        p_war.difficulty = AiDifficulty::Normal;
        p_war.campaigns.rome_second_enemy = Some(TeamId(3));
        p_war.choose_rome_second_war();
        let army: Vec<_> = p_war.ctx.own_units.clone();
        p_war.rome_second_assault(&army);
        let attackers: Vec<u32> = p_war
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } if *to == tpos => Some(unit.0),
                _ => None,
            })
            .collect();
        assert!(
            attackers.contains(&1) && attackers.contains(&2),
            "both covering units (built-in + bought) should assault: {:?}",
            attackers
        );
        assert!(
            !attackers.contains(&3),
            "uncovered Spearman must not assault level-2 walled city: {:?}",
            attackers
        );
    }

    #[test]
    fn synchronized_wave_holds_when_third_melee_is_one_turn_away_and_strikes_together() {
        let mut v = view();
        v.turn = 60;
        v.cities.retain(|c| c.id != CityId(2));
        let target = v.cities.iter_mut().find(|c| c.id == CityId(3)).unwrap();
        target.walls = false;
        target.visible = true;
        target.hp = 100;
        let tpos = target.pos;
        let tidx = v.index(tpos).unwrap();
        v.tiles[tidx].visible = true;
        v.units.clear();
        let make_unit = |id: u32, pos: legatum_core::Hex| {
            let mut b = crate::fixture::ViewBuilder::new(2, 2)
                .unit(id, legatum_core::PlayerId(0), UnitKind::Phalangite, pos)
                .build();
            b.units.pop().unwrap()
        };
        v.units
            .push(make_unit(1, legatum_core::Hex::new(tpos.q - 1, tpos.r)));
        v.units
            .push(make_unit(2, legatum_core::Hex::new(tpos.q, tpos.r - 1)));
        // 3rd Legionary is 3 hexes south with a free ring-1 staging hex 2 moves away (reachable
        // this turn, cannot hit the city itself until next turn); 4th is 5 hexes away.
        v.units
            .push(make_unit(3, legatum_core::Hex::new(tpos.q, tpos.r + 3)));
        v.units
            .push(make_unit(4, legatum_core::Hex::new(tpos.q - 5, tpos.r)));
        v.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(3),
            state: RelationState::War,
            effective_turn: 58,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });

        let mut p_hold = planner(&v, 9);
        p_hold.difficulty = AiDifficulty::Normal;
        p_hold.campaigns.rome_second_enemy = Some(TeamId(3));
        p_hold.choose_rome_second_war();
        let army: Vec<_> = p_hold.ctx.own_units.clone();
        p_hold.rome_second_assault(&army);
        assert!(
            p_hold.orders.is_empty(),
            "2 adjacent Legionaries should hold 1 turn when a 3rd is 3 hexes away: {:?}",
            p_hold.orders
        );

        // Once the 3rd Legionary moves within reach (adjacent), all 3 strike together.
        v.units
            .iter_mut()
            .find(|u| u.id == legatum_core::UnitId(3))
            .unwrap()
            .pos = legatum_core::Hex::new(tpos.q + 1, tpos.r);
        let mut p_strike = planner(&v, 9);
        p_strike.difficulty = AiDifficulty::Normal;
        p_strike.campaigns.rome_second_enemy = Some(TeamId(3));
        p_strike.choose_rome_second_war();
        let army: Vec<_> = p_strike.ctx.own_units.clone();
        p_strike.rome_second_assault(&army);
        assert_eq!(
            p_strike.orders.len(),
            3,
            "all 3 adjacent Legionaries should strike together: {:?}",
            p_strike.orders
        );

        // Blocked-reinforcement case: put unit 3 back 3 hexes south, surrounded by impassable
        // Mountains so it has no legal route to any ring-1 staging hex -> the 2 adjacent
        // Legionaries must strike immediately instead of stalling.
        let isolated = legatum_core::Hex::new(tpos.q, tpos.r + 3);
        v.units
            .iter_mut()
            .find(|u| u.id == legatum_core::UnitId(3))
            .unwrap()
            .pos = isolated;
        for ring_hex in isolated.ring(1) {
            if let Some(idx) = v.index(ring_hex) {
                v.tiles[idx].terrain = Some(legatum_core::Terrain::Mountains);
            }
        }
        let mut p_blocked = planner(&v, 9);
        p_blocked.difficulty = AiDifficulty::Normal;
        p_blocked.campaigns.rome_second_enemy = Some(TeamId(3));
        p_blocked.choose_rome_second_war();
        let army: Vec<_> = p_blocked.ctx.own_units.clone();
        p_blocked.rome_second_assault(&army);
        assert_eq!(
            p_blocked.orders.len(),
            2,
            "impassably blocked reinforcement must not stall the 2 adjacent Legionaries: {:?}",
            p_blocked.orders
        );
    }

    #[test]
    fn normal_rome_defers_new_second_war_while_unlocked_veteran_waits_at_small_empire() {
        let mut v = view();
        v.units[0].level = 1;
        v.units[0].hp = 60;
        let mut p_wait = planner(&v, 9);
        p_wait.difficulty = AiDifficulty::Normal;
        p_wait.choose_rome_second_war();
        assert_eq!(
            p_wait.campaigns.rome_second_target, None,
            "Normal Rome at <=3 cities should let an unlocked veteran heal/found before a new war"
        );

        // A full-health level-1 veteran with no active founding site (e.g. a garrison or no
        // viable site) must NOT block opening a new second war.
        v.units[0].hp = data::UNIT_HP;
        let mut p_full_no_site = planner(&v, 9);
        p_full_no_site.difficulty = AiDifficulty::Normal;
        p_full_no_site.choose_rome_second_war();
        assert_eq!(
            p_full_no_site.campaigns.rome_second_target,
            Some(CityId(2)),
            "full-health veteran with no founding site must not stall new second wars"
        );

        // Once committed to a founding site, a full-health veteran does defer a new war.
        let mut p_full_committed = planner(&v, 9);
        p_full_committed.difficulty = AiDifficulty::Normal;
        p_full_committed
            .campaigns
            .rome_found_sites
            .insert(v.units[0].id, off(4, 8));
        p_full_committed.choose_rome_second_war();
        assert_eq!(p_full_committed.campaigns.rome_second_target, None);

        v.units[0].level = 0;
        let mut p_go = planner(&v, 9);
        p_go.difficulty = AiDifficulty::Normal;
        p_go.choose_rome_second_war();
        assert_eq!(p_go.campaigns.rome_second_target, Some(CityId(2)));
    }
}
