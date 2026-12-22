# Native lists: choosing the unit already in hand does not move the map (2026-12-21)

- `EngineSide.follow` glides the map only when the selected unit changes. A list that closes and selects a unit must also
  call `focus` with the row's tile, or tapping the unit that was already selected closes the list and nothing moves.
- `select` in `crates/native/src/session.rs` closes only the pages it names. A new page whose rows select something has
  to be added there, or the selection happens under a page that stays open.
- A row's status is not the turn button's "needs orders", in either direction. A unit that city fire is sure to destroy,
  or one a campaign leads, reads Idle but is never asked; a Hoplite that holds its place reads Fortified and is asked
  (`p894-rects-t36`: "8 idle", nine waiting). The web's order put that Hoplite last, so once the idle ones had orders the
  button would have pointed at a row off the screen. The pages therefore sort, count and outline by the session's
  decisions (`crates/native/src/lists.rs`), over the web's order.
- Rust's `to_lowercase` order is not `localeCompare`: "Königsberg" sorted after "Kyoto". No playtest save had such a pair;
  the made one (`lists-long.current.legatum`) did, and the parity test failed on it. Fold accents before sorting names.
