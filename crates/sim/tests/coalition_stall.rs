//! Regression: held-out coalition game 910030, rotation 4 (solo teams, Standard, Normal
//! scripted AIs) ran to the 1,200-turn cap. Every team had banked its seven permanent VP,
//! ties at 80% made the lowest TeamId the coalition target, so
//! whoever touched 8 of 10 VP was dogpiled until the tie moved again. With
//! a tie at the top no longer a coalition target, the same game ends (turn 408 when fixed).
//!
//! Since the AI routes around its own occupation-locked cities (#2104), 910030 itself ends in
//! a VP tie at the 500-turn limit (a draw, not a stall). The test now plays its neighbour
//! 910036, the slowest of 910031-910036 in the same rotation (an outright win on turn 429), and
//! still requires a winner.
use legatum_core::{Faction, GameSetup, TeamId};
use legatum_wasm::session::{BrainKind, Session};

#[test]
fn held_out_coalition_stall_seed_finishes() {
    let mut setup = GameSetup::all_ai(910036);
    setup.turn_limit = None;
    for (seat, p) in setup.players.iter_mut().enumerate() {
        p.faction = Faction::ALL[(seat + 4) % 8];
        p.team = TeamId(seat as u8);
    }
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    session.history = None;
    // `turn_limit: None` falls back to `DEFAULT_TURN_LIMIT` (500); 900 still fails long before
    // the old 1,200-turn stall, and a draw at the limit fails the winner check below.
    while !session.state.finished && session.state.turn < 900 {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    assert!(
        session.state.finished && session.state.winner.is_some(),
        "stalled at turn {}",
        session.state.turn
    );
}
