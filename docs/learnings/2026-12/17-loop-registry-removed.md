# Loop registry removed (2026-12-17)

- The hand-kept table of loops in `docs/ops/loops/README.md` (runner, schedule, a "Checked" status column) went stale within days of the 2026-12-11 health check that built it: by 2026-12-17 its heartbeat row described a setup no Claude session could find, so an agent trusting it would have reported the wrong state. A status record that has to be updated by hand alongside the scheduler drifts; the scheduler is the record.
- Kept: each loop's prompt file with its stub, health check and stop steps. Those change by pull request and every runner reads them fresh, so they stay true.
