# Loop registry: what the first health check found (2026-12-11)

Building `docs/ops/loops/` meant checking every recurring job against its scheduler, not against the old directory page. Findings worth keeping:

- **Event workflows can fail silently for days.** Every `pull_request_target` run of `peer-review.yml`, `kanban-sync.yml` and `needs-human-hygiene.yml` ended in `startup_failure` (no jobs, no logs) from at least 2026-12-10, while their `issue_comment`, `issues` and `push` runs worked. Nothing alerts on a startup failure. (Kanban sync and needs-human hygiene were an unused experiment and were disabled the same day.) Check event-driven workflows by conclusion counts per event (`actions/workflows/<file>/runs?event=...`), not by the latest run.
- **A scheduled suite can stay red unnoticed.** `e2e-nightly.yml` failed every night from at least 2026-12-06 (#1288).
- **Loops outlive their work.** The Mac Codex supervisor kept running hourly with every task on its list `done`. A loop with nothing left to do should be retired or given new work; the registry's health check for it now says so.
- **Expiry dates in workflows need a follow-up.** `moderate.yml` still runs past its `MODERATION_UNTIL` date; the date stops its actions, not the workflow.
- **Cloud playtests and uploads.** The cloud container's proxy is authorised for `games.playlegatum.com`, so a production game played from a cloud session would upload as a real player's. Playwright routes set through `connectOverCDP` last only while that script is attached, so a step-by-step browser session must re-apply the upload block in every step (recipe in `docs/ops/loops/playtest-setup.md`).
