// Scratch (not committed): count overkill bombardment in AI tapes.
use legatum_core::{Event, resolve_turn};
use legatum_wasm::tape::Tape;
fn main() {
    let (mut games, mut with, mut pop, mut events, mut razed, mut strikes) = (0, 0, 0, 0, 0, 0);
    for path in std::env::args().skip(1) {
        let tape = Tape::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut s = tape.initial_state();
        let mut any = false;
        let mut spilled_cities = std::collections::BTreeSet::new();
        for t in &tape.turns {
            let (n, ev) = resolve_turn(&s, &t.orders);
            for e in &ev {
                match e {
                    Event::CityBombarded { overkill, city, .. } if *overkill > 0 => { any = true; pop += overkill; events += 1; spilled_cities.insert(*city); }
                    Event::CityRazed { bombed: true, city, .. } if spilled_cities.contains(city) => razed += 1,
                    Event::Battle { air_strike: true, .. } => strikes += 1,
                    _ => {}
                }
            }
            s = n;
        }
        games += 1; if any { with += 1; }
    }
    println!("games {games} with_spill {with} spill_events {events} pop_killed {pop} cities_destroyed_after_spill {razed} air_strike_battles {strikes}");
}
