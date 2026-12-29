# Mac housekeeping (maintainer's Mac, daily 03:15)

Runs on the maintainer's Mac from `~/LegatumData/` (outside the repository).

`~/LegatumData/ops/housekeeping.sh` runs daily at 03:15 via its own launchd job `com.legatum.housekeeping` (previously invoked by the retired Codex supervisor until 2026-12-12), self-limited to 02:00–06:59 local time and once per 20 hours. It deletes regenerable build output and stale clean clones, flags long-running processes and low disk, and writes `~/LegatumData/ops/housekeeping/latest.md`, whose first line is `PROBLEMS: none` or a count followed by the list. It never deletes source, uncommitted or unpushed work, anything under `~/LegatumData`, or anything a running process uses.

- **Healthy:** `~/LegatumData/ops/housekeeping/latest.md` is from the last 26 hours and its first line is `PROBLEMS: none`.
- **Stop:** `launchctl bootout gui/$(id -u)/com.legatum.housekeeping`.
