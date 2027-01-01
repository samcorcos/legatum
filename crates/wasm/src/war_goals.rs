//! One deterministic army plan for the seat preview and trusted turn resolution (#4845).
use legatum_ai::war_goal::{ArmyGoal, army_orders};
use legatum_core::{
    Order, PlayerView,
    rules::units::order_unit,
    war_goals::{self, WarGoal},
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Preview {
    pub goal: Option<WarGoal>,
    pub orders: Vec<Order>,
}

/// The goal this turn and its army's orders beside the ones already given.
pub(crate) fn preview(v: &PlayerView, explicit: &[Order]) -> Preview {
    let goal = if v.rule_experiments.campaigns {
        war_goals::current(v, explicit).0
    } else {
        None
    };
    let Some(mut goal) = goal else {
        return Preview {
            goal: None,
            orders: Vec::new(),
        };
    };
    for id in explicit.iter().filter_map(order_unit) {
        if !goal.by_hand.contains(&id) {
            goal.by_hand.push(id);
        }
    }
    let army = goal
        .army
        .iter()
        .copied()
        .filter(|id| !goal.by_hand.contains(id))
        .collect();
    let open = v
        .cities
        .iter()
        .filter(|c| {
            c.occupied_from == Some(v.me)
                || c.owner == goal.enemy
                    && goal
                        .cities
                        .iter()
                        .any(|t| t.city == c.id && (goal.ask.is_none() || t.taken))
        })
        .map(|c| c.id)
        .collect();
    let target = goal.target(v);
    let orders = army_orders(v, &army, ArmyGoal { target, open }, explicit);
    Preview {
        goal: Some(goal),
        orders,
    }
}

pub(crate) fn expand(v: &PlayerView, orders: &mut Vec<Order>) {
    let p = preview(v, orders);
    orders.extend(p.orders);
    orders.push(Order::WarGoalReport { goal: p.goal });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{BrainKind, OrderMap, Session};
    use legatum_core::{
        CityId, GameState, PlayerId, UnitId, player_view, resolve_turn, validate_orders,
        war_goals::Ask,
    };
    const ME: PlayerId = PlayerId(0);

    /// The recorded German war against the Celts.
    fn war() -> GameState {
        let mut file: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tools/sim/fixtures/human-games/air-germany-surge.json"
        ))
        .unwrap();
        let mut state = crate::scenario::decode_state_unchecked(
            &serde_json::from_value(file["state"].take()).unwrap(),
        )
        .unwrap();
        state.setup.rule_experiments.campaigns = true;
        state
    }

    fn session(s: &GameState) -> Session {
        Session::from_state(s.clone(), |_| BrainKind::Scripted)
    }

    fn take() -> Order {
        Order::SetWarGoal {
            cities: vec![CityId(31)],
        }
    }

    fn mine(orders: Vec<Order>) -> OrderMap {
        OrderMap::from([(ME, orders)])
    }

    fn ordered(orders: &[Order], unit: UnitId) -> usize {
        orders
            .iter()
            .filter(|o| order_unit(o) == Some(unit))
            .count()
    }

    #[test]
    fn the_preview_is_what_the_host_does_before_and_after_a_reload() {
        let s = war();
        let mut host = session(&s);
        for turn in 0..3 {
            let explicit = if turn == 0 { vec![take()] } else { Vec::new() };
            let before = host.state.clone();
            let plan = preview(&player_view(&before, ME), &explicit);
            assert!(!plan.orders.is_empty());
            assert!(validate_orders(&before, ME, &plan.orders).is_empty());
            let mut loaded =
                Session::from_save_json(&host.save_json(), |_| BrainKind::Scripted).unwrap();
            host.step(&mine(explicit.clone()));
            loaded.step(&mine(explicit.clone()));
            assert_eq!(loaded.state.hash(), host.state.hash());
            let done = &host.last_orders()[&ME];
            assert_eq!(done[explicit.len()..done.len() - 1], plan.orders);
            assert_eq!(done.last(), Some(&Order::WarGoalReport { goal: plan.goal }));
            assert_eq!(
                resolve_turn(&before, host.last_orders()).0.hash(),
                host.state.hash()
            );
        }
        assert!(host.state.player(ME).war_goal.is_some());
        let army = war_goals::army(&player_view(&host.state, ME));
        assert!(
            session(&host.state)
                .stand_in_orders(ME)
                .iter()
                .filter_map(order_unit)
                .all(|id| !army.contains(&id))
        );
        assert!(player_view(&host.state, PlayerId(1)).war_goal.is_none());
    }

    #[test]
    fn a_direct_order_wins_and_the_unit_rejoins() {
        let s = war();
        let plan = preview(&player_view(&s, ME), &[take()]);
        let unit = plan.orders.iter().find_map(order_unit).unwrap();
        let by_hand = Order::SkipUnit { unit };
        let mut host = session(&s);
        host.step(&mine(vec![take(), by_hand.clone()]));
        let done = &host.last_orders()[&ME];
        assert_eq!(ordered(done, unit), 1);
        assert!(done.contains(&by_hand));
        if host.state.units.contains_key(&unit) {
            host.step(&OrderMap::new());
            assert_eq!(ordered(&host.last_orders()[&ME], unit), 1);
        }
    }

    #[test]
    fn a_stalled_army_attacks_no_city_until_told_to_press_on() {
        let s = war();
        let mut view = player_view(&s, ME);
        let mut goal = war_goals::current(&view, &[take()]).0.unwrap();
        goal.ask = Some(Ask::Stalled);
        view.war_goal = Some(goal);
        let at = s.cities[&CityId(31)].pos;
        let attacks = |orders: &[Order]| {
            orders.iter().any(|o| match o {
                Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => *to == at,
                Order::RangedAttack { target, .. } => *target == at,
                _ => false,
            })
        };
        let held = preview(&view, &[]);
        assert_eq!(held.goal.unwrap().ask, Some(Ask::Stalled));
        assert!(!attacks(&held.orders));
        assert_eq!(preview(&view, &[take()]).goal.unwrap().ask, None);
    }

    #[test]
    fn a_forged_report_and_the_switch_off_change_nothing() {
        let mut s = war();
        let forged = Order::WarGoalReport { goal: None };
        assert!(!validate_orders(&s, ME, std::slice::from_ref(&forged)).is_empty());
        let mut host = session(&s);
        host.step(&mine(vec![take()]));
        let mut honest = session(&host.state);
        host.step(&mine(vec![forged.clone()]));
        honest.step(&OrderMap::new());
        assert_eq!(host.state.hash(), honest.state.hash());

        s.setup.rule_experiments.campaigns = false;
        assert!(!serde_json::to_string(&s).unwrap().contains("war_goal"));
        assert!(!validate_orders(&s, ME, &[take()]).is_empty());
        let (mut off, mut idle) = (session(&s), session(&s));
        off.step(&mine(vec![take(), forged]));
        idle.step(&OrderMap::new());
        assert_eq!(off.state.hash(), idle.state.hash());
        assert!(
            off.last_orders()[&ME]
                .iter()
                .all(|o| !matches!(o, Order::WarGoalReport { .. }))
        );
    }
}
