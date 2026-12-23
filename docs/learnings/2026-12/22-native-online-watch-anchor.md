# Watching an online game: the view's `me` is not the seat

Date: 2026-12-22
Issue: #2638.

- **The host's observer view moves `me`.** Once a seat's whole team is out, the host's God view (`observer_view_for`) keeps `me` as the seat, but a chosen empire's view (`observer_perspective`) is that empire's own `player_view`: its `me` and `team` are the empire's. Anything on the native session that asks "is the player still in the game?" or "is this the player's?" must use the seat (`ClientSession::me`), not `view.me`, or switching eyes back to the whole map re-tells the player's fall, and the game's end is told from the other empire's side (`as_seat` in `session.rs`).
- **The map drops a view whose `me` changed.** `crate::map::poll` shows an online game as (handle, player) and treats a view for another player under the same handle as gone. A perspective switch therefore gets a new handle (as the AI observer's does), and Swift shows the map again when `online.watch.map` changes.
- **The host forgets the chosen eyes on every join.** `join`, `game_take` and a seat's reset clear `observer_perspective`, so the first view after a reconnect is always the whole map: the client takes the perspective from each view's own `perspective`, never from what it last asked for.
- **Disk on the shared agent VM fills fast.** A debug test binary of `legatum-native` is about 500 MB and each `cargo test -p legatum-native` builds 17 of them; with other lanes building at once the disk ran out mid-link (ld "Bus error", then "No space left"). Build only the test targets you need (`--lib --test online`) and delete the binaries after.
