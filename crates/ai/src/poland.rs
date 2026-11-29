//! Poland commits its veteran mounted army to city garrisons only when the whole muster is feasible.
use crate::{composition, scripted::Planner};
use legatum_core::{Faction, goals};

impl Planner<'_> {
    pub(crate) fn plan_polish_muster(&mut self) {
        if self.faction != Faction::Poland
            || !self
                .view()
                .players
                .iter()
                .any(|p| p.id == self.ctx.me && p.rule() == goals::GoalRule::Muster)
            || goals::rule_switched_off(self.view().rule_experiments, goals::GoalRule::Muster)
            || self.ctx.own_cities.len() < goals::MUSTER_CITIES as usize
        {
            return;
        }
        let veterans: Vec<_> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                composition::is_mounted(u.kind)
                    && u.level >= goals::MUSTER_LEVEL
                    && u.occupation_lock.is_none()
            })
            .collect();
        if veterans.len() < goals::MUSTER_CITIES as usize {
            return;
        }
        // Preserve garrisons already in place before assigning the remaining veterans.
        let mut cities = self.ctx.own_cities.clone();
        cities.sort_by_key(|c| (!veterans.iter().any(|u| u.pos == c.pos), c.id));
        // Stage the entire muster, including displaced guards. A failed fourth
        // assignment must leave both orders and reservations untouched.
        let mut staged = Vec::new();
        let mut used = std::collections::BTreeSet::new();
        let mut destinations = std::collections::BTreeSet::new();
        let mut assigned = 0;
        for city in cities {
            if self.mil_dest.contains(&city.pos) || destinations.contains(&city.pos) {
                continue;
            }
            // A teammate's stationary army cannot be displaced by our orders.
            if self
                .view()
                .units
                .iter()
                .any(|g| g.military && g.owner != self.ctx.me && g.pos == city.pos)
            {
                continue;
            }
            let Some(u) = veterans
                .iter()
                .copied()
                .filter(|u| {
                    !self.has_acted(u.id)
                        && !used.contains(&u.id)
                        && self.ctx.reachable(u.pos, city.pos)
                })
                .min_by_key(|u| (u.pos.distance(city.pos), u.id))
            else {
                continue;
            };
            if let Some(guard) = self
                .ctx
                .own_units
                .iter()
                .copied()
                .find(|g| g.military && g.pos == city.pos && g.id != u.id)
            {
                if self.has_acted(guard.id)
                    || used.contains(&guard.id)
                    || guard.occupation_lock.is_some()
                {
                    continue;
                }
                let Some(to) = city
                    .pos
                    .neighbors()
                    .into_iter()
                    .filter(|h| {
                        self.free_tile_for(guard, *h)
                            && !destinations.contains(h)
                            && self.exposure_at(*h) == 0
                    })
                    .min_by_key(|h| (h.q, h.r))
                else {
                    continue;
                };
                staged.push((guard, to));
                used.insert(guard.id);
                destinations.insert(to);
            }
            staged.push((u, city.pos));
            used.insert(u.id);
            destinations.insert(city.pos);
            assigned += 1;
            if assigned == goals::MUSTER_CITIES {
                for (unit, to) in staged {
                    self.move_or_hold(unit, to);
                }
                for to in destinations {
                    self.mil_dest.insert(to);
                }
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, planner};
    use legatum_core::{Hex, Order, Terrain, UnitId, UnitKind};

    #[test]
    fn poland_holds_a_complete_muster_but_does_not_recall_an_incomplete_one() {
        let mut b = ViewBuilder::new(32, 16).faction(Faction::Poland);
        for i in 0..4 {
            let h = Hex::new(4 + i * 6, 6);
            b = b
                .city(i as u32 + 1, ME, h, 4)
                .unit(i as u32 + 1, ME, UnitKind::Cuirassier, h);
        }
        let mut v = b.build();
        for u in &mut v.units {
            u.level = goals::MUSTER_LEVEL;
        }
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert_eq!(p.orders.len(), 4);
        assert!(p.orders.iter().all(|o| matches!(o, Order::SkipUnit { .. })));
        let me = v.players.iter().position(|p| p.id == ME).unwrap();
        v.players[me].goal_rule = Some(goals::GoalRule::Factories);
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert!(p.orders.is_empty());
        v.players[me].goal_rule = None;
        v.units[0].level = 0;
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert!(p.orders.is_empty());
    }

    #[test]
    fn poland_musters_four_garrisons_even_with_extra_cities_and_veterans() {
        let mut b = ViewBuilder::new(40, 16).faction(Faction::Poland);
        for i in 0..5 {
            let h = Hex::new(4 + i * 6, 6);
            b = b.city(i as u32 + 1, ME, h, 4);
            if i < 4 {
                b = b.unit(i as u32 + 1, ME, UnitKind::Tank, h);
            }
        }
        let mut v = b.build();
        for u in &mut v.units {
            u.level = 1;
        }
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert_eq!(p.orders.len(), 4, "the fifth city needs no garrison");
        assert!(p.orders.iter().all(|o| matches!(o, Order::SkipUnit { .. })));
        let mut extra = v.units[0].clone();
        extra.id = legatum_core::UnitId(5);
        extra.pos = Hex::new(28, 6);
        v.units.push(extra);
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert_eq!(p.orders.len(), 4, "the fifth veteran remains available");
        assert!(!p.has_acted(legatum_core::UnitId(5)));
    }

    #[test]
    fn unreachable_fourth_city_does_not_commit_the_first_three() {
        let mut b = ViewBuilder::new(32, 16).faction(Faction::Poland);
        for i in 0..4 {
            let h = Hex::new(4 + i * 6, 6);
            b = b.city(i as u32 + 1, ME, h, 4).unit(
                i as u32 + 1,
                ME,
                UnitKind::Cuirassier,
                if i == 3 { Hex::new(4, 8) } else { h },
            );
        }
        for h in Hex::new(22, 6).neighbors() {
            b = b.terrain(h, Terrain::Mountains);
        }
        let mut v = b.build();
        for u in &mut v.units {
            u.level = 1;
        }
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert!(p.orders.is_empty());
        assert!(p.mil_dest.is_empty());
        assert!(v.units.iter().all(|u| !p.has_acted(u.id)));
    }

    #[test]
    fn allied_fourth_garrison_prevents_partial_muster() {
        use crate::fixture::MATE;
        let mut b = ViewBuilder::new(32, 16).faction(Faction::Poland);
        for i in 0..4 {
            let h = Hex::new(4 + i * 6, 6);
            b = b.city(i as u32 + 1, ME, h, 4).unit(
                i as u32 + 1,
                ME,
                UnitKind::Cuirassier,
                if i == 3 { Hex::new(22, 8) } else { h },
            );
        }
        b = b.unit(20, MATE, UnitKind::Spearman, Hex::new(22, 6));
        let mut v = b.build();
        for u in &mut v.units {
            if u.owner == ME {
                u.level = 1;
            }
        }
        let mut p = planner(&v, 1);
        p.plan_polish_muster();
        assert!(p.orders.is_empty());
        assert!(p.mil_dest.is_empty());
    }

    #[test]
    fn blocked_fourth_guard_rolls_back_staged_guard_displacement() {
        let mut b = ViewBuilder::new(32, 16).faction(Faction::Poland);
        for i in 0..4 {
            let h = Hex::new(4 + i * 6, 6);
            b = b
                .city(i as u32 + 1, ME, h, 4)
                .unit(i as u32 + 1, ME, UnitKind::Cuirassier, Hex::new(h.q, 8))
                .unit(i as u32 + 11, ME, UnitKind::Spearman, h);
        }
        let mut v = b.build();
        for u in &mut v.units {
            if u.kind == UnitKind::Cuirassier {
                u.level = 1;
            }
        }
        let mut p = planner(&v, 1);
        // The last guard already has an order. The first three guards could move.
        p.unit_order(UnitId(14), Order::SkipUnit { unit: UnitId(14) });
        let existing = p.orders.clone();
        p.plan_polish_muster();
        assert_eq!(p.orders, existing);
        assert!(p.mil_dest.is_empty());
        assert!(
            v.units
                .iter()
                .filter(|u| u.id != UnitId(14))
                .all(|u| !p.has_acted(u.id))
        );
    }

    #[test]
    fn rival_denies_a_muster_by_taking_the_fourth_city_but_not_a_fifth() {
        use crate::fixture::ENEMY;
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(4, 6), 4)
            .city(2, ENEMY, Hex::new(12, 6), 4)
            .build();
        let enemy = v.players.iter().position(|p| p.id == ENEMY).unwrap();
        v.players[enemy].faction = Faction::Poland;
        v.players[enemy].cities = 4;
        v.players[enemy].vp_sources = vec![(legatum_core::VpSource::FactionGoal { of: ENEMY }, 2)];
        assert_eq!(planner(&v, 1).capture_goal_swing(&v.cities[1]), (0, 2));
        v.players[enemy].cities = 5;
        assert_eq!(planner(&v, 1).capture_goal_swing(&v.cities[1]), (0, 0));
        v.players[enemy].cities = 4;
        v.players[enemy].vp_sources.clear();
        assert_eq!(planner(&v, 1).capture_goal_swing(&v.cities[1]), (0, 0));
    }
}
