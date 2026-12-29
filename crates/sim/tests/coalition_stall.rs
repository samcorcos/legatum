//! Regression: held-out coalition game 910030, rotation 4 (solo teams, Standard, Normal
//! scripted AIs) ran to the 1,200-turn cap. Every team had banked its seven permanent VP,
//! ties at 80% made the lowest TeamId the coalition target, so
//! whoever touched 8 of 10 VP was dogpiled until the tie moved again. With
//! a tie at the top no longer a coalition target, the same game ends (turn 408 when fixed).
//!
//! The test now plays 910044. With missions scoring, games in this rotation all run to the
//! 500-turn limit, and about two in five end there in a VP tie: a draw, not a stall (16 of seeds
//! 910020-910059 before rules 197 and 19 after). 910030 and 910036, played here before, are such
//! draws or one point from it. 910044 has a sole leader 3 or more VP clear on both rules
//! (`docs/learnings/2026-12/29-coalition-stall-test-was-a-vp-tie.md`).
use legatum_core::{Faction, GameSetup, TeamId};
use legatum_wasm::session::{BrainKind, Session};

#[test]
fn held_out_coalition_stall_seed_finishes() {
    let mut setup = GameSetup::all_ai(910044);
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
