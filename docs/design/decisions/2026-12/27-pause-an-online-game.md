# Any player can pause an online game

27 December 2026, [issue 3441](https://github.com/samcorcos/legatum/issues/3441). The maintainer asked for a way to pause a multiplayer game.

**Decision.** Any seated player on the website or the desktop app can pause an online game from the menu, and any of them can resume it. Everyone sees who paused. While it is paused, the turn timer keeps its remaining time and the turn cannot end, even with everyone Ready. Players can still look around, give orders and press Ready.

**Why.** A game lasts hours, so people need breaks, and the timer or a last Ready would otherwise move on without them. Any of them can resume, so one player can't hold the game up, which keeps pillar 7 (nobody waits). Planning stays open, because locking it would add a rule that friends playing together don't need; the cost is that a pause can buy thinking time in a timed game, and the named banner makes that visible.

The iPhone app's native screens can't pause or resume yet ([issue 3451](https://github.com/samcorcos/legatum/issues/3451)); its classic screens can. Until then, if the pauser leaves and everyone else is on the native screens, the turn stays held.

The pause belongs to the host's session, not to the rules: it is not in the game state, its hash or the recording.
