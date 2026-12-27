# Any player can pause an online game

27 December 2026, [issue 3441](https://github.com/samcorcos/legatum/issues/3441). The maintainer asked for a way to pause a multiplayer game.

**Decision.** Any seated player can pause an online game from the menu, and any seated player can resume it. Everyone sees who paused. While it is paused, the turn timer keeps its remaining time and the turn cannot end, even with everyone Ready. Players can still look around, give orders and press Ready.

**Why.** A game lasts hours, so people need breaks, and the timer or a last Ready would otherwise move on without them. Everyone can resume, so nobody can hold the game up, which keeps pillar 7 (nobody waits). Planning stays open, because locking it would add a rule that friends playing together don't need; the cost is that a pause can buy thinking time in a timed game, and the named banner makes that visible.

The pause belongs to the host's session, not to the rules: it is not in the game state, its hash or the recording.
