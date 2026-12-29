## 2026-12-28 — Removing the old scoring (#3872, rules 186)

- **A switched-off system can still steer the AI.** Hard and Blitz skipped the Age-card planner in a missions game; Normal and Easy still ran it, saved Gold for the Tribute and sent `PayAgeCard` orders the engine refused. Nothing failed, so nothing showed it. When a rule is gated by a switch, gate its planner in the same place, or compare every difficulty over the same seeds.
- **How "plays the same" was checked:** the same seeds on the base and on the branch, comparing each turn's state with the removed fields left out (34 games, 7,840 turns). The base needed one line changed to match: the leftover Age-card call for Normal and Easy.
- **A save converted from the old scoring has a World Age but no missions.** Fixtures that put a mission under way must also raise `world_age`, or the sidebar still says missions open later and hides the people's own act.
- **Building the e2e site with `LEGATUM_SKIP_VERSION_ARCHIVE=1` fails almost every browser spec:** `versions.json` is missing and its 404 counts as a console error.
