# An × that replaces the button just tapped needs the tap guard too (2026-12-24)

On the iPhone, Give Gold becomes "Giving 50 Gold ×" in the same spot, so the second half of a double tap could take the
gift back. `TapGuard` listed the requests that give an order, not the ones that take it back, and `Snapshot.place` didn't
change when only the queued orders did. Orders with another empire, gifts and Age payments are now part of `place`, and
their cancel requests wait like the rest. `place` returns to its old value once the order is taken back.

The online room is outside the game and has no `place`: its page passes `answers` to `PageFrame` instead. A test that
declares War proves nothing here, because queueing a War already changed `place` another way.
