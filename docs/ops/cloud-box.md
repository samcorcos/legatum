# Cloud build box runbook (retired 2026-12-25)

> **Retired (2026-12-25, #3161):** The AWS cloud build box and its scripts (formerly under
> `tools/{cloud,astra,ops}`) were retired and superseded by GitHub Actions
> (`.github/workflows/ci.yml` for CI and `.github/workflows/ai-bench.yml` for multi-game paired
> simulations; see `docs/design/decisions/2026-12/26-retire-aws-mac-tooling.md`). Kept only as a
> historical reference for past learnings entries.

## Historical design summary (Oct–Nov 2026)

During the Mac-era workflow, an on-demand EC2 Graviton instance (`c8g.16xlarge`, 64 vCPUs, 128 GB,
spot, `/data` 600 GB XFS) ran branch verifies, lane tests, sim builds, Playwright suites, and an
idle filler queue:

- **Dead-holder locks (2026-10-18):** lock directories recorded `pid + process start time` so
  crashed holders were reclaimed automatically instead of stalling verifies for hours.
- **Slot queue and disk budget:** 12 `flock`-guarded slots on `/data`, trimmed to 34 GB after each
  job (`CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=line-tables-only`), re-seeded from a golden
  slot via XFS reflinks.
- **Per-job core budgeting:** each job received `1.25 * ncpu / (slots held + queued)` cores across
  Cargo, nextest, Rayon, Binaryen, Vitest, and Playwright to avoid load storms (365+ on 64 cores).
- **Forward-only script sync and drain handling:** scripts only synced forward along `master`,
  refusing downgrades, and drain refusals (exit 96) retried before returning unavailable (exit 3).
- **Idle filler:** low-priority `CPUWeight=1` / `nice 19` batches used free cores and paused
  whenever real verify jobs queued.
