# Codex supervisor and Mac housekeeping (maintainer's Mac)

Both run on the maintainer's Mac from `~/LegatumData/` (outside the repository).

## Codex supervisor

Retired on 2026-12-12 (all tasks done); kept here for a restart. launchd job `com.legatum.supervisor`, was hourly. `~/LegatumData/supervisor/run.sh` first calls the housekeeping script (below), then takes a directory lock and runs one `codex exec` pass (model `gpt-6-sol`, medium effort, 55-minute timeout, `nice 10`) over `~/LegatumData/supervisor/prompt.md`. The pass works a fixed, numbered task list and writes one line per task to `~/LegatumData/supervisor/status.md` (`UPDATED <time> · READY: n · BLOCKED: n`, then `<task> | <state> | <branch> | <PR> | <note> | <updated>`). Logs: `~/LegatumData/supervisor/logs/` (the newest 72 are kept) and `logs/run.log` (start and end of each pass).

The prompt's standing rules, in short (the task list itself changes and is not copied here):

- Work on a branch from `master` of samcorcos/legatum, in its own worktree under `~/LegatumRuns/supervisor/<task>`; never touch another process's worktree or the Astra lane worktrees.
- Run `tools/gates/check.py` and the reviews the changed paths need, open or update the PR, mark it `ready` in `status.md`. It never merges.
- No browsers on the Mac. Heavy CPU (cargo test, sims, vitest) goes to the build box through the offload tools.
- Rules changes that are not already decided are marked blocked with the exact question.
- Public text rules apply to everything it pushes.

## Mac housekeeping

`~/LegatumData/ops/housekeeping.sh`, run daily at 03:15 by its own launchd job `com.legatum.housekeeping` (until 2026-12-12 the supervisor called it), self-limited to 02:00-06:59 local time and once per 20 hours. It deletes regenerable build output and stale clean clones, flags long-running processes and low disk, and writes `~/LegatumData/ops/housekeeping/latest.md`, whose first line is `PROBLEMS: none` or a count followed by the list. It never deletes source, uncommitted or unpushed work, anything under `~/LegatumData`, or anything a running process uses. **Healthy:** `~/LegatumData/ops/housekeeping/latest.md` is from the last 26 hours and its first line is `PROBLEMS: none`. **Stop:** `launchctl bootout gui/$(id -u)/com.legatum.housekeeping`.
