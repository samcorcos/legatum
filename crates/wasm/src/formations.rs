//! Deterministic Named Armies plan shared by seat preview and trusted host turn resolution (#4845).
//!
//! Planning lives strictly outside `crates/core` (`legatum_ai::army_plan::plan_formations`).
//! The host expands a seat's Armies into ordinary unit orders plus a host-only `FormationReport`
//! recorded on the order tape so replays never re-run the planner.

use legatum_ai::army_plan::plan_formations;
use legatum_core::{
    Order, PlayerView,
    formations::{self, Formation},
    rules::units::order_unit,
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Preview {
    pub formations: Vec<Formation>,
    pub next_id: u32,
    pub orders: Vec<Order>,
}

/// Preview this turn's updated Armies and the orders their planner will issue alongside `explicit`.
pub(crate) fn preview(v: &PlayerView, explicit: &[Order]) -> Preview {
    if !v.rule_experiments.formations {
        return Preview {
            formations: Vec::new(),
            next_id: v.next_formation_id,
            orders: Vec::new(),
        };
    }
    let (mut formations, next_id, _) = formations::current(v, explicit);
    if formations.is_empty() {
        return Preview {
            formations,
            next_id,
            orders: Vec::new(),
        };
    }
    // Any unit explicitly ordered by hand this turn keeps its manual order and is marked `by_hand`.
    for id in explicit.iter().filter_map(order_unit) {
        for f in &mut formations {
            if f.units.contains(&id) && !f.by_hand.contains(&id) {
                f.by_hand.push(id);
            }
        }
    }
    let orders = plan_formations(v, &formations, explicit);
    Preview {
        formations,
        next_id,
        orders,
    }
}

/// Expand all of this seat's Named Armies into ordinary unit orders plus the host-only report.
pub(crate) fn expand(v: &PlayerView, orders: &mut Vec<Order>) {
    let p = preview(v, orders);
    orders.extend(p.orders);
    orders.push(Order::FormationReport {
        formations: p.formations,
        next_id: p.next_id,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{BrainKind, OrderMap, Session};
    use legatum_core::{
        CityId, GameState, PlayerId, UnitId,
        formations::{FormationAsk, FormationGoal, FormationId},
        player_view, resolve_turn, validate_orders,
    };

    const ME: PlayerId = PlayerId(0);

    fn germany_war() -> GameState {
        let mut file: serde_json::Value = serde_json::from_str(include_str!(
            "../../../tools/sim/fixtures/human-games/air-germany-surge.json"
        ))
        .unwrap();
        let mut state = crate::scenario::decode_state_unchecked(
            &serde_json::from_value(file["state"].take()).unwrap(),
        )
        .unwrap();
        state.setup.rule_experiments.formations = true;
        state
    }

    fn session(s: &GameState) -> Session {
        Session::from_state(s.clone(), |_| BrainKind::Scripted)
    }

    fn eligible_units(s: &GameState) -> Vec<UnitId> {
        let v = player_view(s, ME);
        v.units
            .iter()
            .filter(|u| formations::eligible(ME, u) && u.occupation_lock.is_none())
            .map(|u| u.id)
            .collect()
    }

    fn vesontio(s: &GameState) -> CityId {
        s.cities
            .values()
            .find(|c| c.name == "Vesontio")
            .expect("Vesontio")
            .id
    }

    fn mine(orders: Vec<Order>) -> OrderMap {
        OrderMap::from([(ME, orders)])
    }

    #[test]
    fn preview_matches_host_before_and_after_reload_and_with_multiple_armies() {
        let s = germany_war();
        let target = vesontio(&s);
        let units = eligible_units(&s);
        let home = s.cities.values().find(|c| c.owner == ME).unwrap().id;
        // Split into 2 Armies: one Assault, one Hold (including an Army of 2!).
        let form1 = Order::FormArmy {
            units: units[..units.len() - 2].to_vec(),
            goal: FormationGoal::Assault { city: target },
            name: Some("Western Army".into()),
        };
        let form2 = Order::FormArmy {
            units: units[units.len() - 2..].to_vec(),
            goal: FormationGoal::Hold { city: home },
            name: Some("Home Guard".into()),
        };
        let mut host = session(&s);
        for turn in 0..3 {
            let explicit = if turn == 0 {
                vec![form1.clone(), form2.clone()]
            } else {
                Vec::new()
            };
            let before = host.state.clone();
            let plan = preview(&player_view(&before, ME), &explicit);
            assert!(!plan.orders.is_empty());
            assert!(
                validate_orders(&before, ME, &plan.orders).is_empty(),
                "{:?}",
                validate_orders(&before, ME, &plan.orders)
            );
            let mut loaded =
                Session::from_save_json(&host.save_json(), |_| BrainKind::Scripted).unwrap();
            host.step(&mine(explicit.clone()));
            loaded.step(&mine(explicit.clone()));
            assert_eq!(loaded.state.hash(), host.state.hash());
            let done = &host.last_orders()[&ME];
            assert_eq!(done[explicit.len()..done.len() - 1], plan.orders);
            assert_eq!(
                done.last(),
                Some(&Order::FormationReport {
                    formations: plan.formations,
                    next_id: plan.next_id,
                })
            );
            assert_eq!(
                resolve_turn(&before, host.last_orders()).0.hash(),
                host.state.hash()
            );
        }
        assert_eq!(host.state.player(ME).formations.len(), 2);
        // Stand-in AI does not touch units belonging to active Armies.
        let assigned = formations::all_assigned_units(&player_view(&host.state, ME));
        assert!(
            session(&host.state)
                .stand_in_orders(ME)
                .iter()
                .filter_map(order_unit)
                .all(|id| !assigned.contains(&id))
        );
        // Formations stay private to their owner's view.
        assert!(player_view(&host.state, PlayerId(1)).formations.is_empty());
    }

    #[test]
    fn direct_order_wins_and_stalled_army_holds_without_disbanding() {
        let s = germany_war();
        let target = vesontio(&s);
        let units = eligible_units(&s);
        let form = Order::FormArmy {
            units: units.clone(),
            goal: FormationGoal::Assault { city: target },
            name: None,
        };
        let plan = preview(&player_view(&s, ME), std::slice::from_ref(&form));
        let unit = plan.orders.iter().find_map(order_unit).unwrap();
        let by_hand = Order::SkipUnit { unit };
        let mut host = session(&s);
        host.step(&mine(vec![form.clone(), by_hand.clone()]));
        let done = &host.last_orders()[&ME];
        assert_eq!(
            done.iter().filter(|o| order_unit(o) == Some(unit)).count(),
            1
        );
        assert!(done.contains(&by_hand));

        // Stalled Army does not attack the target city and does not disband.
        let mut v = player_view(&host.state, ME);
        v.formations[0].ask = Some(FormationAsk::Stalled);
        let at = host.state.cities[&target].pos;
        let held = preview(&v, &[]);
        assert_eq!(held.formations.len(), 1);
        assert_eq!(held.formations[0].ask, Some(FormationAsk::Stalled));
        assert!(!held.orders.iter().any(|o| match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => *to == at,
            Order::RangedAttack { target, .. } => *target == at,
            _ => false,
        }));
        // Re-issuing SetArmyGoal clears `ask` and resumes the assault.
        let resume = Order::SetArmyGoal {
            formation: FormationId(0),
            goal: FormationGoal::Assault { city: target },
        };
        assert_eq!(preview(&v, &[resume]).formations[0].ask, None);
    }

    #[test]
    fn forged_report_and_switch_off_change_nothing() {
        let mut s = germany_war();
        let target = vesontio(&s);
        let units = eligible_units(&s);
        let form = Order::FormArmy {
            units,
            goal: FormationGoal::Assault { city: target },
            name: None,
        };
        let forged = Order::FormationReport {
            formations: vec![],
            next_id: 99,
        };
        assert!(!validate_orders(&s, ME, std::slice::from_ref(&forged)).is_empty());

        let mut host = session(&s);
        host.step(&mine(vec![form.clone()]));
        let mut honest = session(&host.state);
        host.step(&mine(vec![forged.clone()]));
        honest.step(&OrderMap::new());
        assert_eq!(host.state.hash(), honest.state.hash());

        s.setup.rule_experiments.formations = false;
        assert!(!validate_orders(&s, ME, std::slice::from_ref(&form)).is_empty());
        let (mut off, mut idle) = (session(&s), session(&s));
        off.step(&mine(vec![form, forged]));
        idle.step(&OrderMap::new());
        assert_eq!(off.state.hash(), idle.state.hash());
        assert!(
            off.last_orders()[&ME]
                .iter()
                .all(|o| !matches!(o, Order::FormationReport { .. }))
        );
    }

    #[test]
    fn ai_view_and_full_player_view_produce_identical_formation_previews() {
        let s = germany_war();
        let target = vesontio(&s);
        let units = eligible_units(&s);
        let form = vec![Order::FormArmy {
            units,
            goal: FormationGoal::Assault { city: target },
            name: None,
        }];
        let full = preview(&player_view(&s, ME), &form);
        let light = preview(&legatum_core::ai_view(&s, ME), &form);
        assert_eq!(full.formations, light.formations);
        assert_eq!(full.orders, light.orders);
        assert_eq!(full.next_id, light.next_id);
    }
}
