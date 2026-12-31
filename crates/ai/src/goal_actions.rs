//! One-time goal actions (`Order::Action`) decided from the fogged view alone.

use legatum_core::kind_set::KindSet;
use legatum_core::orders::Action;
use legatum_core::{Faction, Order, PlayerView, TechId, UnitId, data};
use std::collections::BTreeSet;

/// What the plans weigh a great deed at when they judge its timing and its share of the
/// empire's effort.
pub(crate) const GREAT_DEED_WEIGHT: u32 = 2;
const BROADCAST_LATE_PERCENT: u32 = 85;
const RETIRE_LATE_PERCENT: u32 = 55;
const WILD_LATE_PERCENT: u32 = 70;
const WILD_EXPANSION_PERCENT: u32 = 55;
const WILD_PLAYBOOK_SLACK: u32 = 1;

/// Turn ends a team must stay at its VP target to win (`data::VP_HOLD_TURNS`).
pub(crate) fn hold_turns(_view: &PlayerView) -> u32 {
    legatum_core::data::VP_HOLD_TURNS
}

/// Whether a victory hold started on this turn finishes by `last_turn`.
pub(crate) fn hold_fits_limit(view: &PlayerView) -> bool {
    view.turn.saturating_add(hold_turns(view).saturating_sub(1)) <= last_turn(view)
}

/// The game's last turn (`u32::MAX` when there is no turn limit).
pub(crate) fn last_turn(view: &PlayerView) -> u32 {
    view.turn_limit.unwrap_or(u32::MAX)
}

/// Whether `percent` of the game is gone.
pub(crate) fn is_late(view: &PlayerView, percent: u32) -> bool {
    let length = view.turn_limit.unwrap_or(data::EXPECTED_GAME_TURNS);
    u64::from(view.turn) * 100 >= u64::from(length) * u64::from(percent)
}

/// (vp, target) of the viewer's team.
pub(crate) fn standing(view: &PlayerView) -> Option<(u32, u32)> {
    view.standings
        .iter()
        .find(|s| s.team == view.team)
        .map(|s| (s.vp, s.target))
}

/// Whether taking `vp_after` crosses the target with enough turns to hold, or the game is late.
pub(crate) fn rite_pays(view: &PlayerView, vp_after: u32, late_percent: u32) -> bool {
    let Some((vp, target)) = standing(view) else {
        return false;
    };
    if vp_after <= vp {
        return false;
    }
    let crosses =
        vp < target && vp_after >= target && view.turn + hold_turns(view) <= last_turn(view);
    crosses || is_late(view, late_percent) || crate::missions::great_deed_finishes(view)
}

/// An enemy army next to one of our cities makes a lasting sacrifice unsafe.
fn city_under_threat(view: &PlayerView) -> bool {
    cities_under_threat(view, |_| true)
}

/// An enemy army next to one of our cities that `shrinks` picks.
fn cities_under_threat(view: &PlayerView, shrinks: impl Fn(legatum_core::CityId) -> bool) -> bool {
    let mine: Vec<_> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me && shrinks(c.id))
        .collect();
    view.units.iter().any(|u| {
        if !data::unit_stats(u.kind).military || u.owner == view.me {
            return false;
        }
        let range = if u.owner.is_barbarian() {
            if view.barbarians_spare_me() {
                return false;
            }
            2
        } else if view.teams_at_war(view.team, view.team_of(u.owner)) {
            3
        } else {
            return false;
        };
        mine.iter().any(|c| c.pos.distance(u.pos) <= range)
    })
}

/// Whether Athens broadcasts now.
fn broadcast_now(view: &PlayerView, normal: bool) -> bool {
    let Some(b) = &view.actions.broadcast else {
        return false;
    };
    if view.faction_of(view.me) != Faction::Athens || b.blocker.is_some() {
        return false;
    }
    let Some((vp, target)) = standing(view) else {
        return false;
    };
    if vp >= target {
        return is_late(view, BROADCAST_LATE_PERCENT);
    }
    if normal {
        let crosses = vp + GREAT_DEED_WEIGHT >= target;
        return (crosses && hold_fits_limit(view))
            || is_late(view, BROADCAST_LATE_PERCENT)
            || crate::missions::great_deed_finishes(view);
    }
    rite_pays(view, vp + GREAT_DEED_WEIGHT, BROADCAST_LATE_PERCENT)
}

/// Sparta's retirement window: the deed reaches target with time to hold, or late game
/// (Normal Sparta gathers/retires once within 1 VP of target or from turn 165).
pub(crate) fn retire_window(view: &PlayerView, normal: bool) -> bool {
    let Some((vp, target)) = view.actions.retire.as_ref().and_then(|_| standing(view)) else {
        return false;
    };
    let net = vp + GREAT_DEED_WEIGHT;
    // A mission under way asks for the deed, and it scores as soon as the rest of the mission is done.
    crate::missions::wants_great_deed(view)
        || (normal && (net + 1 >= target || view.turn >= 165))
        || rite_pays(view, net, RETIRE_LATE_PERCENT)
}

/// Whether veterans may start to retire: enough exist to finish, or the mission that asks for
/// them is under way, the rest are in training and there is time for them. The count lasts as
/// long as the mission.
pub(crate) fn enough_to_retire(
    view: &PlayerView,
    veterans: usize,
    need: usize,
    skip: impl Fn(UnitId) -> bool,
) -> bool {
    use crate::goal_sparta_wild::{retire_turns, students};
    veterans >= need
        || (crate::missions::wants_great_deed(view)
            && students(view, &skip).len() >= need
            && retire_turns(view, &skip)
                .is_some_and(|t| view.turn.saturating_add(t as u32) <= last_turn(view)))
}

/// Veterans to retire this turn (weakest first, never emptying a threatened city before 95%
/// unless Normal Sparta's retirement finishes a mission that reaches the victory target). Units in
/// `protected_units` are never retired.
fn retire_units(
    view: &PlayerView,
    normal: bool,
    protected_units: &BTreeSet<UnitId>,
) -> Vec<UnitId> {
    let Some(r) = &view.actions.retire else {
        return Vec::new();
    };
    let need = usize::from(r.target.saturating_sub(r.retired));
    let mut eligible_total = 0usize;
    let mut ready: Vec<(u8, i32, UnitId)> = Vec::new();
    for v in &r.veterans {
        if protected_units.contains(&v.unit) {
            continue;
        }
        eligible_total += 1;
        if v.blocker.is_none()
            && let Some(u) = view.units.iter().find(|u| u.id == v.unit)
        {
            ready.push((v.level, u.hp, v.unit));
        }
    }
    let Some((vp, target)) = standing(view) else {
        return Vec::new();
    };
    // One veteran per Agoge city: retire as they arrive.
    let skip = |id| protected_units.contains(&id);
    if need == 0 || ready.is_empty() || !enough_to_retire(view, eligible_total, need, skip) {
        return Vec::new();
    }
    ready.sort();
    let chosen: Vec<UnitId> = ready.iter().take(need).map(|(_, _, id)| *id).collect();
    let net = vp + GREAT_DEED_WEIGHT;
    if net <= vp || !retire_window(view, normal) {
        return Vec::new();
    }
    // A retired veteran leaves his city; one it can't spare stays while an army is at the gate.
    let empties_a_city = chosen.iter().any(|id| {
        let at = view.units.iter().find(|u| u.id == *id).map(|u| u.pos);
        at.is_some_and(|at| {
            !view.units.iter().any(|u| {
                u.owner == view.me
                    && u.military
                    && u.kind != legatum_core::UnitKind::Scout
                    && u.pos == at
                    && !chosen.contains(&u.id)
            })
        })
    });
    let wins = normal
        && chosen.len() == need
        && crate::missions::great_deed_finishes(view)
        && vp + crate::missions::great_deed_points(view) >= target;
    if empties_a_city && city_under_threat(view) && !wins && !is_late(view, 95) {
        return Vec::new();
    }
    chosen
}

/// Celts' Raise the Warbands window: the deed reaches the target with time to hold, or late game.
pub(crate) fn wild_window(
    view: &PlayerView,
    decisions: &crate::DecisionParams,
    normal: bool,
) -> bool {
    if view.actions.wild.is_none() {
        return false;
    }
    let Some((vp, target)) = standing(view) else {
        return false;
    };
    let gain = GREAT_DEED_WEIGHT;
    let held = view.faction_goal.as_ref().is_some_and(|g| g.done);
    let base = vp.saturating_sub(if held { gain } else { 0 });
    if crate::missions::great_deed_finishes(view) {
        return true;
    }
    if base >= target {
        return false;
    }
    let time_to_hold = if normal {
        hold_fits_limit(view)
    } else {
        view.turn + hold_turns(view) <= last_turn(view)
    };
    if crate::celts_playbook::playbook(view, decisions.celts_playbook, crate::celts_playbook::WILD)
    {
        let slack = if normal { 0 } else { WILD_PLAYBOOK_SLACK };
        return (base + gain + slack >= target && time_to_hold)
            || is_late(view, decisions.celts_wild_late as u32);
    }
    (base + gain >= target && time_to_hold) || is_late(view, WILD_LATE_PERCENT)
}

/// Celts call Wild once expansion is done (founding later breaks the goal until next call).
fn wild_now(view: &PlayerView, decisions: &crate::DecisionParams, normal: bool) -> bool {
    let Some(w) = &view.actions.wild else {
        return false;
    };
    if view.faction_of(view.me) != Faction::Celts
        || w.blocker.is_some()
        || w.with_camp >= w.cities
        || !wild_window(view, decisions, normal)
    {
        return false;
    }
    if crate::celts_playbook::playbook(view, decisions.celts_playbook, crate::celts_playbook::WILD)
    {
        return w.with_camp + w.sites.len() as i32 >= w.cities;
    }
    // A call that can't give every city a camp would only add raiders: wait until each has room.
    (w.sites.len() as i32) >= w.cities
        && (is_late(view, WILD_EXPANSION_PERCENT) || expansion_done(view))
}

fn expansion_done(view: &PlayerView) -> bool {
    let settler = legatum_core::ProductionItem::Unit {
        unit: legatum_core::UnitKind::Settler,
    };
    if view
        .units
        .iter()
        .any(|u| u.owner == view.me && u.kind == legatum_core::UnitKind::Settler)
        || view.cities.iter().filter(|c| c.owner == view.me).any(|c| {
            c.detail.as_ref().is_some_and(|d| {
                d.producing == Some(settler) || d.production_queue.contains(&settler)
            })
        })
    {
        return false;
    }
    let faction = view.faction_of(view.me);
    !crate::scripted::Planner::new(
        view,
        crate::Knobs::for_faction(faction),
        faction,
        u64::from(view.turn),
    )
    .expansion_room()
}

/// The free-technology picks of a received broadcast: the best-valued technologies the empire
/// can take now, following up with the ones its picks unlock. `value` is the AI's research
/// valuation of a technology.
pub(crate) fn pick_free_techs(
    view: &PlayerView,
    pending: u8,
    value: impl Fn(TechId) -> i32,
) -> Vec<TechId> {
    let initial_known: KindSet<TechId> = view.research.known.iter().copied().collect();
    let allowed: Option<KindSet<TechId>> = view
        .actions
        .free_techs
        .as_ref()
        .filter(|f| !f.choices.is_empty())
        .map(|f| f.choices.iter().copied().collect());
    let mut picks: Vec<TechId> = Vec::new();
    // Free techs must each be immediately researchable against the empire's known set when
    // validated (`actions::validate_action`).
    while picks.len() < usize::from(pending) {
        let best = TechId::ALL
            .iter()
            .copied()
            .filter(|t| !picks.contains(t))
            .filter(|t| allowed.as_ref().is_none_or(|a| a.contains(t)))
            .filter(|t| {
                legatum_core::eras::researchable_with(view.rule_experiments, &initial_known, *t)
            })
            .max_by_key(|t| {
                (
                    value(*t),
                    data::tech_stats(view.rule_experiments, *t).cost,
                    std::cmp::Reverse(*t),
                )
            });
        let Some(tech) = best else { break };
        picks.push(tech);
    }
    picks
}

/// The planned `orders` with this turn's goal actions added.
#[cfg(test)]
pub fn with_goal_actions(
    view: &PlayerView,
    orders: &mut Vec<Order>,
    decisions: &crate::DecisionParams,
) {
    with_goal_actions_for_difficulty(view, orders, decisions, false, &BTreeSet::new());
}

/// Like `with_goal_actions`, applying Normal-only goal guardrails (such as Normal Egypt's Royal
/// Tomb readiness checks) when `normal` is true while leaving Very Easy/Easy unchanged, and skipping
/// any unit in `protected_units` (e.g. Sparta's `RetireVeteran`).
pub fn with_goal_actions_for_difficulty(
    view: &PlayerView,
    orders: &mut Vec<Order>,
    decisions: &crate::DecisionParams,
    normal: bool,
    protected_units: &BTreeSet<UnitId>,
) {
    orders.extend(goal_actions_inner(view, decisions, normal, protected_units));
}

/// The goal actions this brain orders this turn, from the view alone (non-Normal defaults).
#[cfg(test)]
pub fn goal_actions(view: &PlayerView) -> Vec<Order> {
    let d = crate::DecisionParams::default();
    goal_actions_inner(view, &d, false, &BTreeSet::new())
}

/// The goal actions a Normal brain orders this turn, from the view alone.
#[cfg(test)]
pub fn goal_actions_normal(view: &PlayerView) -> Vec<Order> {
    let d = crate::DecisionParams::default();
    goal_actions_inner(view, &d, true, &BTreeSet::new())
}

fn goal_actions_inner(
    view: &PlayerView,
    decisions: &crate::DecisionParams,
    normal: bool,
    protected_units: &BTreeSet<UnitId>,
) -> Vec<Order> {
    let mut out = Vec::new();
    let mut push = |action| out.push(Order::Action { action });
    if let Some(free) = &view.actions.free_techs {
        let faction = view.faction_of(view.me);
        let planner = crate::scripted::Planner::new(
            view,
            crate::Knobs::for_faction(faction),
            faction,
            u64::from(view.turn),
        );
        let techs = pick_free_techs(view, free.pending, |t| planner.tech_value(t));
        if !techs.is_empty() {
            push(Action::ChooseFreeTechs { techs });
        }
    }
    if !legatum_core::missions::great_deed_allowed(view, view.faction_of(view.me)) {
        return out;
    }
    if broadcast_now(view, normal) {
        push(Action::Broadcast);
    }
    for unit in retire_units(view, normal, protected_units) {
        push(Action::RetireVeteran { unit });
    }
    if wild_now(view, decisions, normal) {
        push(Action::CallTheWild);
    }
    // Egypt's royal tomb: start, pause or resume the work (`goal_tomb.rs`).
    if let Some(action) = crate::goal_tomb::tomb_action(view, normal) {
        push(action);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, assert_valid, off};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::orders::Action;
    use legatum_core::rules::actions::{BroadcastView, FreeTechsView};
    use legatum_core::view::TeamStanding;
    use legatum_core::{CityId, PlayerId, TeamId};

    #[test]
    fn shipped_search_brain_applies_normal_celts_wild_recall_and_closer_timing() {
        use crate::Brain;
        use legatum_core::rules::actions::{WildSiteView, WildView};
        let celts_view = |turn: u32, vp: u32, target: u32, with_camp: i32| {
            let mut v = ViewBuilder::new(30, 20)
                .faction(Faction::Celts)
                .city(1, ME, off(3, 3), 4)
                .city(2, ME, off(12, 3), 4)
                .build();
            crate::fixture::begin_great_deed(&mut v);
            v.turn = turn;
            v.turn_limit = None;
            v.standings = vec![TeamStanding {
                team: TeamId(0),
                members: vec![ME],
                vp,
                target,
                victory_hold: None,
                fought: true,
            }]
            .into();
            let sites = [
                WildSiteView {
                    city: CityId(1),
                    at: off(4, 3),
                },
                WildSiteView {
                    city: CityId(2),
                    at: off(13, 3),
                },
            ]
            .into_iter()
            .take((2 - with_camp).max(0) as usize)
            .collect();
            v.actions.wild = Some(WildView {
                blocker: None,
                sites,
                with_camp,
                cities: 2,
                called_turn: (with_camp > 0).then_some(turn.saturating_sub(15)),
            });
            v
        };
        let calls_wild = |v: &PlayerView| {
            let mut brain = crate::search::SearchBrain::new(
                crate::ScriptedBrain::with_difficulty(
                    Faction::Celts,
                    42,
                    ME,
                    legatum_core::AiDifficulty::Normal,
                ),
                crate::search::SearchConfig::experimental_full(),
            );
            brain.orders(v).contains(&Order::Action {
                action: Action::CallTheWild,
            })
        };
        // Non-closing Wild holds at T210 (70%) and at 7/10 VP (slack=0), firing at T285 (95%).
        assert!(!calls_wild(&celts_view(210, 5, 10, 1)));
        assert!(!calls_wild(&celts_view(180, 7, 10, 1)));
        assert!(calls_wild(&celts_view(285, 5, 10, 1)));
        // Closing Wild (8/10 -> 10/10) fires immediately even with an existing sack/rite camp
        // (`with_camp = 1`, `sites.len() = 1 < cities = 2`), which previously stalled in SearchBrain.
        assert!(calls_wild(&celts_view(180, 8, 10, 1)));
    }

    fn standing(vp: u32, target: u32) -> Vec<TeamStanding> {
        vec![TeamStanding {
            team: TeamId(0),
            members: vec![ME, PlayerId(1)],
            vp,
            target,
            victory_hold: None,
            fought: true,
        }]
    }

    fn athens(turn: u32, vp: u32, target: u32) -> PlayerView {
        let mut v = ViewBuilder::new(30, 20)
            .faction(Faction::Athens)
            .city(1, ME, off(3, 3), 5)
            .city(3, ENEMY, off(20, 10), 5)
            .build();
        crate::fixture::begin_great_deed(&mut v);
        v.turn = turn;
        v.turn_limit = None;
        v.standings = standing(vp, target).into();
        v.actions.broadcast = Some(BroadcastView {
            techs_each: 3,
            blocker: None,
            receivers: vec![ENEMY],
        });
        v
    }

    fn broadcasts(v: &PlayerView) -> bool {
        goal_actions(v).contains(&Order::Action {
            action: Action::Broadcast,
        })
    }

    #[test]
    fn the_broadcast_waits_for_the_target_or_the_late_game() {
        assert!(!broadcasts(&athens(20, 3, 20)), "never early by reflex");
        assert!(!broadcasts(&athens(90, 5, 20)), "not mid-game for one deed");
        assert!(
            broadcasts(&athens(80, 18, 20)),
            "it takes the team to the target"
        );
        assert!(
            broadcasts(&athens(260, 5, 20)),
            "late: rivals' techs matter little"
        );
        let mut v = athens(260, 5, 20);
        v.actions.broadcast.as_mut().unwrap().blocker = Some("no rival".into());
        assert!(!broadcasts(&v));
    }

    #[test]
    fn a_received_broadcast_is_spent_on_valuable_technologies_within_its_current_era() {
        let v = ViewBuilder::new(24, 18)
            .city(1, ME, off(3, 3), 4)
            .city(3, ENEMY, off(20, 10), 5)
            .build();
        let known = v.research.known.clone();
        let open: Vec<TechId> = v.research.available.iter().map(|o| o.tech).collect();
        assert!(open.len() >= 2);
        // The valuation decides: the last open tech is worth most, then whatever it unlocks.
        let favourite = *open.last().unwrap();
        let picks = pick_free_techs(&v, 3, |t| if t == favourite { 1000 } else { 0 });
        assert_eq!(picks.len(), 3);
        assert_eq!(picks[0], favourite);
        let mut seen: KindSet<TechId> = known.iter().copied().collect();
        for t in &picks {
            assert_eq!(
                legatum_core::eras::era_of_tech(*t),
                legatum_core::eras::current_era(&known.iter().copied().collect()),
                "{t:?} picked outside the receiver's current era"
            );
            seen.insert(*t);
        }
        // A tree with nothing left to pick returns fewer.
        assert!(pick_free_techs(&v, 0, |_| 1).is_empty());
    }

    #[test]
    fn a_receiver_orders_a_valid_choice_through_its_brain() {
        let mut v = ViewBuilder::new(24, 18)
            .city(1, ME, off(3, 3), 4)
            .city(3, ENEMY, off(20, 10), 5)
            .build();
        v.actions.free_techs = Some(FreeTechsView {
            pending: 3,
            from: Some(ENEMY),
            captured: None,
            choices: v.research.available.iter().map(|t| t.tech).collect(),
        });
        let mut brain = ScriptedBrain::new(Faction::Switzerland, 7, ME);
        let orders = brain.orders(&v);
        assert_valid(&v, &orders);
        let chosen: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::Action {
                    action: Action::ChooseFreeTechs { techs },
                } => Some(techs.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(chosen.len(), 1);
        assert_eq!(chosen[0].len(), 3);
        // Nothing pending: no choice is ordered, and none is made on a rival's behalf.
        v.actions.free_techs = None;
        assert!(
            !ScriptedBrain::new(Faction::Switzerland, 7, ME)
                .orders(&v)
                .iter()
                .any(|o| matches!(o, Order::Action { .. }))
        );
    }
}
