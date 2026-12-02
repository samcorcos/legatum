## 2026-12-01: Online play trust boundaries (who can change whose moves)

- The engine enforces ownership at resolution, not only at validation: the online host stores a seat's orders even when `validate_orders` refuses some, and `resolve_turn` skips any order whose unit or city belongs to someone else. `rules/foreign_orders_tests.rs` sends every unit, city, air and action order aimed at a rival's and at a teammate's units and city, and checks the resolved state is identical to sending nothing (and that validation refuses each one). A new order variant that names a unit or city belongs in that test.
- Diplomacy is team-wide by design: either teammate's declaration, treaty answer or withdrawal speaks for the team.
- The relay never lets a guest choose a connection id (the Room assigns it), and only the host key opens the tunnel, so guests cannot speak for each other there.
- A per-connection limit on wrong private codes bounds nothing on its own, since a guest can reconnect. The host now also limits wrong codes game-wide (10 a minute, `CodeGuard` in `crates/wasm/src/host/mod.rs`); while the limit holds no code is checked, so the right code waits the minute too.
- The host's browser runs the authoritative engine, so whoever controls the host tab can change any seat's orders or the state. That is inherent to the host-runs-the-game design; guests cannot detect it today.
