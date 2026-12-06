//! Gene `siege_stance`: storm or siege each visible enemy city at war, priced by the strike
//! forecast and the shooters' expected damage.

use super::*;
use legatum_core::{AiDifficulty, UnitId};

impl Planner<'_> {
    /// Gene `siege_stance`, the round-2 stances as a valuation. For each visible enemy city at
    /// war, with our free units near it:
    /// - **storm** when the strike forecast (`forecast_siege`, the free units only) takes the
    ///   city and its expected Production lost is below the city's value (400 + 80 per
    ///   population): every unit of the force hits the city, shooters from range, melee
    ///   charging it when they reach it and closing in otherwise;
    /// - else **siege** when those shooters and our aircraft zero it within the gene's turns
    ///   at their expected damage: the shooters take firing tiles (`siege_city`, which keeps
    ///   them out of the city's killing strike) and the melee hold out of its strike, within a
    ///   move of it, ready to walk in once it falls.
    ///
    /// The running campaign's city first, then a storm over a siege, then the best value.
    pub(super) fn siege_stance_cities(&mut self, army: &[&UnitView]) {
        if self.decisions.siege_stance == 0
            || self.difficulty != AiDifficulty::Hard
            || self.takes_no_cities()
        {
            return;
        }
        let v = self.view();
        // Gene `stance_home_guard`: units this close to a home under real threat (more than
        // half its strength, as `siege_war` reads it) stay home unless the city is that close
        // to the home too; the stance doesn't take them elsewhere
        // (Mongols 8.9.25 T60 in the designer seat: the Cataphracts left the front to storm a
        // city and a young city behind them fell).
        let threatened: Vec<Hex> = if self.decisions.stance_home_guard > 0 {
            self.ctx
                .own_cities
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    self.ctx.threat[*i] > crate::analysis::city_power(self.view(), c) / 2
                })
                .map(|(_, c)| c.pos)
                .collect()
        } else {
            Vec::new()
        };
        let all_free: Vec<&UnitView> = self.free(army);
        let guard = self.decisions.stance_home_guard;
        let target = self.campaigns.active.as_ref().map(|c| c.target).or(self
            .conquest_city
            .get()
            .copied()
            .flatten());
        let av = self.attack_view().into_owned();
        // The key, the units with their tiles, and whether the storm takes the city this turn.
        type Pick<'u> = ((bool, bool, i64, Hex), Vec<(&'u UnitView, Hex)>, bool);
        let mut best: Option<Pick> = None;
        // Gene `stance_plan_war`: only the war the plan fights (its Campaign or Contain enemy)
        // or the running campaign's city. A stance on another war's city keeps a war alive the
        // plan was letting die: on India 8.9.25 from T80 the storm turned a dead war "pressing",
        // Hard refused the Peace it signed without the stance, and lost its army.
        let plan_enemy = match self.routed_plan().map(|p| &p.kind) {
            Some(crate::plan::PlanKind::Campaign { against, .. })
            | Some(crate::plan::PlanKind::Contain { against }) => Some(*against),
            _ => None,
        };
        for c in self.ctx.enemy_cities.iter().copied() {
            if self.decisions.stance_plan_war > 0
                && Some(c.id) != target
                && plan_enemy != Some(v.team_of(c.owner))
            {
                continue;
            }
            if !c.visible
                || c.hp <= 0
                || c.owner.is_barbarian()
                || !av.at_war(v.me, c.owner)
                || self.mil_dest.contains(&c.pos)
            {
                continue;
            }
            // A unit guarding a threatened home may still take on a city near that home, but
            // not one that would take it away from it.
            let free: Vec<&UnitView> = all_free
                .iter()
                .copied()
                .filter(|u| {
                    !self.last_garrison_under_attack(u)
                        && threatened
                            .iter()
                            .all(|h| h.distance(u.pos) > guard || h.distance(c.pos) <= guard)
                })
                .collect();
            let worth = 400 + 80 * i64::from(c.population);
            // Storm: the strike forecast on the free units alone. The storm orders only the
            // units that hit the city this turn (shooters in range, melee that reach it); the
            // rest stay with the other passes (a field unit in their way, say).
            let force: Vec<(&UnitView, Hex, i32)> = self
                .strike_force(&av, c)
                .into_iter()
                .filter_map(|(u, h, t)| free.iter().find(|f| f.id == u.id).map(|f| (*f, h, t)))
                .collect();
            let now: Vec<(&UnitView, Hex, i32)> = force
                .iter()
                .copied()
                .filter(|(u, _, _)| {
                    if crate::composition::shooter_only(u.kind, u.ranged) {
                        u.pos.distance(c.pos) <= u.range && self.ranged_unit_clear(u, u.pos, c.pos)
                    } else {
                        self.reaches_this_turn(u, c.pos)
                    }
                })
                .collect();
            if now
                .iter()
                .any(|(u, _, _)| crate::composition::charges(u.kind))
                && let Some(siege) = {
                    self.stance_forecast.set(true);
                    let siege = self.forecast_siege_rounds(
                        &av,
                        c,
                        &force,
                        &[],
                        Some(self.decisions.siege_stance),
                    );
                    self.stance_forecast.set(false);
                    siege
                }
                && i64::from(siege.losses) < worth
            {
                let key = (
                    Some(c.id) != target,
                    false,
                    -(worth - i64::from(siege.losses)) / i64::from(siege.turns.max(1)),
                    c.pos,
                );
                if best.as_ref().is_none_or(|(k, _, _)| key < *k) {
                    // The rest close in on their assault tiles, unless an enemy field unit
                    // stands within two tiles of them (it would block or catch the approach;
                    // the other passes deal with it).
                    let field_near = |u: &UnitView| {
                        self.ctx
                            .enemy_units
                            .iter()
                            .any(|e| e.military && e.pos != c.pos && e.pos.distance(u.pos) <= 2)
                    };
                    let approach = force
                        .iter()
                        .filter(|(u, _, _)| !now.iter().any(|(n, _, _)| n.id == u.id))
                        .filter(|(u, _, _)| {
                            self.decisions.forecast_garrison_holds > 0 && !field_near(u)
                        });
                    best = Some((
                        key,
                        now.iter()
                            .chain(approach)
                            .map(|(u, h, _)| (*u, *h))
                            .collect(),
                        siege.turns <= 1,
                    ));
                }
                continue;
            }
            // Siege: the shooters wear the city down.
            let near: Vec<&UnitView> = free
                .iter()
                .copied()
                .filter(|u| {
                    u.pos.distance(c.pos) <= self.decisions.siege_reach
                        && self.ctx.reachable(u.pos, c.pos)
                })
                .collect();
            if !near.iter().any(|u| crate::composition::charges(u.kind)) {
                continue;
            }
            let Some(turns) = self.turns_to_zero(c, &near) else {
                continue;
            };
            if turns > self.decisions.siege_stance {
                continue;
            }
            let key = (Some(c.id) != target, true, i64::from(turns), c.pos);
            if best.as_ref().is_none_or(|(k, _, _)| key < *k) {
                best = Some((key, near.iter().map(|u| (*u, c.pos)).collect(), false));
            }
        }
        let Some(((_, siege, _, city), mut units, captures_now)) = best else {
            return;
        };
        if siege {
            let near: Vec<&UnitView> = units.iter().map(|(u, _)| *u).collect();
            self.siege_city(&near, city, false);
            for u in near {
                if !self.has_acted(u.id) && crate::composition::charges(u.kind) {
                    self.siege_hold(u, city);
                }
            }
            return;
        }
        // Gene `charge_preview`: the shots go first, so a charge's preview counts them.
        if self.decisions.charge_preview > 0 {
            units.sort_by_key(|(u, _)| !crate::composition::shooter_only(u.kind, u.ranged));
        }
        for (u, tile) in units {
            if self.has_acted(u.id) {
                continue;
            }
            let shooter = crate::composition::shooter_only(u.kind, u.ranged);
            if shooter
                && u.pos.distance(city) <= u.range
                && self.ranged_unit_clear(u, u.pos, city)
                && forecast_attack_mode(&av, u.id, city, AttackMode::Ranged).is_some()
            {
                self.mil_dest.insert(u.pos);
                self.unit_order(
                    u.id,
                    Order::RangedAttack {
                        unit: u.id,
                        target: city,
                    },
                );
            } else if !shooter
                && self.reaches_this_turn(u, city)
                && !captures_now
                && self.charge_loses(u, city)
            {
                self.siege_hold(u, city);
            } else if !shooter && self.reaches_this_turn(u, city) {
                self.assault_attacks.insert(u.id);
                self.unit_order(
                    u.id,
                    Order::MoveUnit {
                        unit: u.id,
                        to: city,
                    },
                );
            } else if tile == u.pos {
                self.hold_or_upgrade(u);
            } else {
                self.go_to(u, tile);
            }
        }
    }

    /// Turns our shooters near `city` (each as if at a firing tile) and our aircraft in range
    /// need to take it to 0 HP at their expected damage; a city hit this turn does not heal.
    fn turns_to_zero(&self, city: &CityView, near: &[&UnitView]) -> Option<i32> {
        let per_turn = self.siege_damage(city, near);
        (per_turn > 0).then(|| (city.hp + per_turn - 1) / per_turn)
    }

    fn siege_damage(&self, city: &CityView, near: &[&UnitView]) -> i32 {
        let v = self.view();
        let mut av = self.attack_view().into_owned();
        // Each shooter as if beside the city: a firing tile it can take (line of sight is clear
        // at range 1), on the city's own defence.
        let beside = city.pos.neighbors()[0];
        let ids: Vec<UnitId> = near
            .iter()
            .filter(|u| u.ranged > 0 && u.range > 0)
            .map(|u| u.id)
            .collect();
        for u in av.units.iter_mut().filter(|u| ids.contains(&u.id)) {
            u.pos = beside;
        }
        let ground: i32 = ids
            .iter()
            .filter_map(|id| forecast_attack_mode(&av, *id, city.pos, AttackMode::Ranged))
            .map(|f| f.expected_damage_to_defender)
            .sum();
        let air: i32 = v
            .aircraft
            .iter()
            .filter(|a| a.owner == v.me)
            .filter(|a| !data::is_fighter(a.kind) || self.decisions.fighter_strike != 0)
            .filter(|a| {
                v.cities
                    .iter()
                    .find(|b| b.id == a.city)
                    .is_some_and(|b| b.pos.distance(city.pos) <= data::unit_stats(a.kind).range)
            })
            .filter_map(|a| forecast_attack_mode(&av, a.id, city.pos, AttackMode::Ranged))
            .map(|f| f.expected_damage_to_defender)
            .sum();
        ground + air
    }

    /// Gene `siege_stance` in the open-city seizure: whether the shooters `near` the city and
    /// our aircraft in range zero it within the gene's turns.
    pub(super) fn siege_within_reach(&self, city: &CityView, near: &[&UnitView]) -> bool {
        self.turns_to_zero(city, near)
            .is_some_and(|t| t <= self.decisions.siege_stance)
    }

    /// Gene `siege_stance`: a melee unit holds where `city`'s strike can't reach it but it can
    /// still reach the city next turn; failing that, two tiles out (the city shoots one unit).
    pub(super) fn siege_hold(&mut self, u: &UnitView, city: Hex) {
        let moves = u.max_moves.max(1);
        let spot = (2..=moves.max(2))
            .flat_map(|r| city.ring(r))
            .filter(|h| {
                self.free_tile_for(u, *h)
                    && (*h == u.pos || self.reaches_this_turn(u, *h))
                    && self.ctx.reachable(*h, city)
            })
            .min_by_key(|h| {
                (
                    self.city_damage_at(u, *h) > 0,
                    self.enemy_exposure_key(*h),
                    h.distance(city) > moves,
                    h.distance(u.pos),
                    *h,
                )
            });
        match spot {
            Some(to) if to == u.pos => self.hold_or_upgrade(u),
            Some(to) => self.go_to(u, to),
            None => self.strike(u, city, false),
        }
    }
}
