//! Gene `celts_playbook`: Hard Celts play Raise the Warbands (`WILD`, bit 2) as a valued,
//! repeatable call and spare their own camp guards. Parts 1 (light garrisons) and 4 (soft targets)
//! measured neutral on 2026-11-05, stayed off, and were retired per #961/#1160.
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

    /// Part 2: the guards of the camps in our own land are the goal, not targets. Barbarians are
    /// at war with everyone, so every attack pass saw a camp guard (at 10 HP from Celtic attrition)
    /// as a free kill and walked into the camp: in 256 games the Celts cleared their own camps
    /// the turn after almost every call and held the goal about one turn per game. Dropping them
    /// from the targets leaves `clear_barbarian_camps` as the one pass that decides about them.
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
