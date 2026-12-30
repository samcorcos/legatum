# Codex supervisor (retired 2026-12-12 — archived)

> **Status: Retired / Archived (2026-12-12).** All fixed tasks were completed; the hourly supervisor job is no longer active. Daily Mac housekeeping moved to its own file: [mac-housekeeping.md](mac-housekeeping.md).

## Historical reference (for restart only)

Ran on the maintainer's Mac from `~/LegatumData/` (outside the repository) via launchd job `com.legatum.supervisor` (hourly). `~/LegatumData/supervisor/run.sh` first called the housekeeping script, then took a directory lock and ran one `codex exec` pass (model `gpt-6-sol`, medium effort, 55-minute timeout, `nice 10`) over `~/LegatumData/supervisor/prompt.md`. The pass worked a fixed, numbered task list and wrote one line per task to `~/LegatumData/supervisor/status.md` (`UPDATED <time> · READY: n · BLOCKED: n`, then `<task> | <state> | <branch> | <PR> | <note> | <updated>`). Logs: `~/LegatumData/supervisor/logs/` (newest 72 kept) and `logs/run.log`.

Standing rules used by the retired prompt:

- Work on a branch from `master` of `samcorcos/legatum`, in its own worktree under `~/LegatumRuns/supervisor/<task>`; never touch another process's worktree or the Astra lane worktrees.
- Run `tools/gates/check.py` and the reviews the changed paths need, open or update the PR, mark it `ready` in `status.md`. Never merge.
- No browsers on the Mac. Heavy CPU (`cargo test`, sims, `vitest`) goes to the build box through the offload tools.
- Rules changes that are not already decided are marked blocked with the exact question.
- Public text rules apply to everything it pushes.
