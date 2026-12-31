# The constraint loop covers our own machines, and tests the reasons work waits

**Date:** 2026-12-30

**Decision (maintainer):** the hourly constraint loop should have found, and fixed by itself, jobs that stayed on a busy machine when a rented one could have run them.

**What changed**
- The loop now owns the question of why work waits on a machine or stays on a busy one. Before, its instructions gave that to the environment health task, which only keeps the machines working.
- `tools/ops/constraints.py` ranks the reasons jobs stayed on our own machines, by hours.
- A new large cause goes on the list in the run that sees it, not at the next daily look.
- The loop tests the reason behind any rule that holds up work, and removes the rule when the reason is not true here. It never overrides a decision by the maintainer or a safety restriction, even as a trial: it brings him a recommendation.
- Tests that only pass or fail may move to a rented machine even when they were started with `--local`. The code is public, so secrecy is no reason to keep them. Sign-in keys and players' saved games still stay on our own machines.

**Why it was missed:** `docs/learnings/2026-12/30-constraint-loop-could-not-see-our-machines.md`.
