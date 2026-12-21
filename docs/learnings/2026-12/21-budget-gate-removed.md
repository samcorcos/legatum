# Budget gate removed from the Claude loops (2026-12-21)

The maintainer turned the Claude budget gate off: it never worked in practice (`/mnt/project-files` is absent in the cloud containers, so the heartbeat always fell back to a full run, and the perf supervisor and player perf report skipped themselves because "script missing" meant skip). The gate, the idle backlog step and the budget watchdog are removed from `docs/ops/loops/`. The separate budget-watchdog scheduled task must be paused in Scheduled, or it will keep running with no prompt file to read.
