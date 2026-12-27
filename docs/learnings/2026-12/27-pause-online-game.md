# 27 December 2026: pausing an online game

- `Game::can_resolve` is the one gate for both ways a turn ends (everyone Ready, the timer) and for a disconnect, so a pause is one check there plus an early return in `tick_turn_timer`.
- `TurnTimer::Paused` already existed and means "restart from the full interval". A player's pause is `Held`, which keeps the time left. Using `Paused` would have let players refill the clock by pausing.
- The `pause` message names the state wanted, never a toggle: two players pressing Pause together would otherwise cancel out.
- The host's reload keeps the pause (`online_paused_by` in the save). Hosting a saved file clears it in `open_guest_seats`.
- The native iPhone screens neither offer a pause nor say who paused; the host they share does hold the turn for them.
- Whole seconds are for display only. `Held` first kept the rounded-up seconds and restarted at the next tick, so each pause handed back up to a second (peer review: a 30-second clock still showed 30 after 54 seconds of play). It keeps the exact milliseconds, and both ends use the clock of the tick that `NetHost::receive` runs just before each message (`Host::clock_ms`).
- A seat number does not identify a person: the host can open a seat and someone else can take it. A pause stored by seat then named the newcomer, who read "You paused the game" (peer review). The host keeps the pauser's name instead.
