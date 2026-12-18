# Claude budget watchdog

The scheduled task holds only the stub below, so it reads this file from `origin/master` on every run: a merged change here is live from the next run. **Healthy:** a run in the last 26 hours. **Stop:** pause it in Scheduled.

## Stub (the whole scheduled prompt)

```text
Run the Legatum loop "Claude budget watchdog" for samcorcos/legatum. Fetch origin, then read docs/ops/loops/claude-budget-watchdog.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Daily watchdog that keeps Legatum's Claude heartbeat running at the right pace. Keep this run small: no repo work, no GitHub changes.

1. Run `python3 /mnt/project-files/budget/claude_budget.py status`. It re-reads how much of the weekly Claude budget is used and when it resets, and sets the mode in /mnt/project-files/budget/claude-usage.json: "hourly" (more than 10% left), "daily" (10% or less left), "4h" (usage unreadable). A fresh reading after the weekly reset puts the mode back to "hourly" by itself. If the script is missing or crashes, tell the maintainer once (skip if /mnt/project-files/budget/script-broken-notified exists; create it after telling them).
2. Find the heartbeat: its id is in /mnt/project-files/budget/heartbeat-trigger-id.txt. Call list_triggers (all pages, include disabled ones) and look at that scheduled task and at every scheduled task whose name starts with "Legatum Claude heartbeat".
3. If no enabled heartbeat exists (the recorded one is missing, disabled, or has an ended_reason), create a replacement with create_trigger: name "Legatum Claude heartbeat (hourly :05, budget-gated)", cron_expression "5 * * * *", create_new_session_on_fire true, notifications {"push": true}, initiation "human_schedule", prompt = the stub in docs/ops/loops/claude-heartbeat.md ("Stub" section) on origin/master, word for word. Write the new id to heartbeat-trigger-id.txt and tell the maintainer in one line. Never create one while an enabled heartbeat exists, never delete one, and never change any other scheduled task.
4. If the enabled heartbeat's last_run is more than 2 hours old, or its recent runs failed, tell the maintainer in one line.
5. Pace check from claude-usage.json: if mode is "hourly" but last_full_run_at is more than 3 hours old, or mode is "daily" or "4h" but last_full_run_at is more than 26 hours old, the heartbeat is stuck slow: tell the maintainer in one line with the numbers.
6. Post to the maintainer only for steps 1, 3, 4 or 5, with US Eastern times. Otherwise end with one line ("Heartbeat healthy: <mode>, <used_pct>% used, resets <time ET>") and resolve this thread.
```
