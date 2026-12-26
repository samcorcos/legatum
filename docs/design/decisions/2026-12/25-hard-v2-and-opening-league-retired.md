# Hard v2 and the opening policies are retired

**Date:** 2026-12-25 (decided by the user, issue 3163)

**Decision.**
- Hard v2, its hand-off version and the tuned opening policies are deleted: the `hard-v2-ai` switch, the simulator's opening flags, then the AI code behind them.
- This replaces earlier decisions: that Hard AIs play tuned opening policies, and that Hard v2 stays in the code behind an opt-in (2026-09-30 and 2026-10-01); that a round-robin opening league measures whether openings differ (2026-09-29); and that openings are trained and validated in mirrored 1v1 duels, with identity gates on each tuned genome (2026-09-30).
- The goal stays: several openings must be viable, each with a counter (pillar 10).

**Why.**
- No game used them. As the app's Hard, the full-game openings were easier to beat and stalled.
- Their branches sit inside the planner every AI plays with, so each AI change had to work around them.

**What we give up.** No tool now plays named openings against each other. `--strategy-matchups` and the faction censuses still measure variety, but they don't replace the league.
