//! Gene `celts_playbook`: Hard Celts play Raise the Warbands (`WILD`, bit 2) as a valued,
//! repeatable call, sparing own camp guards while the Wild window is open or the goal is held
//! (parts 1 and 4 measured neutral on 2026-11-05 and were retired per #961/#1160).
use crate::scripted::Planner;
use legatum_core::{Faction, PlayerView};

/// Active part of gene `celts_playbook` (Celts only): 2 = the Wild as a valued, repeatable call.
pub(crate) const WILD: i32 = 2;

/// Whether part `bit` of the playbook is on for the Celts in `view` (the gene is Celts only).
pub(crate) fn playbook(view: &PlayerView, gene: i32, bit: i32) -> bool {
    gene & bit != 0 && view.faction_of(view.me) == Faction::Celts
}

impl Planner<'_> {
    pub(crate) fn celts_playbook(&self, bit: i32) -> bool {
        self.faction == Faction::Celts && self.decisions.celts_playbook & bit != 0
    }

    /// Part 2: drop own camp guards from `enemy_units` while holding or calling the Wild.
    pub(crate) fn spare_own_camp_guards(&mut self) {
        if !self.celts_playbook(WILD) {
            return;
        }
        let goal_held = self.view().faction_goal.as_ref().is_some_and(|g| g.done);
        if self.hard_defense() && !self.wild_wanted() && !goal_held {
            return;
        }
        let v = self.view();
        let camps: Vec<legatum_core::Hex> = v
            .barbarian_camps
            .iter()
            .filter(|c| v.tile(c.pos).and_then(|t| t.owner) == Some(v.me))
            .map(|c| c.pos)
            .collect();
        self.ctx
            .enemy_units
            .retain(|u| !(u.owner.is_barbarian() && camps.contains(&u.pos)));
    }

    /// Guard own-territory Raise the Warbands camps while the goal is held or wanted:
    /// focused-strike visible enemy units within 3 hexes of a camp, and post a nearby
    /// combat unit adjacent to any camp threatened within 4 hexes (never onto the camp).
    pub(crate) fn defend_wild_camps(&mut self, army: &[&legatum_core::view::UnitView]) {
        if !self.celts_playbook(WILD) {
            return;
        }
        let v = self.view();
        let goal_held = v.faction_goal.as_ref().is_some_and(|g| g.done);
        if !goal_held && !self.wild_wanted() {
            return;
        }
        let camps: Vec<legatum_core::Hex> = v
            .barbarian_camps
            .iter()
            .filter(|c| v.tile(c.pos).and_then(|t| t.owner) == Some(v.me))
            .map(|c| c.pos)
            .collect();
        if camps.is_empty() {
            return;
        }
        let mut raiders: Vec<(i32, &legatum_core::view::UnitView)> = self
            .ctx
            .enemy_units
            .iter()
            .copied()
            .filter(|e| {
                !e.owner.is_barbarian()
                    && e.military
                    && self.view().tile(e.pos).is_some_and(|t| t.visible)
            })
            .filter_map(|e| {
                let d = camps.iter().map(|&c| c.distance(e.pos)).min()?;
                (d <= 3).then_some((d, e))
            })
            .collect();
        raiders.sort_by_key(|(d, e)| (*d, e.hp, e.id));
        for (_, e) in raiders {
            self.door_strike(army, e);
        }
        for &camp in &camps {
            let Some(raider) = self
                .ctx
                .enemy_units
                .iter()
                .copied()
                .filter(|e| !e.owner.is_barbarian() && e.military && e.pos.distance(camp) <= 4)
                .min_by_key(|e| (e.pos.distance(camp), e.id))
            else {
                continue;
            };
            let guarded = self.ctx.own_units.iter().any(|u| {
                u.military
                    && crate::composition::is_combat(u.kind)
                    && u.pos.distance(camp) == 1
            });
            if guarded {
                continue;
            }
            let Some(guard) = self
                .free(army)
                .into_iter()
                .filter(|u| {
                    crate::composition::is_combat(u.kind)
                        && u.pos.distance(camp) <= 5
                        && !self.ctx.own_cities.iter().enumerate().any(|(ci, c)| {
                            c.pos == u.pos && self.ctx.threat[ci] > 0
                        })
                })
                .min_by_key(|u| (u.pos.distance(camp), u.id))
            else {
                continue;
            };
            let Some(post) = camp
                .neighbors()
                .into_iter()
                .filter(|&h| {
                    h != camp
                        && self.ctx.reachable(guard.pos, h)
                        && !self.ctx.own_units.iter().any(|u| u.pos == h)
                })
                .min_by_key(|&h| (h.distance(raider.pos), h))
            else {
                continue;
            };
            self.go_to(guard, post);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
    use legatum_core::{PlayerId, UnitKind};

    fn celts() -> legatum_core::PlayerView {
        ViewBuilder::new(30, 24)
            .faction(Faction::Celts)
            .city(1, ME, off(3, 3), 4)
            .city(2, ME, off(3, 12), 4)
            .city(3, ENEMY, off(26, 12), 4)
            .build()
    }

    #[test]
    fn the_guard_of_a_camp_in_our_land_is_no_target_once_the_wild_is_played() {
        let mut v = ViewBuilder { view: celts() }
            .owner(off(3, 6), ME)
            .unit(52, PlayerId::BARBARIAN, UnitKind::Spearman, off(3, 6))
            .unit(53, PlayerId::BARBARIAN, UnitKind::Spearman, off(12, 6))
            .build();
        v.barbarian_camps = [off(3, 6), off(12, 6)]
            .into_iter()
            .map(|pos| legatum_core::view::BarbarianCampView { pos, visible: true })
            .collect();
        let targets = |gene| {
            let mut p = planner(&v, 7);
            p.decisions.celts_playbook = gene;
            p.spare_own_camp_guards();
            p.ctx.enemy_units.iter().map(|u| u.id.0).collect::<Vec<_>>()
        };
        assert_eq!(targets(0), vec![52, 53]);
        assert_eq!(
            targets(WILD),
            vec![53],
            "the camp outside our land stays a target"
        );
    }
}
