# Native lists: choosing the unit already in hand does not move the map (2026-12-21)

- `EngineSide.follow` glides the map only when the selected unit changes. A list that closes and selects a unit must also
  call `focus` with the row's tile, or tapping the unit that was already selected closes the list and nothing moves.
- `select` in `crates/native/src/session.rs` closes only the pages it names. A new page whose rows select something has
  to be added there, or the selection happens under a page that stays open.
- A list's "Idle" is wider than the turn button's "needs orders": a unit that city fire is sure to destroy, or one a
  campaign leads, reads Idle but is never asked. The dock therefore uses the session's decisions, not the row's status.
