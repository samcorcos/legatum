# 2026-12-31: Attacking a supporter could save the city it was supporting (#4604)

- **Symptom:** a playtest city at 0 HP lost its garrison to one empire's Horseman while another empire attacked the supporter beside it. Nobody captured the city, and it stood empty.
- **Cause:** `movement.rs::reserves` leaves out a unit that is attacked where it stands. Its move then stayed an ordinary claim on the city tile, so the captor choice met a claimant from the owner's side and fell through to "contested by an enemy". `cut_supporters` now takes such a unit out of that choice.
- **Method:** the save's tape replayed exactly in Node with an existing WASM build of the same commit (`Game.new` with the tape's setup, then `end_turn` with the human orders). This took 3 seconds and needed no Rust build. To try other orders for AI seats, mark those seats human in both `setup.players` and `players`, and drop their `ai_opponent_memory` and the `archive`.
