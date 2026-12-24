# A second tap on the iPhone previewed another tile after the map glided

After a first tap previews an attack or a move, the map glides so that the tile clears the panels. Another tile is then
under the finger, so tapping the same spot again previewed that one. The web has handled this since its phone layout
(`retapsPreview`), and the rule was ported to `crates/client/src/intent.rs` with tests, but nothing in the app called it.

- `legatum_map_tap` now applies it. A long press still uses `legatum_map_pick`.
- The map forgets where the tap landed when the player moves it (a pan, a pinch, the minimap, the recentre button), so a
  tap there afterwards means the tile now under it. The preview itself stays up, and a tap on its tile still confirms.
  The web drops the whole preview on a pan or pinch (`clearTouch`).
- A ported helper with green tests can still be unused. `pub` items in a library crate raise no dead-code warning, so
  search for a caller outside the tests.
