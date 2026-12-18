# Weekly player performance report

The scheduled task holds only the stub below, so it reads this file from `origin/master` on every run: a merged change here is live from the next run. The report numbers come from players' uploaded games through the read API; records stay inside the container and only the checked numbers below leave it. **Healthy:** a report file dated in the last 8 days. **Stop:** pause it in Scheduled.

## Stub (the whole scheduled prompt)

```text
Run the Legatum loop "Weekly player performance report" for samcorcos/legatum. Fetch origin, then read docs/ops/loops/player-perf-report.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Budget gate first: run `python3 /mnt/project-files/budget/claude_budget.py status`. If it prints `"mode": "daily"` or `"mode": "4h"`, or the script is missing or crashes, skip this week's run and end with no reply.

Weekly player performance report (Monday). In /home/user/legatum, `git fetch origin master` and `git checkout -q --detach origin/master` (clone fresh if missing). Then:

1. Run `LEGATUM_GAMES_READ_TOKEN=set-by-proxy LEGATUM_GAMES_URL=https://games.playlegatum.com python3 tools/games/analyse_games.py perf-report --hours 168` for the Markdown table, and the same with `--json` for the numbers (the token placeholder is not a secret: the environment's network secret makes the proxy add the real header; never print or ask for it; a 404 means the secret is missing, so report that and stop). Save both to /mnt/project-files/perf/players/<YYYY-MM-DD>.md and .json, and read last week's file from the same folder.
2. Judge per device group, phones first (rows "ALL phones and tablets", then each "phone ios ..." / "phone android ..." row, then desktop). Flag: start to map drawn (`firstDrawMs`) p90 over 10 s on phones or 5 s on desktop; title screen p90 over 8 s on phones or 5 s on desktop; end turn T1-50 p50 over 2 s; dropped frames p50 over 10%; any group whose p50 or p90 got more than 25% worse than last week with at least 20 games in both weeks; and stuck loads, stuck starts or crashes above 5% of a group's games. A group with fewer than 10 games is reported, never flagged.
3. For each flag, find the cause before reporting it: rerun with `--by-build` to compare engine builds (old builds keep old behaviour), compare the "engine, downloaded" and "engine, cached" columns (first visits download the engine), and reproduce the slow phase in the cloud browser with the phone emulation from docs/ops/loops/playtest.md where you can. Where the telemetry can't say why, open one small PR that adds the missing measurement (same rules as the perf supervisor: no identifiers, coarse categories only, update the README Privacy section).
4. Post one short reply in this thread: the phone and desktop p50/p90 for title screen, start to map drawn and end turn, the week-on-week change, and the flags with their causes, numbered where the maintainer must decide. If nothing is flagged, still post the four headline numbers in two lines. Use only this cloud container.
```

## What the numbers mean

The table comes from each game's `perf` summary (`app/src/perfTelemetry.ts`), read by `analyse_games.py perf-report`, which keeps only whole numbers in range and words from its own fixed lists. One row per kind of device (`form os shell`, for example `phone ios ios-app`), plus totals for phones and tablets and for desktop; the device class decides the total, so a narrow desktop window counts as desktop. `--by-build` splits every row by the engine build that played it. Games from builds before device categories existed fall into "older build" rows (the phone-layout flag puts them in the phone total). Page-load numbers (title screen, engine) belong to the page visit, so a player who starts several games in one visit counts that visit once per game. "Stuck loads / starts / crashes" count earlier visits on the same device that closed before the title screen, closed before a started game's map was drawn, or showed the error screen. A start that ends with a message to the player, and another tab that is still open, are not counted. The counts go with the first game that device uploads afterwards and stay in all of that game's checkpoints, so players who never come back are missing from them.
