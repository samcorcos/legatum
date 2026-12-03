# A history series added after a game began knocked the whole record out of step

`history::record` appends one sample per empire per turn and restarts the record at the current turn when any series no longer has one entry per recorded turn. When `era` was added, `record` pushed it every turn while the alignment check only accepted it empty or full. A game whose record began before `era` existed therefore got a one-entry `era` on the next turn, failed the check the turn after, and lost every earlier turn of its history.

Adding `production` and `territory` (rules 86) fixed this the general way: a later-added series is pushed only while it has exactly as many entries as `vp`. One that starts empty in an older record stays empty for that game, the rest of the record keeps going, and the post-game report hides a chart choice whose series is empty for every empire (`growthMetrics` in `app/src/postgame.ts`). A test in `history.rs` (`inconsistent_history_restarts_at_this_turn`) clears all three later series mid-game and checks the record keeps its first turn.

When adding another history series: give it `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, add it to the empty-or-full list in `record`'s alignment check, guard its push on `len() == n`, and make the report treat an empty series as "not recorded" rather than zero.
