//! Print a tape's orders as the engine reads them, one turn a line: `{"turn":1,"orders":{"0":[..]}}`.
//! tape_orders <tape.json>
//! Anything in the file that the engine does not know is gone, so agents can read the orders of a game a stranger
//! uploaded. Only `RenameUnit::name` and the reasons in `explanation` can still hold typed text.
//! `tools/games/daily_games.py` copies this file into older commits and builds it there, so keep it this small.
use legatum_wasm::tape::Tape;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: tape_orders <tape.json>")?;
    let tape = Tape::from_json(&std::fs::read_to_string(path)?)?;
    for turn in &tape.turns {
        println!(
            "{}",
            serde_json::json!({"turn": turn.turn, "orders": turn.orders})
        );
    }
    Ok(())
}
