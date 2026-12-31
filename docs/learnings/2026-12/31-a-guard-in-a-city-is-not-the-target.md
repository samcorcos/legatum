# 2026-12-31: In a city, the owner decides whether a move needs War, not the guard (#4590)

Another empire's guard gives way to a soldier walking into the city: it steps aside for an enemy of the city that it is not at War with, and changes places with the city's own side (`occupation::make_way`). A guard at War with the attacker too defends as usual. The map asked whoever stood on the tile, so it offered War on the guard's empire. The route planners also treated the guard as a wall, so the hover and touch cards showed no path.

- `diplomacy.ts::peacefulAt` (Rust `intent.rs::peaceful_at`) now asks about the city's owner. `guardGivesWay` (Rust `rel.rs::guard_gives_way`) lets the planners and the reach through.
- Before a move, ask with this turn's queued Wars in force (`withQueuedWars`): a War on the guard or on the owner can draw in the other.
- The reverse also happens: the city is at Peace and only its guard is at War with you. A move asks for War on the city's owner (`enemyAt` leaves it to `peacefulAt`); a shot at the guard needs no War (`rangedEnemyAt`).
- Two cases that look possible are not. Nobody stays allied with both sides of a War (`diplomacy::end_warring_alliances`), so your ally never guards your enemy's city. A guard whose Alliance ended leaves the same turn (`occupation::leave_foreign_cities`).
- Fixture trap: `end_turn` plays the seats that are not human, so an AI may march the guard out in the same turn. Make every seat human.
