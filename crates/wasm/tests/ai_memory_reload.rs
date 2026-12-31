//! A saved game must carry everything the AI remembers between turns: a reload, or a turn planned
//! ahead on another thread, plays the same game as one that never left memory (issue 2410).
use legatum_core::types::ProductionItem;
use legatum_core::{CityId, Hex, Order, PlayerId, UnitId, UnitKind};
use legatum_wasm::session::{BrainKind, Session};
use std::io::Read;

const HUMAN: PlayerId = PlayerId(0);

/// Turn 172 of a Normal game in the air era, the human in seat 0.
fn air_era_game() -> Session {
    let save = include_bytes!("../../../app/e2e/saves/p895-athens-bomber-1916.current.legatum.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(save.as_slice())
        .read_to_string(&mut text)
        .unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    load(&legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap())
}

fn load(save: &str) -> Session {
    Session::from_save_json(save, |_| BrainKind::Scripted).unwrap()
}

/// The human orders of the reported game.
fn human_orders(turn: u32) -> Vec<Order> {
    let go = |unit, q, r| Order::MoveUnit {
        unit: UnitId(unit),
        to: Hex::new(q, r),
    };
    match turn {
        172 => vec![
            go(3, 16, 20),
            Order::BuyItem {
                city: CityId(16),
                item: ProductionItem::Unit {
                    unit: UnitKind::Archer,
                },
            },
        ],
        173 => vec![go(240, 15, 25)],
        174 => vec![go(240, 16, 25), go(3, 17, 20)],
        _ => Vec::new(),
    }
}

#[test]
fn reloading_every_turn_plays_the_same_game() {
    let mut kept = air_era_game();
    let mut reloaded = air_era_game();
    for _ in 0..20 {
        let turn = kept.state.turn;
        reloaded = load(&reloaded.save_json());
        let mut expected = kept.ai_orders();
        let mut actual = reloaded.ai_orders();
        expected.remove(&HUMAN);
        actual.remove(&HUMAN);
        for (seat, orders) in &expected {
            assert_eq!(orders, &actual[seat], "turn {turn}, seat {}", seat.0);
        }
        expected.insert(HUMAN, human_orders(turn));
        kept.step(&expected);
        reloaded.step(&expected);
        assert_eq!(kept.state.hash(), reloaded.state.hash());
    }
}

/// A save made after the AI has planned the turn (issue 2410): the reloaded game plans that turn
/// from the same starting point, so every seat gives the same orders again.
#[test]
fn reloading_after_the_ai_planned_replans_the_same_orders() {
    let mut game = air_era_game();
    for _ in 0..20 {
        let turn = game.state.turn;
        let mut planned = game.ai_orders();
        let mut reloaded = load(&game.save_json());
        let mut again = reloaded.ai_orders();
        planned.remove(&HUMAN);
        again.remove(&HUMAN);
        for (seat, orders) in &planned {
            assert_eq!(orders, &again[seat], "turn {turn}, seat {}", seat.0);
        }
        planned.insert(HUMAN, human_orders(turn));
        game.step(&planned);
    }
}
