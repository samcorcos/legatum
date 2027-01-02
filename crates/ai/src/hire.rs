//! Celtic soldiers for hire (`legatum_core::hire`). An AI Celtic empire hires
//! toward the army it wants, keeps the Gold for the next soldier and spares the camps that hire
//! them out. Rivals go farther to clear such a camp (`Planner::wild_camp_denial`).
use crate::composition::{is_combat, is_melee_line, is_mounted, is_ranged_line};
use crate::scripted::Planner;
use legatum_core::hire::{HIRE_RANGE, HireOption, is_soldier};
use legatum_core::{Hex, Order, PlayerView, UnitKind, data};

/// Soldiers hired beyond the wanted army while an enemy stands near a city.
const THREATENED_EXTRA: i32 = 2;

/// What `unit` costs to hire, when it is on offer.
pub(crate) fn option(view: &PlayerView, unit: UnitKind) -> Option<&HireOption> {
    view.hire.as_ref()?.soldiers.iter().find(|o| o.unit == unit)
}

/// Whether the camp at `camp` hires out soldiers to a Celtic empire that is no friend of ours.
pub(crate) fn arms_a_rival(v: &PlayerView, camp: Hex) -> bool {
    let owner = v.tile(camp).and_then(|t| t.owner);
    v.players
        .iter()
        .filter(|p| legatum_core::hire::hires(v.rule_experiments, p.faction))
        .filter(|p| !v.same_team(v.me, p.id) && !v.allied(v.me, p.id))
        .any(|p| {
            owner == Some(p.id)
                || (v.cities.iter()).any(|c| c.owner == p.id && c.pos.distance(camp) <= HIRE_RANGE)
        })
}

impl Planner<'_> {
    /// Whether we hire soldiers at the camp at `pos`, so it is never cleared.
    pub(crate) fn hires_at(&self, pos: Hex) -> bool {
        (self.view().hire.iter()).any(|h| h.sites.iter().any(|s| s.at == pos))
    }

    /// Drop barbarian guards of camps that hire out our soldiers from `enemy_units`.
    pub(crate) fn spare_own_camp_guards(&mut self) {
        if let Some(hire) = self.view().hire.as_deref() {
            self.ctx
                .enemy_units
                .retain(|u| !(u.owner.is_barbarian() && hire.sites.iter().any(|s| s.at == u.pos)));
        }
    }

    /// Our soldiers of the kinds `of` accepts, with the ones hired this turn.
    fn soldiers(&self, of: impl Fn(UnitKind) -> bool) -> i32 {
        let standing = self.ctx.own_units.iter().filter(|u| of(u.kind)).count();
        let hired = (self.orders.iter())
            .filter(|o| matches!(o, Order::HireUnit { kind: unit, .. } if of(*unit)))
            .count();
        (standing + hired) as i32
    }

    fn wants_soldier(&self) -> bool {
        let extra = if self.ctx.threat.iter().any(|t| *t > 0) {
            THREATENED_EXTRA
        } else {
            0
        };
        self.soldiers(is_soldier) < self.desired_army() + extra
    }

    /// The soldier to hire next among those `may` accepts, by what is on offer and can be paid in
    /// materials: the strongest of the line the army is shortest of, with two melee and two ranged
    /// units to each mounted one.
    fn next_soldier(&self, may: impl Fn(&HireOption) -> bool) -> Option<&HireOption> {
        let melee = 2 * self.soldiers(is_melee_line);
        let ranged = 2 * self.soldiers(is_ranged_line) + 1;
        let mounted = 4 * self.soldiers(is_mounted) + 2;
        let stock = self.stock_left();
        (self.view().hire.as_ref()?.soldiers.iter())
            .filter(|o| o.blocker.is_none() || o.short)
            .filter(|o| is_combat(o.unit) && may(o))
            .filter(|o| stock.covers(&o.costs))
            .max_by_key(|o| {
                let stats = data::unit_stats(o.unit);
                let strength = stats.strength.max(stats.ranged);
                let held = if is_ranged_line(o.unit) {
                    ranged
                } else if is_mounted(o.unit) {
                    mounted
                } else {
                    melee
                };
                (-held, strength, -o.gold)
            })
    }

    /// Gold kept back from ordinary purchases for the next soldier.
    pub(crate) fn hire_reserve(&self) -> i32 {
        let sites = self
            .view()
            .hire
            .as_ref()
            .is_some_and(|h| !h.sites.is_empty());
        if !sites || !self.wants_soldier() {
            return 0;
        }
        self.next_soldier(|_| true).map_or(0, |o| o.gold)
    }

    /// Hire at each camp until the army is the size we want or the Gold runs out.
    pub(crate) fn hire_soldiers(&mut self) {
        let Some(hire) = self.view().hire.as_deref() else {
            return;
        };
        for site in hire.sites.iter().filter(|s| s.soldier_at.is_some()) {
            if !self.wants_soldier() {
                return;
            }
            let urgent = self.soldiers(is_soldier) == 0 || self.ctx.threat.iter().any(|t| *t > 0);
            let can_pay =
                |o: &HireOption| o.gold <= self.gold_left && self.gold_floor_allows(o.gold);
            // In danger, a soldier it can pay for now beats saving for a better one.
            let next = self.next_soldier(|o| !urgent || can_pay(o));
            let Some((unit, gold)) = next
                .filter(|o| can_pay(o) && (urgent || self.affordable_beyond_runway(o.gold)))
                .map(|o| (o.unit, o.gold))
            else {
                return;
            };
            self.gold_left -= gold;
            self.orders.push(Order::HireUnit {
                camp: site.at,
                kind: unit,
            });
        }
    }
}

#[cfg(test)]
#[path = "hire_tests.rs"]
mod tests;
