// Private-input one-turn diagnostic. Outputs include private orders/states; keep OUT outside Git.
// Usage: probe STATE MEMORY TAPE OUT [PRE_DEDUPE_ORDERS]
use legatum_ai::Brain;
use legatum_ai::{OpponentMemory, ScriptedBrain};
use legatum_core::events::Attacker;
use legatum_core::{
    AiDifficulty, Event, GameState, Order, PlayerId, UnitId, player_view, resolve_turn,
    validate_orders,
};
use legatum_wasm::tape::Tape;
use serde_json::json;
use std::collections::BTreeMap;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let state: GameState =
        serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    let memory: BTreeMap<PlayerId, OpponentMemory> =
        serde_json::from_str(&std::fs::read_to_string(&args[2]).unwrap()).unwrap();
    let tape = Tape::from_json(&std::fs::read_to_string(&args[3]).unwrap()).unwrap();
    assert_eq!(state.turn, 142, "this case probe expects T142");
    let seat = PlayerId(0);
    let unit = UnitId(215);
    let mut brain = ScriptedBrain::with_difficulty(
        state.player(seat).faction,
        legatum_wasm::session::brain_seed(tape.setup.seed, seat),
        seat,
        AiDifficulty::Hard,
    );
    brain.restore_opponent_memory(memory[&seat].clone());
    let (hard, trace) = brain.order_diagnosis(&player_view(&state, seat));
    std::fs::write(
        format!("{}/hard.json", args[4]),
        serde_json::to_string(&hard).unwrap(),
    )
    .unwrap();
    std::fs::write(
        format!("{}/trace.json", args[4]),
        serde_json::to_string(&trace).unwrap(),
    )
    .unwrap();
    if args.len() < 6 {
        return;
    }
    let pre: Vec<Order> =
        serde_json::from_str(&std::fs::read_to_string(&args[5]).unwrap()).unwrap();
    let recorded = &tape
        .turns
        .iter()
        .find(|t| t.turn == state.turn)
        .unwrap()
        .orders;
    let uid = legatum_core::rules::units::order_unit;
    let trials = [
        (
            "skip",
            hard.iter().find(|o| uid(o) == Some(unit)).unwrap().clone(),
        ),
        (
            "pre_dedupe",
            pre.iter().find(|o| uid(o) == Some(unit)).unwrap().clone(),
        ),
        (
            "explicit",
            recorded[&seat]
                .iter()
                .find(|o| uid(o) == Some(unit))
                .unwrap()
                .clone(),
        ),
    ];
    assert_eq!(hard.iter().filter(|o| uid(o) == Some(unit)).count(), 1);
    for (name, order) in trials {
        let mut orders = hard.clone();
        let index = orders.iter().position(|o| uid(o) == Some(unit)).unwrap();
        orders[index] = order.clone();
        assert_eq!(
            orders
                .iter()
                .filter(|o| uid(o) != Some(unit))
                .collect::<Vec<_>>(),
            hard.iter()
                .filter(|o| uid(o) != Some(unit))
                .collect::<Vec<_>>()
        );
        let errors = validate_orders(&state, seat, &orders);
        let mut all = recorded.clone();
        all.insert(seat, orders);
        let (next, events) = resolve_turn(&state, &all);
        let battles: Vec<_> = events
            .iter()
            .filter(|e| matches!(e,Event::Battle{attacker:Attacker::Unit(id),..} if *id==unit))
            .collect();
        let own_battles = events
            .iter()
            .filter(|e| matches!(e,Event::Battle{attacker_owner,..} if *attacker_owner==seat))
            .count();
        let military: Vec<_> = next
            .units
            .values()
            .filter(|u| u.owner == seat && legatum_core::rules::is_military(u.kind))
            .map(|u| json!({"id":u.id.0,"hp":u.hp,"pos":u.pos}))
            .collect();
        let row = json!({"arm":name,"order":order,"errors":format!("{errors:?}"),"unit":next.units.get(&unit),"battles":battles,"own_battles":own_battles,"military":military});
        std::fs::write(
            format!("{}/{}.json", args[4], name),
            serde_json::to_string_pretty(&row).unwrap(),
        )
        .unwrap();
        println!(
            "{name}: errors={} attacks={} own_battles={} end={:?}",
            errors.len(),
            battles.len(),
            own_battles,
            next.units.get(&unit).map(|u| (u.pos, u.hp))
        );
    }
}
