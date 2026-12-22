# 2026-12-22: a finished game's view is one turn ahead of its ending

Issue 2466. `rules::resolve_turn` records the win and then moves the turn on, so `view.turn` of a finished game is the
turn after the one it was won on. A game that ends at its turn limit hid this, because the end plate capped the turn at
the limit. A win by a hold, the last capital or elimination read "Turn 203" over charts that end at 202. Take the ending's
turn from the chronicle's `Won` or `Drawn` (`gameOutcome.ts::endTurn`, `moments.rs::end_turn`), never from `view.turn`, and do it
in every place that names the turn: changing only the plate left the map's counter a turn ahead of it.

Parity tests between the web and Rust reports can't catch a mistake both make: razing a city you had captured counted
as "1 lost" in both. Assert the expected totals as well as the agreement.
