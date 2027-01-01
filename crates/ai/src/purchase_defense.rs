//! Paid reinforcements use the same combat forecasts as the human preview, on observed data.
use legatum_core::combat::{self, CityTileDefender};
use legatum_core::path::find_path_by_index_within;
use legatum_core::rules::movement::can_step;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{AttackMode, Hex, PlayerView, UnitId, UnitKind, forecast_attack_mode_quiet};

/// Known path and this turn's replenished movement budget, for either side of a forecast.
pub(crate) fn can_arrive(view: &PlayerView, unit: &UnitView, target: Hex) -> bool {
    let dist = unit.pos.distance(target);
    if dist == 0 {
        return true;
    }
    if dist > unit.max_moves {
        return false;
    }
    if dist == 1 {
        if view.index(unit.pos).is_none() {
            return false;
        }
        let Some(cost) = view.tile_move_cost_for(unit.owner, target) else {
            return false;
        };
        return can_step(unit.max_moves, unit.max_moves, cost);
    }
    let Some(goal_idx) = view.index(target) else {
        return false;
    };
    // find_path_by_index_within reads only the map's geometry; costs come from the closure.
    let map = view.tiles.terrain_map(view.width, view.height);
    let path = find_path_by_index_within(map, unit.pos, target, unit.max_moves, |_, bi| {
        let cost = view.tile_move_cost_at_for(unit.owner, bi)?;
        if bi != goal_idx {
            let h = map.hex_at(bi);
            if view
                .units
                .iter()
                .any(|u| u.military && u.id != unit.id && u.pos == h)
            {
                return None;
            }
        }
        Some(cost)
    });
    let Some(path) = path else {
        return false;
    };
    let mut moves = unit.max_moves;
    for h in path {
        let cost = view.tile_move_cost_for(unit.owner, h).expect("known route");
        if !can_step(moves, unit.max_moves, cost) {
            return false;
        }
        moves = (moves - cost).max(0);
    }
    true
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DefenseRisk {
    pub threatened: bool,
    pub falls: bool,
    /// Number of resolution turns until capture; None means it stands through the window.
    pub turns_to_fall: Option<i32>,
    /// The city shield reaches zero; a two-round garrison allowance supplies a production
    /// bound when the visible force alone cannot finish the city.
    pub turns_to_breach: Option<i32>,
    /// The garrison is projected to die (only possible once the city is at 0 HP).
    pub garrison_lost: bool,
}

impl DefenseRisk {
    /// An immediate defender still has value when it delays a capture without stopping the
    /// entire eight-turn siege. A missing fall means it stands past the forecast window.
    pub(crate) fn holds_longer_than(self, before: Self) -> bool {
        match (before.turns_to_fall, self.turns_to_fall) {
            (Some(a), Some(b)) => b > a,
            (Some(_), None) => true,
            _ => false,
        }
    }
}

/// The attacks a city faces this turn (`city_risk_with`), in resolution order: ranged units in
/// range (phase 0), then melee units that can arrive (phase 1), by unit id.
pub(crate) fn city_attacks(
    view: &PlayerView,
    city: &CityView,
    arrive: &dyn Fn(&UnitView, legatum_core::Hex) -> bool,
) -> Vec<(i32, legatum_core::UnitId, AttackMode)> {
    let mut attacks: Vec<_> = view
        .units
        .iter()
        // Only units at War with the city's owner, and never barbarians against the Celts.
        .filter(|u| u.military && view.is_threat(city.owner, u.owner))
        .filter_map(|u| {
            // One order a turn: a unit with both (the Keshig) that can arrive charges, the
            // attack that can take the city.
            let charges = crate::composition::charges(u.kind) && arrive(u, city.pos);
            if u.ranged > 0
                && u.pos.distance(city.pos) <= u.range
                && !(charges && crate::composition::dual(u.kind, u.ranged))
            {
                Some((0, u.id, AttackMode::Ranged))
            } else if charges {
                Some((1, u.id, AttackMode::Melee))
            } else {
                None
            }
        })
        .collect();
    attacks.sort_by_key(|(phase, id, _)| (*phase, *id));
    attacks
}

/// Project visible ranged fire, then reachable melee attacks, using exact damage forecasts.
/// This is a conditional forecast (enemies must actually attack), never hidden enemy orders.
///
/// Civ 6 (`combat::city_tile_defender`): while the city has HP it takes every attack and its
/// garrison is safe. The ranged phase shares one snapshot, so its fire all hits the city (no
/// overflow); melee after it fights the garrison once the city is at 0 HP, and a melee win over
/// the last layer captures. A ranged garrison fires first, at the attacker it can most likely
/// destroy (the same phase as the enemy fire, so the target still shoots).
/// Takes the city's `city_attacks`.
pub(crate) fn city_risk_with(
    view: &PlayerView,
    city: &CityView,
    defender: Option<UnitView>,
    attacks: &[(i32, legatum_core::UnitId, AttackMode)],
) -> DefenseRisk {
    let mut projected = view.clone();
    city_risk_round(&mut projected, city, defender, attacks)
}

/// Whether the guard `projected.units[guard]` leaves `city` before anyone attacks in `phase`: one
/// legal attack by an empire it does not defend against is enough (core `rules::occupation`).
fn guard_steps_out(
    projected: &mut PlayerView,
    city: &CityView,
    guard: usize,
    attacks: &[(i32, legatum_core::UnitId, AttackMode)],
    phase: i32,
) -> bool {
    attacks
        .iter()
        .filter(|(p, _, _)| *p == phase)
        .any(|&(_, attacker, mode)| {
            let Some(unit) = projected.units.iter().find(|u| u.id == attacker) else {
                return false;
            };
            projected.me = unit.owner;
            projected.team = projected.team_of(projected.me);
            !crate::analysis::defends_city(projected, &projected.units[guard], city)
                && forecast_attack_mode_quiet(projected, attacker, city.pos, mode).is_some()
        })
}

/// The single-turn combat step also drives the bounded survival clock. It keeps the projected
/// HP, casualties, and city state so the next turn's engine forecasts see the siege's attrition.
fn city_risk_round(
    projected: &mut PlayerView,
    city: &CityView,
    defender: Option<UnitView>,
    attacks: &[(i32, legatum_core::UnitId, AttackMode)],
) -> DefenseRisk {
    if attacks.is_empty() {
        return DefenseRisk::default();
    }
    if let Some(mut unit) = defender {
        // It takes the place of whoever stands there: an ally's guard leaves for the owner's.
        projected
            .units
            .retain(|u| u.id != unit.id && !(u.pos == city.pos && u.military));
        unit.pos = city.pos;
        unit.fortify = 0;
        projected.units.push(unit);
    }
    let guard_at = |projected: &PlayerView| {
        projected
            .units
            .iter()
            .position(|u| u.pos == city.pos && u.military)
    };
    // The garrison's own shot: melee attackers it would likely destroy never arrive.
    if let Some(i) = guard_at(projected).filter(|i| projected.units[*i].ranged > 0) {
        let shooter = projected.units[i].id;
        projected.me = projected.units[i].owner;
        projected.team = projected.team_of(projected.me);
        let shot = attacks
            .iter()
            .filter(|(phase, _, _)| *phase == 1)
            .filter_map(|(_, enemy, _)| {
                let at = projected.units.iter().find(|u| u.id == *enemy)?.pos;
                let f = forecast_attack_mode_quiet(projected, shooter, at, AttackMode::Ranged)?;
                Some((f.win_chance, f.expected_damage_to_defender, *enemy))
            })
            .max_by_key(|(win, damage, enemy)| (*win, *damage, std::cmp::Reverse(*enemy)));
        if let Some((win, damage, enemy)) = shot {
            if win >= 50 {
                projected.units.retain(|u| u.id != enemy);
            } else if let Some(u) = projected.units.iter_mut().find(|u| u.id == enemy) {
                u.hp = (u.hp - damage).max(1);
            }
        }
    }
    let snapshot_hp = city.hp;
    let mut risk = DefenseRisk::default();
    let mut entered = None;
    for &(phase, attacker, mode) in attacks {
        if entered.replace(phase) != Some(phase)
            && let Some(i) = guard_at(projected)
            && guard_steps_out(projected, city, i, attacks, phase)
        {
            projected.units.remove(i);
        }
        let Some(unit) = projected.units.iter().find(|u| u.id == attacker) else {
            continue;
        };
        projected.me = unit.owner;
        projected.team = projected.team_of(unit.owner);
        let Some(forecast) = forecast_attack_mode_quiet(projected, attacker, city.pos, mode) else {
            continue;
        };
        let guard = guard_at(projected);
        let city_hp = projected
            .cities
            .iter()
            .find(|c| c.id == city.id)
            .map_or(0, |c| c.hp);
        // Ranged fire is aimed from the phase's snapshot: once it has broken the city, the
        // rest of the volley is wasted rather than carried into the garrison.
        if phase == 0 && snapshot_hp > 0 && city_hp == 0 {
            continue;
        }
        let hits_city =
            combat::city_tile_defender(city_hp, guard.is_some()) == CityTileDefender::City;
        // Exact kill probability accounts for damaged units, terrain, fortification and faction.
        let killed = forecast.win_chance >= 50;
        if hits_city {
            let target = projected
                .cities
                .iter_mut()
                .find(|c| c.id == city.id)
                .expect("own city");
            // The Walls bar takes its share first (breakable Walls); the rest reaches the HP.
            let to_walls = forecast.walls.map_or(0, |w| w.expected_damage);
            let had_walls = target.walls_hp > 0;
            if killed {
                target.hp = 0;
                target.walls_hp = 0;
            } else {
                target.walls_hp = (target.walls_hp - to_walls).max(0);
                target.hp = (target.hp - (forecast.expected_damage_to_defender - to_walls)).max(1);
            }
            // A broken bar destroys the Walls: the city stops firing (`rules::battle`).
            if had_walls && target.walls_hp == 0 {
                target.walls = false;
                target.walls_level = 0;
                target.walls_max_hp = 0;
                target.citadel = false;
                target.star_fort = false;
            }
            risk.threatened |=
                city.hp - target.hp + city.walls_hp - target.walls_hp >= 30 || killed;
        } else if let Some(i) = guard {
            if killed {
                projected.units.remove(i);
                risk.threatened = true;
                risk.garrison_lost = true;
            } else {
                projected.units[i].hp =
                    (projected.units[i].hp - forecast.expected_damage_to_defender).max(1);
            }
        }
        if mode == AttackMode::Melee {
            if let Some(u) = projected.units.iter_mut().find(|u| u.id == attacker) {
                u.hp -= forecast.expected_damage_to_attacker;
            }
            projected.units.retain(|u| u.hp > 0);
        }
        // A melee win over the last layer (an empty city, or the garrison of a fallen one)
        // captures; ranged fire alone can never capture.
        if killed && mode == AttackMode::Melee && (!hits_city || guard.is_none()) {
            risk.falls = true;
            risk.threatened = true;
            break;
        }
    }
    if risk.falls {
        risk.turns_to_fall = Some(1);
    }
    if projected
        .cities
        .iter()
        .any(|c| c.id == city.id && c.hp == 0)
    {
        risk.turns_to_breach = Some(1);
    }
    risk
}

pub(crate) fn purchased_defender(view: &PlayerView, city: &CityView, kind: UnitKind) -> UnitView {
    let stats = view
        .rule_experiments
        .unit_stats_for(view.faction_of(city.owner), kind);
    UnitView {
        exit_path: None,
        id: UnitId(u32::MAX),
        owner: city.owner,
        kind,
        pos: city.pos,
        hp: legatum_core::data::UNIT_HP,
        moves_left: 0,
        max_moves: crate::analysis::forecast_moves(view, city.owner, kind),
        goto: None,
        path: Vec::new(),
        path_stop_on_block: false,
        automation: None,
        needs_orders: false,
        attack_target: None,
        fortify: 0,
        created_turn: Some(view.turn),
        strength: stats.strength,
        ranged: stats.ranged,
        range: stats.range,
        military: stats.military,
        handicap: legatum_core::handicap::in_view(view, city.owner).strength,
        level: 0,
        xp: None,
        xp_next: None,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
        promotion_choices: None,
        occupation_lock: None,
        upgrade_cost: None,
        upgrade_to: None,
        upgrade_steps: Vec::new(),
        upgrade_breakdown: None,
        upgrade_need: None,
        upgrade_supply_needs: Vec::new(),
        upgrade_supply_blocker: None,
        upgrade_held_back: None,
        upgrade_full_plan: None,
        siege: false,
        siege_offer: None,
        sight: None,
        resting_heal: None,
        disband_saves: None,
        standing_order: None,
        pillage: None,
    }
}

impl crate::scripted::Planner<'_> {
    /// `can_arrive` on this planner's view, memoized for the pass.
    pub(crate) fn arrives(&self, u: &UnitView, target: legatum_core::Hex) -> bool {
        if let Some(hit) = self.arrivals.borrow().get(&(u.id, target)) {
            return *hit;
        }
        let out = can_arrive(self.view(), u, target);
        self.arrivals.borrow_mut().insert((u.id, target), out);
        out
    }

    /// `city_risk` on this planner's view; the attacks are computed once per city per pass.
    pub(crate) fn defense_risk(&self, city: &CityView, defender: Option<UnitView>) -> DefenseRisk {
        let baseline = defender.is_none();
        if baseline && let Some(risk) = self.defense_clocks.borrow().get(&city.id) {
            return *risk;
        }
        let cached = self.city_attacks.borrow().get(&city.id).cloned();
        let attacks = match cached {
            Some(a) => a,
            None => {
                let a =
                    std::rc::Rc::new(city_attacks(self.view(), city, &|u, h| self.arrives(u, h)));
                self.city_attacks.borrow_mut().insert(city.id, a.clone());
                a
            }
        };
        let risk = city_risk_with(self.view(), city, defender, &attacks);
        if baseline {
            self.defense_clocks.borrow_mut().insert(city.id, risk);
        }
        risk
    }
}
