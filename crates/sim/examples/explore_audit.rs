//! How often auto-explore hands a unit back to its human owner in a recorded game.
//! explore_audit <tape.json> [initial_state.json]
//!
//! Replays the tape. On every turn where a human seat had units on auto-explore (the client
//! regenerates one `SetAutomation` order per such unit each turn), it counts the hand-backs
//! (`AutomationStopped` events) twice from the same state:
//!   recorded  the turn as played (the explore planner of the build that recorded the game)
//!   current   the same turn with each automated unit's order replaced by this build's
//!             `explore_step`, planned from the seat's own view
//! The game itself always continues from the recorded orders, so both columns see the same
//! positions. Prints one line per hand-back and a summary by reason.
use legatum_core::{Event, Order, PlayerId, player_view, resolve_turn};
use legatum_wasm::tape::Tape;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let tape = Tape::from_json(&std::fs::read_to_string(&a[1])?)?;
    let mut state = match a.get(2) {
        Some(p) => legatum_wasm::json::parse_state_for_rehash(&std::fs::read_to_string(p)?)?,
        None => tape.initial_state(),
    };
    let humans: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.is_human)
        .map(|p| p.id)
        .collect();
    let mut totals: BTreeMap<(&str, String), u32> = BTreeMap::new();
    let mut automated_turns = 0u32;
    // Turns the current planner keeps a unit on auto-explore without moving it (resting,
    // cornered, or waiting for a unit to clear the way).
    let mut idle = 0u32;
    let mut first_mismatch = None;
    for turn in &tape.turns {
        let mut current = turn.orders.clone();
        let mut automated: BTreeSet<_> = BTreeSet::new();
        for &seat in &humans {
            let Some(list) = current.get_mut(&seat) else {
                continue;
            };
            let view = player_view(&state, seat);
            for o in list.iter_mut() {
                if let Order::SetAutomation { unit, .. } = o {
                    if !state.units.contains_key(unit) {
                        continue;
                    }
                    automated.insert(*unit);
                    if let Some(planned) = legatum_ai::explore_step(&view, *unit) {
                        if let Order::SetAutomation {
                            automation: Some(_),
                            path,
                            ..
                        } = &planned
                            && path.is_empty()
                        {
                            idle += 1;
                        }
                        *o = planned;
                    }
                }
            }
        }
        let (next, events) = resolve_turn(&state, &turn.orders);
        if !automated.is_empty() {
            automated_turns += automated.len() as u32;
            let (_, alt) = resolve_turn(&state, &current);
            for (label, evs) in [("recorded", &events), ("current", &alt)] {
                for e in evs {
                    if let Event::AutomationStopped {
                        unit, reason, at, ..
                    } = e
                        && automated.contains(unit)
                    {
                        println!(
                            "T{} {label:8} unit {} at {at:?}: {reason:?}",
                            state.turn, unit.0
                        );
                        *totals.entry((label, format!("{reason:?}"))).or_default() += 1;
                    }
                }
            }
        }
        if first_mismatch.is_none()
            && legatum_wasm::tape::parse_hash(&turn.hash).ok() != Some(next.hash())
        {
            first_mismatch = Some(turn.turn);
        }
        state = next;
    }
    println!("unit-turns on auto-explore: {automated_turns} (current planner idles {idle})");
    println!("replay diverges from the recorded hashes from turn: {first_mismatch:?}");
    for label in ["recorded", "current"] {
        let by: Vec<_> = totals
            .iter()
            .filter(|((l, _), _)| *l == label)
            .map(|((_, r), n)| format!("{r} {n}"))
            .collect();
        let sum: u32 = totals
            .iter()
            .filter(|((l, _), _)| *l == label)
            .map(|(_, n)| n)
            .sum();
        println!("{label}: {sum} hand-backs ({})", by.join(", "));
    }
    Ok(())
}
