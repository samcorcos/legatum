//! Covering a fallen city from bombardment (rules 138, core `rules::bombard`). A city of ours at
//! 0 HP with nobody in it loses one population to every enemy shot or air strike, and the city
//! itself to the shot that kills its last. A military unit inside takes those hits instead, so
//! when an enemy shooter or a sighted bomber can reach such a city, the nearest free combat unit
//! that gets in this turn goes in.

use crate::composition;
use crate::scripted::Planner;
use legatum_core::data;
use legatum_core::view::UnitView;

impl Planner<'_> {
    /// Send a free unit into each empty fallen city an enemy can bombard.
    pub(crate) fn cover_fallen_cities(&mut self, army: &[&UnitView]) {
        let cities: Vec<_> = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .filter(|c| c.hp <= 0 && !self.mil_dest.contains(&c.pos))
            .filter(|c| {
                !self
                    .view()
                    .units
                    .iter()
                    .any(|u| u.military && u.pos == c.pos && self.view().same_team(u.owner, c.owner))
            })
            .filter(|c| self.bombard_threat(c.pos))
            .collect();
        for c in cities {
            let unit = self
                .free(army)
                .into_iter()
                .filter(|u| {
                    composition::is_combat(u.kind)
                        && !self.ctx.own_cities.iter().any(|o| o.pos == u.pos)
                        && self.reaches_this_turn(u, c.pos)
                })
                .min_by_key(|u| (u.pos.distance(c.pos), u.id));
            if let Some(u) = unit {
                self.go_to(u, c.pos);
            }
        }
    }

    /// An enemy shooter that can fire on `pos` next turn (within its range plus one move), or a
    /// sighted enemy aircraft whose strike reaches it.
    fn bombard_threat(&self, pos: legatum_core::Hex) -> bool {
        let view = self.view();
        let shooter = self.ctx.enemy_units.iter().any(|e| {
            e.military
                && e.ranged > 0
                && e.range > 0
                && e.pos.distance(pos) <= e.range + e.max_moves.max(1)
        });
        shooter
            || view.air_sightings.iter().any(|a| {
                view.at_war(view.me, a.owner)
                    && view.cities.iter().any(|c| {
                        c.id == a.city
                            && (data::has_unlimited_air_range(a.kind)
                                || c.pos.distance(pos) <= data::unit_stats(a.kind).range)
                    })
            })
    }
}
