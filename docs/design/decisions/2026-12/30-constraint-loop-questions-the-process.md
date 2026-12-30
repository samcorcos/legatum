# The constraint loop questions the whole process, not only slow steps

**Date:** 2026-12-30

**Decision (maintainer):** the hourly constraint loop should have found and proposed "review before the pull request opens" itself. It should catch and fix this kind of problem without him, and the change should not be fitted to that one example.

**What changed:** the loop follows real work from request to live site, asks whether each step is needed, repeated, late or in the wrong order, and ranks causes by their total cost. It may change how agents work without asking, as long as every test, review and gate still covers the commit that merges. When the maintainer finds a constraint first, the loop must change its own method and prove on past work that the change finds more than that one case.

**Why it was missed:** `docs/learnings/2026-12/30-constraint-loop-missed-review-order.md`.
