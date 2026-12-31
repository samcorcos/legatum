# CI tests what a change can realistically affect (2026-12-31)

**Decision (user).** The slow 3D map tests (`map-3d`) may run only on pull requests that touch the map or its drawing code, plus regularly
on `master`. He wants the same everywhere: "That is definitely something you should do across the board. Only test things that could
realistically be affected by things. You don't need to run every test on every change."

**What it means.**

- A pull request runs the tests its changes could realistically break. If that is unclear, the test runs.
- Every test still runs regularly on `master`, so a wrong guess is found within hours.
- The same holds for speed tests: predict first, and time what is new or near a limit.
- It is no reason to delete a test, loosen a limit or ignore a failure.

This settles the question left open in `31-skip-3d-map-tests-when-nothing-they-use-changed.md`. Building it in CI is #4426. Until that lands,
CI follows the older, narrower list.
