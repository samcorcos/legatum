# Weekly player performance report (Loop 6 sub-procedure)

Part of **Loop 6 — Performance** ([perf-supervisor.md](perf-supervisor.md)). Reads checked numeric performance summaries from players' uploaded games (`app/src/perfTelemetry.ts` via `tools/games/analyse_games.py perf-report`); raw records stay inside the container and only validated numbers leave it. **Healthy:** a report file dated in the last 8 days. **Stop:** pause it in Scheduled.

## Stub (the whole scheduled prompt)

```text
Run the Legatum loop "Weekly player performance report" for samcorcos/legatum. Fetch origin, then read docs/ops/loops/player-perf-report.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Weekly player performance report (Loop 6, Monday). In `/home/user/legatum`, run `git fetch origin master` and `git checkout -q --detach origin/master` (clone fresh if missing). Then:

1. Run `LEGATUM_GAMES_READ_TOKEN=set-by-proxy LEGATUM_GAMES_URL=https://games.playlegatum.com python3 tools/games/analyse_games.py perf-report --hours 168` for the Markdown table, and the same with `--json` for the numbers (the token placeholder is not a secret: the environment's network secret makes the proxy add the real header; never print or ask for it; a 404 means the secret is missing, so report that and stop). Save both to `/mnt/project-files/perf/players/<YYYY-MM-DD>.md` and `.json`, and read last week's file from the same folder.
2. Judge per device group, **desktop first** (matching Web first), while continuing to report phone/tablet rows (`ALL phones and tablets`, `phone ios ...`, `phone android ...`) for visibility. Flag against Loop 6 budgets:
   - Start to map drawn (`firstDrawMs`): `p90 > 5 s` on desktop (or `> 10 s` on phones).
   - Title screen: `p90 > 5 s` on desktop (or `> 8 s` on phones).
   - End turn `T1–50`: `p50 > 2 s`.
   - Dropped frames: `p50 >= 10%`.
   - Week-on-week regression: any group whose `p50` or `p90` got more than `25%` worse than last week with at least `20` games in both weeks.
   - Reliability: stuck loads, stuck starts, or crashes above `5%` of a group's games.
   A group with fewer than `10` games is reported, never flagged; require `>= 20` games per group before confirming a build-to-build win or regression.
3. For each flag, find the cause before reporting it: rerun with `--by-build` to compare engine builds (old builds keep old behaviour), compare the "engine, downloaded" and "engine, cached" columns (first visits download the engine), and reproduce desktop regressions in headless Chromium (`docs/ops/loops/playtest-setup.md`). Park native iPhone-only issues as closed `deferred:iphone` tickets unless an iPhone session is requested. Where telemetry cannot explain a real flag, open one small PR adding the missing coarse, non-identifying measurement and update `README.md`'s Privacy section.
4. Post one short plain-English reply in this thread: desktop (and phone) `p50`/`p90` for title screen, start to map drawn, and end turn, week-on-week change, and any flags with their causes (numbered where the maintainer must decide). If nothing is flagged, post the headline numbers in two lines. Use only this cloud container.
```

## What the numbers mean

The table comes from each game's `perf` summary (`app/src/perfTelemetry.ts`), read by `analyse_games.py perf-report`, which keeps only whole numbers in range and words from its own fixed lists. One row per kind of device (`form os shell`, for example `desktop macos web` or `phone ios ios-app`), plus totals for desktop and for phones and tablets; the device class decides the total, so a narrow desktop window counts as desktop. `--by-build` splits every row by the engine build that played it. Page-load numbers (title screen, engine) belong to the page visit, so a player who starts several games in one visit counts that visit once per game. "Stuck loads / starts / crashes" count earlier visits on the same device that closed before the title screen, closed before a started game's map was drawn, or showed the error screen.
