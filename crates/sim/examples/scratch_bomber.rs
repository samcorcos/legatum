// Scratch (not committed): replay a save's tape and print the last turn's events at a hex.
use legatum_core::{Event, resolve_turn};
use legatum_wasm::tape::Tape;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let game: serde_json::Value = serde_json::from_str(raw["game"].as_str().unwrap()).unwrap();
    let tape = Tape::from_json(&game["archive"]["tape"].to_string()).unwrap();
    let mut state = tape.initial_state();
    let n = tape.turns.len();
    for (i, t) in tape.turns.iter().enumerate() {
        if i + 1 == n {
            let c = state.cities.values().find(|c| c.pos.q == 23 && c.pos.r == 13).unwrap();
            println!("BEFORE city {} owner {:?} pop {} hp {} walls {}", c.id.0, c.owner, c.population, c.hp, c.walls_hp());
            for u in state.units_at(c.pos) { println!("  unit {} {:?} owner {:?} hp {}", u.id.0, u.kind, u.owner, u.hp); }
        }
        let (s, ev) = resolve_turn(&state, &t.orders);
        if i + 1 == n {
            for e in &ev {
                if let Event::Battle { at, .. } = e { if at.q == 23 && at.r == 13 { println!("{e:?}\n"); } }
                if let Event::CityBombarded{..} | Event::CityRazed{..} | Event::CityCaptured{..} = e { println!("{e:?}"); }
            }
        }
        for e in &ev { if let Event::CityBombarded{overkill, population_lost, city, owner, by, ..} = e { if *overkill > 0 { println!("turn {} city {} owner {:?} by {:?} lost {} overkill {}", t.turn, city.0, owner, by, population_lost, overkill); } } }
        state = s;
        let _ = (s_hash(&state, &t.hash), ());
    }
}
fn s_hash(s: &legatum_core::GameState, h: &str) { if s.hash().to_string() != h { eprintln!("hash mismatch turn {}", s.turn); } }
