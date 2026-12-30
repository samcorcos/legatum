# 2026-12-30 — Athens is the people selected for a new game (#4173)

**Decision (maintainer):** a new solo or hosted lobby starts with Athens selected for your seat instead of Switzerland.

**Why:** Athens is the simplest people to learn. Science sets the pace of the game, and Athens has better science. Simple starter peoples that break no core rule are fine, so Athens and Germany keep their rules.

**What stays the same:** the order of the peoples (`Faction::ALL`, `FACTIONS`), because the seeded Random draws and saved data depend on it. With the same seed and the same choice, a game has the same rivals as before. A seat's own choice still wins: picking another people, reopening a hosted room and loading a save all keep it. The lobby does not remember your last people between new games; it never did.

The default is `DEFAULT_PEOPLE` in `crates/client/src/lobby.rs`, with the same name in `app/src/data.ts` for warming the portrait.
