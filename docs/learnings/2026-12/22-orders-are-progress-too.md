# Orders not ended yet are progress only this phone has (2026-12-22, #2568)

The native title offers a synced game newer than the phone's own copy, unless the phone has turns the server never got.
Orders given without ending the turn slipped through: the app keeps them in an autosave when it leaves the screen, but
only an ended turn is marked for sending (`cloud.rs`, `mark`), so nothing showed that Continue would drop them.

- **The save itself says so.** `saves::keep` reads the envelope's `pendingOrders` and sets `orders` in the save's meta.
  Its time cannot be used instead: the app also saves on leaving the screen with no orders given, and then the newer
  synced game must still be offered.
- **It isn't marked as unsent.** That would call the game "not synced" and send a turn the player hasn't ended.
- Saves kept before this have no `orders` mark, so they count as having none until they are next kept.
