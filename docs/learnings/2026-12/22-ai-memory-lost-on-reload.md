## 2026-12-22: Hard forgot its win plan and its intercepted Bombers whenever a game was reloaded

- **Symptom (#2410):** with the same orders, India declared war on turn 174 of a kept game but not after a save and reload.
- **Cause:** `ScriptedBrain::opponent_memory` left out two things the brain remembers between turns: the win plan (`WinPlanMemory`), which dropped the declaration, and where its air strikes met Fighters (`AirMemory`, `bomber_avoid_cover`).
- **Reach:** more than loading a save. The iPhone app plans the AI's next turn on another thread from the same memory (`Session::plan_source`), so each turn planned that way started without either.
- **Fix:** both are in `OpponentMemory`, with defaults so older saves load. No rules version change: the memory sits beside the game state, not in it. `crates/wasm/tests/ai_memory_reload.rs` reloads a turn-172 game every turn and compares every seat's orders.
- **Rule:** a new field on `ScriptedBrain` that must last from one turn to the next goes in `OpponentMemory` in the same change.
- **Still open:** a save made after the AI has planned the turn does not keep the campaign memory that turn started from (`planning_campaigns`), so replanning after the reload can order units differently (seen for India on turn 174 of the same save).
