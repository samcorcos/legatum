# Everything a tap reads must see the War declared this turn (2026-12-23)

- With War queued, the player's own view still says Peace until the turn ends. The iPhone's tap handler answered a tap on
  that enemy by ordering the attack at once, so there was no forecast, and a double tap sent the next unit too. Taps,
  routes, shots, the drawn route and the target tags now read `ClientSession::planning_view`
  (`diplomacy::with_queued_wars`), so the first tap previews as on any enemy. `may_shoot` needs it as well: a rival's
  closed land refuses a shot at Peace. `crates/native/tests/client_fight.rs` pins it for a charge and a shot.
- The strip can hide the fight on a small phone. The session names the tiles it is asking about
  (`ClientSession::subject`) and the map brings them into the part no panel covers (`NativeMap::show_subject`), only
  when one of them is hidden: a map that moved on every tap would put the second tap on another tile.
