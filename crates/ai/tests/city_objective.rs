//! Recorded second-target regression. See fixtures/campaign-leash-t131.md.
mod common;
use legatum_ai::search::joint_tactics::objective;
use legatum_core::{CityId, GameState, PlayerId, UnitId, player_view, rules::units::order_unit};

fn recorded() -> GameState {
    // Rules 139 recorded Objective and Goal chronicle entries that no longer exist.
    // Keep the original recording intact and omit only those events in this test.
    let mut raw: serde_json::Value =
        common::load_gz(include_bytes!("fixtures/campaign-leash-t131.json.gz"));
    raw["history"]["chronicle"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["kind"] != "Objective" && e["kind"] != "Goal");
    serde_json::from_value(raw).unwrap()
}

/// The whole army takes the named city, and the three Riflemen beside it don't leave for another.
#[test]
fn a_war_goal_keeps_the_army_on_allahabad() {
    let state = recorded();
    let view = player_view(&state, PlayerId(0));
    let target = CityId(31);
    let city = state.cities[&target].pos;
    legatum_ai::war_goal::OPT.set(
        std::env::var("WG_OPT")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(0),
    ); // DEV
    let army = legatum_core::war_goals::army(&view).into_iter().collect();
    let goal = legatum_ai::war_goal::ArmyGoal {
        target: Some(target),
        open: [target].into(),
    };
    let orders = legatum_ai::war_goal::army_orders(&view, &army, goal, &[]);
    for id in [198, 209, 236].map(UnitId) {
        let o = orders.iter().find(|o| order_unit(o) == Some(id)).unwrap();
        if let Some(to) = common::move_destination(o) {
            assert!(
                to.distance(city) <= state.units[&id].pos.distance(city),
                "{o:?}"
            );
        }
    }
    assert!(
        orders
            .iter()
            .any(|o| common::move_destination(o) == Some(city))
    );
}

#[test]
fn allahabad_is_the_only_objective() {
    let state = recorded();
    assert_eq!(state.turn, 131);
    let view = player_view(&state, PlayerId(0));
    let members = [UnitId(198), UnitId(209), UnitId(236)];
    let target = CityId(31);
    let city = state.cities[&target].pos;
    let plan = objective::plan(&view, target, &members, 0).expect("assault");
    assert_eq!(plan.orders.len(), members.len());
    for o in &plan.orders {
        let id = order_unit(o).unwrap();
        assert!(members.contains(&id));
        if let Some(to) = common::move_destination(o) {
            assert!(
                to.distance(city) <= state.units[&id].pos.distance(city),
                "{o:?}"
            );
        }
    }
    assert!(
        plan.orders
            .iter()
            .any(|o| common::move_destination(o) == Some(city))
    );
    let mut reversed = members;
    reversed.reverse();
    assert_eq!(
        plan.orders,
        objective::plan(&view, target, &reversed, 0).unwrap().orders
    );
}
