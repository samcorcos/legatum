//! Victory holds, as every AI reads them. A team that reaches its VP target wins only after
//! holding it for `data::VP_HOLD_TURNS` consecutive turn ends; the countdown is public
//! (`TeamStanding::victory_hold`). Live or held faction goals can be taken away, so breaking a
//! hold means removing its "VP margin" (VP above the target) plus one. Everything
//! here reads only the seat's own `PlayerView` (pillar 6).

use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{
    AiDifficulty, AttackMode, Order, PlayerId, TeamId, data, forecast_city_assault,
};

/// A team counting down to victory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub team: TeamId,
    /// Turn ends still needed: it wins at the end of the turn this reaches 1.
    pub turns_left: u32,
    pub turns_needed: u32,
    pub vp: u32,
    pub target: u32,
}

impl Hold {
    /// VP it can lose and still hold: it breaks on losing `margin() + 1`.
    pub fn margin(&self) -> u32 {
        self.vp.saturating_sub(self.target)
    }

    /// How far the countdown has run, 1..=1000 (permille of the window).
    pub fn elapsed_permille(&self) -> i32 {
        let needed = self.turns_needed.max(1);
        ((needed - self.turns_left.min(needed) + 1) * 1000 / needed).min(1000) as i32
    }
}

/// Every alive team holding its target, most urgent first: fewest turns left, then the
/// thinnest margin (cheapest to break), then team.
pub fn holds(view: &PlayerView) -> Vec<Hold> {
    if !view.standings.iter().any(|s| s.victory_hold.is_some()) {
        return Vec::new();
    }
    let mut out: Vec<Hold> = view
        .standings
        .iter()
        .filter(|s| view.players.iter().any(|p| p.team == s.team && p.alive))
        .filter_map(|s| {
            let h = s.victory_hold?;
            Some(Hold {
                team: s.team,
                turns_left: h.turns_needed.saturating_sub(h.turns_held),
                turns_needed: h.turns_needed,
                vp: s.vp,
                target: s.target,
            })
        })
        .collect();
    out.sort_by_key(|h| (h.turns_left, h.margin(), h.team));
    out
}

/// The most urgent rival hold.
pub fn rival_hold(view: &PlayerView) -> Option<Hold> {
    holds(view).into_iter().find(|h| h.team != view.team)
}

/// `team`'s hold, if it is a rival counting down.
pub fn rival_hold_of(view: &PlayerView, team: TeamId) -> Option<Hold> {
    (team != view.team)
        .then(|| holds(view).into_iter().find(|h| h.team == team))
        .flatten()
}

/// Our own team's hold.
pub fn own_hold(view: &PlayerView) -> Option<Hold> {
    holds(view).into_iter().find(|h| h.team == view.team)
}

/// A unit's army value (core `army::combat_value`: quality, promotions, supply and health).
pub fn army_value(u: &UnitView) -> i32 {
    if !u.military {
        return 0;
    }
    legatum_core::army::combat_value(u.strength, u.ranged, u.hp, u.level, u.unsupplied.is_some())
}

/// Priority for hitting `owner`'s unit or city while its team counts down to victory, 0 when
/// it isn't: more as the clock runs, more when the hit takes VP, and more when the holder's
/// margin is thin (losing `margin + 1` VP breaks it).
/// `takes_points` (VP the hit takes) is evaluated only for a holder.
pub fn denial_priority(
    view: &PlayerView,
    owner: PlayerId,
    takes_points: impl FnOnce() -> u32,
) -> i32 {
    let Some(h) = (!owner.is_barbarian())
        .then(|| rival_hold_of(view, view.team_of(owner)))
        .flatten()
    else {
        return 0;
    };
    let takes_points = takes_points();
    let breaks = takes_points > h.margin();
    let base = 100 + h.elapsed_permille() / 10;
    base * (1 + 2 * takes_points.min(3) as i32 + 4 * i32::from(breaks)) / (1 + h.margin() as i32)
}

impl crate::scripted::Planner<'_> {
    /// Reserve one immediate capture before the conquest opening commits the army.
    /// Use the public countdown and the VP actually lost, including held missions.
    pub(crate) fn break_final_hold(&mut self) {
        if self.difficulty != AiDifficulty::Hard {
            return;
        }
        let v = self.view();
        for h in holds(v)
            .into_iter()
            .filter(|h| h.team != v.team && h.turns_left == 1)
        {
            let at_war = v.teams_at_war(v.team, h.team);
            let war;
            let attack = if at_war {
                v
            } else if crate::opportunity::legal_declaration(v, h.team)
                && let Some(view) = self.war_view_with(h.team)
            {
                war = view;
                &war
            } else {
                continue;
            };
            let mut candidates = self.ctx.own_units.clone();
            // Try field units before considering a departure from any city.
            candidates.sort_by_key(|u| self.ctx.own_cities.iter().any(|c| c.pos == u.pos));
            for city in v.cities.iter().filter(|c| {
                c.visible
                    && !c.owner.is_barbarian()
                    && v.team_of(c.owner) == h.team
                    && self.hold_city_points(c) > h.margin()
            }) {
                for &u in &candidates {
                    if !u.military
                        || !data::attacks_in_melee(u.kind)
                        || u.occupation_lock.is_some()
                        || self.has_acted(u.id)
                        || self.hold_attack_reserved(u)
                        || self.needed_garrison(attack, u)
                        || u.pos.distance(city.pos) > u.max_moves
                    {
                        continue;
                    }
                    let Some(path) = self.hold_attack_path(attack, u, city) else {
                        continue;
                    };
                    let Some(f) =
                        forecast_city_assault(attack, u.id, city.pos, AttackMode::Melee, &[])
                    else {
                        continue;
                    };
                    if f.capture_chance == 0 {
                        continue;
                    }
                    let unit = u.id;
                    self.pass("break_final_hold");
                    self.unit_order(
                        unit,
                        Order::MoveUnitPath {
                            unit,
                            to: city.pos,
                            path,
                            stop_on_block: false,
                        },
                    );
                    // Do not recall a garrison to another front and give the point back.
                    for &guard in &candidates {
                        if guard.id != unit
                            && guard.military
                            && !self.has_acted(guard.id)
                            && (self.needed_garrison(attack, guard)
                                || self
                                    .ctx
                                    .own_cities
                                    .iter()
                                    .any(|c| c.is_capital && c.pos == guard.pos))
                        {
                            let order = self
                                .hold_guard_shot(attack, guard)
                                .unwrap_or(Order::SkipUnit { unit: guard.id });
                            self.unit_order(guard.id, order);
                            self.allocation.protected_units.insert(guard.id);
                        }
                    }
                    self.allocation.protected_units.insert(unit);
                    // The automatic defense roster can include spare attackers.
                    // Release it from that roster so defensive search cannot recall it.
                    if let Some(op) = self.campaigns.operation.as_mut()
                        && op.auto
                    {
                        op.roster
                            .retain(|id| !self.allocation.protected_units.contains(id));
                    }
                    self.hold_attack = Some(h.team);
                    return;
                }
            }
        }
    }

    fn hold_guard_shot(&self, view: &PlayerView, guard: &UnitView) -> Option<Order> {
        use crate::purchase_defense::{can_arrive, city_attacks, garrison_shot};
        if guard.ranged <= 0 {
            return None;
        }
        let city = self.ctx.own_cities.iter().find(|c| c.pos == guard.pos)?;
        let attacks = city_attacks(view, city, &|e, pos| {
            view.tile(e.pos).is_some_and(|t| t.visible)
                && view.is_threat(guard.owner, e.owner)
                && self.ranged_unit_clear(guard, guard.pos, e.pos)
                && can_arrive(view, e, pos)
        });
        let (_, _, enemy) = garrison_shot(view, guard.id, &attacks)?;
        let target = view.units.iter().find(|u| u.id == enemy)?.pos;
        Some(Order::RangedAttack {
            unit: guard.id,
            target,
        })
    }

    fn needed_garrison(&self, view: &PlayerView, u: &UnitView) -> bool {
        let Some(city) = self.ctx.own_cities.iter().find(|c| c.pos == u.pos) else {
            return false;
        };
        if self.last_garrison_under_attack(u) {
            return true;
        }
        let mut empty = view.clone();
        empty.units.retain(|other| other.id != u.id);
        let attacks = crate::purchase_defense::city_attacks(&empty, city, &|e, pos| {
            crate::purchase_defense::can_arrive(&empty, e, pos)
        });
        crate::purchase_defense::city_risk_with(&empty, city, None, &attacks).falls
    }

    /// An automatic defense can spare a field unit if the garrison holds without it
    /// or the unit cannot reach home or an adjacent attacker this turn.
    fn hold_attack_reserved(&self, u: &UnitView) -> bool {
        if self.allocation.protected_units.contains(&u.id) {
            return true;
        }
        if let Some((id, _, true)) = self.active_defend_operation()
            && let Some(home) = self.ctx.own_cities.iter().find(|c| c.id == id)
        {
            if u.pos == home.pos {
                return true;
            }
            let guarded = self
                .ctx
                .own_units
                .iter()
                .any(|g| g.military && g.pos == home.pos);
            return u.pos.distance(home.pos) <= u.max_moves + 1
                && (!guarded || self.defense_risk(home, None).turns_to_fall == Some(1))
                && self.unit_protected_by_allocation(u.id);
        }
        self.unit_protected_by_allocation(u.id)
    }

    /// Check the exact route we submit. A melee forecast alone assumes arrival.
    fn hold_attack_path(
        &self,
        v: &PlayerView,
        u: &UnitView,
        city: &CityView,
    ) -> Option<Vec<legatum_core::Hex>> {
        legatum_core::path::find_path_by_index_within(
            self.movement_map(),
            u.pos,
            city.pos,
            u.max_moves,
            |a, b| {
                let from = self.ctx.hex_at(a);
                let to = self.ctx.hex_at(b);
                if !v.passage_allowed(u.owner, u.kind, v.tiles[b].owner)
                    || (to != city.pos && self.ctx.occupied[b])
                {
                    return None;
                }
                let cost = v.unit_step_cost_from(u, from, to)?;
                // A full movement budget always permits one expensive first step.
                Some(if from == u.pos {
                    cost.min(u.max_moves)
                } else {
                    cost
                })
            },
        )
    }

    pub(crate) fn hold_city_points(&self, city: &CityView) -> u32 {
        if self.decisions.vp_hold_break == 0 {
            return 0;
        }
        self.capture_goal_swing(city).1 as u32
    }

    pub(crate) fn hold_denial_city(&self, city: &CityView) -> i32 {
        let v = self.view();
        denial_priority(v, city.owner, || self.hold_city_points(city))
    }

    /// `denial_priority` of attacking `pos`: the enemy city there, else its military units.
    pub(crate) fn hold_denial_at(&self, pos: legatum_core::Hex) -> i32 {
        let v = self.view();
        if let Some(c) = self.ctx.enemy_cities.iter().find(|c| c.pos == pos) {
            return self.hold_denial_city(c);
        }
        self.ctx
            .enemy_units
            .iter()
            .filter(|e| e.pos == pos && e.military)
            .map(|e| denial_priority(v, e.owner, || 0))
            .max()
            .unwrap_or(0)
    }
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
