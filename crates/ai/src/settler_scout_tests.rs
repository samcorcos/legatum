//! A Settler beside a rival Scout at Peace (#4643).
use crate::{Brain, ScriptedBrain};
use legatum_core::{AiDifficulty, GameState, Order, PlayerId, UnitId, resolve_turn};
use std::collections::BTreeMap;

const GERMANY: PlayerId = PlayerId(0);
const BYZANTIUM: PlayerId = PlayerId(5);
const SCOUT: UnitId = UnitId(1);
const SPEARMAN: UnitId = UnitId(12);
const SETTLER: UnitId = UnitId(36);

/// Seat 5 of a recorded game at T24. Germany's Scout has just come into view beside the lone
/// Settler, whose Spearman stands three hexes back. The Settler walked on and was captured on T25.
/// Here Germany declares war and its Scout goes for the Settler every turn.
#[test]
fn a_settler_beside_a_rival_scout_meets_its_spearman() {
    let mut state: GameState =
        crate::fixture::load(include_bytes!("fixtures/byzantium-1230/t24.state.json.gz"));
    let mut brain = ScriptedBrain::with_difficulty(
        state.players[5].faction,
        1,
        BYZANTIUM,
        AiDifficulty::Normal,
    );
    let mut founded = false;
    for turn in 24..32 {
        let mut germany = Vec::new();
        if turn > 24 {
            if turn == 25 {
                germany.push(Order::DeclareWar {
                    against: state.players[5].team,
                    breach: false,
                });
            }
            if let Some(settler) = state.units.get(&SETTLER) {
                germany.push(Order::MoveUnit {
                    unit: SCOUT,
                    to: settler.pos,
                });
            }
        }
        let orders = brain.orders(&legatum_core::ai_view(&state, BYZANTIUM));
        state = resolve_turn(
            &state,
            &BTreeMap::from([(GERMANY, germany), (BYZANTIUM, orders)]),
        )
        .0;
        let Some(settler) = state.units.get(&SETTLER) else {
            founded = true;
            break;
        };
        assert_eq!(settler.owner, BYZANTIUM, "captured on T{turn}");
        if turn == 24 {
            assert_eq!(settler.pos, state.units[&SPEARMAN].pos);
        }
    }
    assert!(founded, "the escorted Settler still founds");
    assert_eq!(
        state
            .cities
            .values()
            .filter(|c| c.owner == BYZANTIUM)
            .count(),
        2
    );
}
