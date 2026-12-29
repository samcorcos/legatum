# Every brain gets `ai_view`, never `player_view` (2026-12-29)

Charts during play (#3839) put `PlayerView::history` in full views. The turn planner already used decision-only views, but four other paths gave a brain a full one: pricing a deal, standing in for an absent online player, Training mode's battle search, and the scripted opponents in `crates/rl`. The advisor also plans from the player's own view.

Use `legatum_core::ai_view` (a full view without the record) for anything a brain reads outside an AI seat's own turn. Don't swap such a caller to `ViewDetail::Decisions`: that also drops fields, and one of them, `ProductionOption::no_room`, is read by the Hard mission planner (`mission_wish`), so its orders can change. When a full view gains a field that AI empires should not have, search for `player_view(` near `Brain` and the deal quote, not only the turn planner. `players_get_the_charts_and_no_brain_does` (`crates/wasm/src/session.rs`) checks what the brains are handed.
