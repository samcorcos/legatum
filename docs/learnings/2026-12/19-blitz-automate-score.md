# Blitz: Automate chose a Gold project in a score game (2026-12-19, #2233)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

Automate's chooser (`crates/ai/src/economic_automation.rs`) values payback in yields over a planning window, so late in a 40-turn Blitz game no building "repays" and it fell back to the Gold project. A Gold project scores nothing; a building scores 50. In a score game with a turn limit it now takes the quickest building that finishes before the limit first. The Hard AI does not use this chooser (only the player's Automate does), so its own city choices in Blitz are a separate question and still open on the issue.

Update 2026-12-21: Hard's own city choices are answered in [21-blitz-hard-builds-for-score.md](21-blitz-hard-builds-for-score.md), which also fixes an off-by-one here: Automate now counts the last turn's builds.
