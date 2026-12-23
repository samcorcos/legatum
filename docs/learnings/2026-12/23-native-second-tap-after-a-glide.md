# A second tap on the iPhone previewed another tile after the map glided

After a first tap previews an attack or a move, the map glides so that the tile clears the panels. Another tile is then
under the finger, so tapping the same spot again previewed that one. The web has handled this since its phone layout
(`retapsPreview`), and the rule was ported to `crates/client/src/intent.rs` with tests, but nothing in the app called it.

- `legatum_map_tap` now applies it. A long press still uses `legatum_map_pick`.
- The map forgets the tap when the player moves it (a pan, a pinch, the minimap, the recentre button). The web does not:
  there, a tap on the same spot after panning still confirms.
- A ported helper with green tests can still be unused. `pub` items in a library crate raise no dead-code warning, so
  search for a caller outside the tests.
