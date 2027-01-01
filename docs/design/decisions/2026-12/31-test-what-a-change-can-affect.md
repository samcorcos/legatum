# CI tests what a change can realistically affect (2026-12-31)

**Decision (user).** The slow 3D map tests (`map-3d`) may run only on pull requests that touch the map or its drawing code, plus regularly
on `master`. He wants the same everywhere: "That is definitely something you should do across the board. Only test things that could
realistically be affected by things. You don't need to run every test on every change."

**The goal (lead's reading).**

- A pull request runs the tests its changes could realistically break. If that is unclear, the test runs.
- Every test still runs regularly on `master`. That finds a wrong guess later, not at once.
- The same holds for speed tests: predict first, and time what is new or near a limit.
- It is no reason to delete a test, loosen a limit or ignore a failure.

This settles the question left open in `31-skip-3d-map-tests-when-nothing-they-use-changed.md`. It gives no
rule for other jobs yet.

**What CI does today** (#4838, #4426; the lists are in `tools/ci/map_3d_decision.py`):

- `map-3d` is skipped when every changed file is harmless to the site and its 3D tests, or unlikely to change what the 3D map draws. Changes
  to rules, diplomacy or the interface still run it.
- `rust-test` is skipped when every changed file is on its own list: notes, and most TypeScript and CSS under `app/src`, `app/e2e` and
  `app/e2e-hosted`. Rust tests read a number in `app/src/map/mapSurface.ts`, so a change there still runs them.
- Every push to `master` that changes code runs `rust-test`. `map-3d` runs there every two hours (`31-3d-map-tests-on-master-every-two-hours.md`).
