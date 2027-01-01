# The reminder hooks hit their time limit once there were many documents (issue 4997)

**What happened.** `learnings-check.sh` and `docs-check.sh` started one `shasum` process for each document they watch. That was quick with a few month files. With one file per learning and decision there were about 1,400 and 1,850, and each hook ran into its 30-second limit: typically 30.0 seconds in about 4,080 turns in one day on one machine. Turns typically ended half a minute late, without the reminders. Nothing reported an error.

**Fix.** The files go to the hash tool in one or a few batches through `xargs -0`. The digest is the same, in 0.1 to 0.5 seconds.

**What to remember.** A hook stopped at its time limit fails silently. Claude Code records each hook's time in the session transcript (`stop_hook_summary`, `durationMs`), so look there when turns end slowly. Never start a process per file in a folder that grows.
