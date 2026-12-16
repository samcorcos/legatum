# Loops

Every recurring job that works on Legatum, in one place: agent loops on a schedule, jobs on the maintainer's Mac, and GitHub workflows that run on a timer or on every push. Each loop has its prompt (or a pointer to its code) in this folder, a way to tell that it is healthy, and a way to stop it.

This page lists what is configured. Live state lives in each scheduler; the **Checked** column says when someone last looked and what they saw. Public-repo hygiene: no account ids, machine names, secrets or budget amounts here.

## Rules

1. **Prompts live here; schedulers hold only a stub.** A loop's prompt is a file in this folder. Its scheduler (Claude Scheduled, ChatGPT/Codex scheduled tasks, Antigravity, launchd) holds only a short stub that fetches `origin/master` and follows that file, read fresh on every run. So a change merged here reaches every runner of that loop, in every agent family, on its next run, with no one editing a scheduler. Each file shows its stub. A prompt that exists only in a scheduler is drift: move it here and replace it with the stub.
2. **Improve a loop by pull request.** When a run learns something every runner of its loop should do differently, it proposes a small pull request to the loop's file (normal gates and cross-family review). It never edits its own stub or another family's scheduler to carry the change.
3. **Register before you schedule.** A new loop gets a row and a prompt file here, merged, before its scheduled task is created. Check the schedulers for an existing loop first, so you never create a duplicate.
4. **Budget-gated.** Claude loops read the shared budget gate (`claude_budget.py` in private project storage) before doing work, and slow down or skip when the weekly budget runs low. Codex loops are paced by their own limits on the maintainer's Mac.
5. **Stop means stop.** When the maintainer says stop, pause the loop in its scheduler, then update its row. Claude scheduled tasks are paused, never deleted: deleting one deletes the history of every run.
6. **Re-check monthly, and whenever a loop misbehaves.** Walk the table, run each loop's health check, and update **Checked**. A loop that is enabled but has nothing left to do is retired (paused) rather than left running.

## Registry

Runner: **Claude** = Claude cloud scheduled task (claude.ai → Scheduled), **Codex (Mac)** = launchd job on the maintainer's Mac, **Codex** = ChatGPT/Codex scheduled task, **Gemini** = Antigravity automation, **Actions** = GitHub Actions workflow. Times are UTC unless marked ET (US Eastern).

| Loop | Runner | Schedule | Purpose | Prompt / code | Budget gate | Checked (2026-12-11) |
| --- | --- | --- | --- | --- | --- | --- |
| [Claude heartbeat](#claude-heartbeat) | Claude | every 15 min in a live session, plus hourly :05 | PR reviews, merges, handoffs, then one idle-backlog item | [claude-heartbeat.md](claude-heartbeat.md) | yes | 2026-12-16: by request, a live cloud session runs it every 15 minutes (each tick schedules the next one-off reminder in that session); the hourly :05 task stays on as backup; three staggered :20/:35/:50 tasks are paused |
| [Claude budget watchdog](#claude-budget-watchdog) | Claude | daily 11:37 | Keeps the heartbeat alive and at the right pace | [claude-budget-watchdog.md](claude-budget-watchdog.md) | reads it | enabled, last run 11:37 OK |
| [Daily commitments check](#daily-commitments-check) | Claude | daily 8:41 ET | Finds agreed work that has stalled or not landed | [commitments-check.md](commitments-check.md) | no | enabled, last run 13:41 OK |
| [Nightly lean check](#nightly-lean-check) | Claude (Fable) | daily 2:13 ET | Speed and size regressions, real players' telemetry | [perf-supervisor.md](perf-supervisor.md) | yes | enabled, last run 07:13 OK |
| [Weekly lean improvement](#weekly-lean-improvement) | Claude (Fable) | Sunday 3:41 ET | One small behaviour-identical speed or size PR | [perf-supervisor.md](perf-supervisor.md) | yes | enabled, last run 12-06 OK |
| [Weekly player performance report](#weekly-player-performance-report) | Claude | Monday 14:20 | Load, turn and frame times by kind of device from players' uploads, phones first | [player-perf-report.md](player-perf-report.md) | yes | scheduled 2026-12-12 (Claude task, first run 2026-12-14) |
| [Claude playtest](#claude-playtest) | Claude | hourly :35 | Plays the game, files the top three findings | [playtest.md](playtest.md) (shared) | yes (spare capacity only) | paused 2026-12-11 after run 8 (23:35); kept for its history |
| [Growth daily](#growth-daily) | Claude (Growth project) | daily, US Eastern morning | Listens and replies on Legatum's channels, does one piece of the week's plan, records numbers | [growth-daily.md](growth-daily.md) | spend cap in the Growth project | not scheduled yet: created in the Growth project after this row merges |
| [Growth weekly](#growth-weekly) | Claude (Growth project) | Monday, US Eastern morning | Scores the week, judges experiments, plans the next week, reports to the maintainer | [growth-weekly.md](growth-weekly.md) | spend cap in the Growth project | not scheduled yet |
| [Codex moderation](#codex-moderation) | Codex (Mac) | hourly :27 | Closes off-topic issues and PRs, hides off-topic comments | [codex-moderation.md](codex-moderation.md) | no | running, last log 14:27 "nothing new" |
| [Codex supervisor](#codex-supervisor) | Codex (Mac) | retired 2026-12-12 | Worked a fixed task list on the Mac | [codex-supervisor.md](codex-supervisor.md) | no | retired: every task on its list was done; launchd job unloaded, files kept |
| [Mac housekeeping](#mac-housekeeping) | Mac (launchd) | daily 03:15 local | Frees disk, flags stuck processes | [codex-supervisor.md](codex-supervisor.md#mac-housekeeping) | no | own launchd job since 2026-12-12; the 303-hour AWS session flagged on 12-11 ended with a reboot |
| [Codex repo heartbeat](#codex-repo-heartbeat) | Codex | every 15m (see Scheduled tasks) | The ChatGPT family's heartbeat ([multi-agent.md](../multi-agent.md#autonomous-heartbeat-recurring-check)) | [multi-agent.md](../multi-agent.md#copy-paste-heartbeat-prompt-for-each-agents-recurring-schedule) | own | 2026-12-14: enabled, 15-minute interval verified in Scheduled tasks |
| [Gemini heartbeat](#gemini-heartbeat) | Gemini | unknown | The Gemini family's heartbeat | [multi-agent.md](../multi-agent.md#copy-paste-heartbeat-prompt-for-each-agents-recurring-schedule) | own | schedule unknown; Gemini PRs were opened today |
| [Hard AI ratchet](#hard-ai-ratchet) | Gemini (handoff-ready) | continuous on demand (paused) | Two-track Hard AI faction win-rate ratchet (#1160) on 6-player FFA | [hard-ai-ratchet.md](hard-ai-ratchet.md) | own | paused 2026-12-11 after merging Rome (#1496) and Switzerland (#1518) |
| [Game analysis](#game-analysis) | Gemini (handoff-ready) | daily (staggered off :00/:15/:30/:45) | Replays recent uploaded human games from R2 (Hard AI prioritized), files/fixes reproducible engine & AI bugs | [game-analysis.md](game-analysis.md) | own | active daily 2026-12-13 after Pass 176 (503 games analysed) |
| [Mobile Gameplay Loop](#mobile-gameplay-loop) | Codex | Browser sessions with hourly checks | Touch, phone layouts and gestures | [shared instructions and mobile checks](astra-playtest.md#mobile-gameplay-loop) | own | Paused 2026-12-12 by request |
| [Desktop Gameplay Loop](#desktop-gameplay-loop) | Codex | Browser sessions with hourly checks | Mouse, keyboard and window layouts | [shared instructions and desktop checks](astra-playtest.md#desktop-gameplay-loop) | own | Enabled 2026-12-12, check progress.json |
| [Gameplay Loop daily report](#gameplay-loop-daily-report) | Codex | 09:00 America/New_York daily | Combined mobile and desktop digest | [Report instructions](astra-playtest.md#daily-report) | own | Enabled 2026-12-12, check digest delivery |
| [CI](#github-workflows) | Actions | every push and PR | `ci-ok`, the required check | [ci.yml](../../../.github/workflows/ci.yml) | no | running |
| [Deploy web](#github-workflows) | Actions | push to `master` (app paths) | Deploys playlegatum.com | [deploy-web.yml](../../../.github/workflows/deploy-web.yml) | no | last deploy 14:05 OK |
| [iPhone test build](#github-workflows) | Actions | push to `master` (`mobile/`, `app/src/mobile/`), daily 08:17 if the game changed | Uploads the iPhone app to TestFlight | [ios-testflight.yml](../../../.github/workflows/ios-testflight.yml) | no | 2026-12-16: manual runs uploaded on 12-15 and 12-16; the automatic triggers are new and not yet seen running |
| [E2E nightly](#github-workflows) | Actions | daily 09:17 | Full browser suite on `master` | [e2e-nightly.yml](../../../.github/workflows/e2e-nightly.yml) | no | green on 12-10 after #1288; 8 new failures on 12-11 from the no-city elimination rule (#1486) and an alarm-screen key race, fixed in #1531 |
| [Peer review](#github-workflows) | Actions | PR and comment events | The required review gate | [peer-review.yml](../../../.github/workflows/peer-review.yml) | no | `pull_request_target` runs failed to start from 12-04 because GitHub now blocks that event on public repositories by default (#1525); a repository Actions policy now allows it for this workflow only |
| [Dependabot](#github-workflows) | Actions | weekly | One grouped update PR per ecosystem | [dependabot.yml](../../../.github/dependabot.yml) | no | configured |

Retired: the Kanban sync and needs-human hygiene workflows (an unused experiment) and the moderation check (`moderate.yml`, past its 2026-12-09 end date; Codex moderation replaced it), all deleted on 2026-12-11 (#1527). Paused and kept for their history (do not re-enable without a new row): two earlier versions of the Claude heartbeat, the Claude hourly moderation (replaced by Codex moderation), and the weekly game-upload limits check.

## Claude heartbeat

Since 2026-12-16 it also wakes every 15 minutes inside one live cloud session: each wake-up first schedules the next as a one-off reminder in that session, then follows the Prompt in [claude-heartbeat.md](claude-heartbeat.md). A wake-up is not always a full run: when step 0's budget gate answers SKIP, it does nothing more (when the budget script is missing, every wake-up is a full run). Scheduled tasks can't repeat more often than hourly, so this is how it gets a 15-minute pace; it ends when the session ends or the chain is stopped (see **Stop**). The scheduled task below is the backup: a fresh cloud session each hour at :05. Step 0 is the budget gate: hourly while more than 10% of the weekly budget is left, then one full run a day until the reset (every four hours if usage cannot be read). Then the [heartbeat priority order](../multi-agent.md#autonomous-heartbeat-recurring-check), and, when that is empty and more than half the budget is left, one item from the idle backlog (private project storage, weighted toward Hard AI). Logs: each run's session; idle runs in `idle-backlog-log.jsonl`. **Healthy:** a run in the last two hours, and `last_full_run_at` in the gate's state no older than the mode allows. **Stop:** pause the hourly heartbeat task and the watchdog together, or the watchdog recreates it; and tell the live session to stop, so it schedules no further wake-up and cancels the one already queued (its pending one-off reminder in Scheduled; delete or pause that reminder yourself if the session is gone).

## Claude budget watchdog

Daily. Refreshes the budget mode, recreates the heartbeat if no enabled one exists, and reports a heartbeat that is missing, failing or stuck slow. Silent when healthy. **Healthy:** a run in the last 26 hours. **Stop:** pause it in Scheduled.

## Daily commitments check

Wakes one long-lived session every morning. Reconciles the private commitments ledger against `master`, open PRs and thread states, closes asks unanswered for 7 days, and reports only slipping rows. **Healthy:** a run in the last 26 hours. **Stop:** pause it in Scheduled.

## Nightly lean check

Long-lived session, Fable. Budget gate, then players' telemetry from uploaded games and the benchmark suite (`tools/perf/lean_check.py`), appending to the private perf ledger. Silent unless something regressed. **Healthy:** the ledger's last row is from the last 26 hours. **Stop:** pause it in Scheduled.

## Weekly lean improvement

Same session as the nightly check. One or two small behaviour-identical PRs a week. **Healthy:** a run in the last 8 days and, most weeks, a PR. **Stop:** pause it in Scheduled.

## Weekly player performance report

Long-lived cloud session, Monday. Budget gate, then `tools/games/analyse_games.py perf-report` over the week's uploads: p50 and p90 of title screen, engine, map making, start to map drawn, end turn, frame times and page memory, by kind of device, plus earlier visits that never finished loading or crashed. Flags thresholds and week-on-week regressions, finds causes, and posts the headline phone and desktop numbers. Reports in `/mnt/project-files/perf/players/` (private). **Healthy:** a report file dated in the last 8 days. **Stop:** pause it in Scheduled.

## Claude playtest

**Paused on 2026-12-11** after its eighth run; the scheduled task is kept (not deleted) and its checkpoint stays in place, so it can resume where it stopped. Re-enable only by updating this row first.

When enabled: fresh cloud session hourly at :35, thirty minutes after the heartbeat, running the [shared playtest prompt](playtest.md) as `claude`. Plays the real game in the cloud container's headless browser: at least every other session rushes a neighbour on Hard and files where the AI failed to respond; the others follow a concrete objective across factions, builds and screen sizes. Files at most three issues per session, each for review by another model family, and learns from the verdicts. At least one session in three plays on a phone size against the prompt's phone UX rubric (control placement, primary action, clipping, native feel, portrait media, timings), and small UI defects it finds it fixes itself in up to two PRs per session, which another model family reviews and merges. It runs only on spare capacity (more than half the weekly budget left, the same rule as the heartbeat's idle backlog) and keeps each session’s outputs in a private run directory. Checkpoints, saves, backlog and verdicts live under `/mnt/project-files/playtest/runs/` (private). **Healthy:** the checkpoint moved in the last day while the budget allowed, and most filed issues get an independent verdict. **Stop:** pause it in Scheduled; write "paused" at the top of the checkpoint to pause from inside.

## Growth daily

Runs in the separate Legatum Growth project, the game's marketing and business lead, which has its own instructions (goals, a monthly spend cap, and what it must ask the maintainer first) and its own private state files (scorecard, spend ledger, accounts list, outreach log, each community's self-promotion rules). It posts only as the developer on Legatum's own accounts and follows each community's rules. **Healthy:** the scorecard has yesterday's numbers. **Stop:** pause it in that project's Scheduled tasks, or write "paused" at the top of its scorecard.

## Growth weekly

Same project. Scores the week against the 90-day targets, keeps or kills experiments, sets the next week's three bets for the daily loop, and sends the maintainer a short numbered report. **Healthy:** a report every Monday. **Stop:** as for Growth daily.

## Codex moderation

Mac launchd job `com.legatum.moderation`, minute 27 of every hour. Fetch (read-only `gh`), judge (Codex with no tools, network or credentials), act (deterministic script). Log: `~/LegatumData/moderation/log.md`, one line per quiet hour. **Healthy:** a log line in the last two hours while the Mac is awake. **Stop:** `launchctl unload ~/Library/LaunchAgents/com.legatum.moderation.plist`.

## Codex supervisor

Retired on 2026-12-12: every task on its list was `done` and each hourly pass only re-checked merged PRs. Its launchd job `com.legatum.supervisor` is unloaded and its plist moved to `~/Library/LaunchAgents/disabled/`; `run.sh`, the prompt, `status.md` and logs are kept. **Restart:** give it a new task list, move the plist back and `launchctl bootstrap` it (then unload `com.legatum.housekeeping`, since `run.sh` calls housekeeping itself).

## Mac housekeeping

Own launchd job `com.legatum.housekeeping`, daily at 03:15 local (nice 10, background priority); before 2026-12-12 the supervisor called it. Report: `~/LegatumData/ops/housekeeping/latest.md`. **Healthy:** `latest.md` is from the last 26 hours and its first line is `PROBLEMS: none`. **Stop:** `launchctl bootout gui/$(id -u)/com.legatum.housekeeping`.

## Codex repo heartbeat

ChatGPT/Codex scheduled task **Legatum Repo Heartbeat**, configured by the maintainer (see the live schedule in ChatGPT/Codex Scheduled tasks; currently every 15 minutes). Same priority order as the Claude heartbeat. **Healthy:** recent heartbeat runs or GitHub activity in the last few hours. **Stop:** pause it in ChatGPT/Codex Scheduled tasks.

## Gemini heartbeat

Antigravity desktop Automations (local, pauses when the computer sleeps) or a Remote Agent `/schedule`. Its schedule is not recorded anywhere a Claude session can read; fill it in here when known. **Healthy:** recent heartbeat runs or GitHub activity while the runner is active. **Stop:** pause it in Antigravity Automations.

## Hard AI ratchet

Long-lived interactive loop (currently run by Gemini in Antigravity, written so any agent family can take it over) maintaining two parallel, non-overlapping Hard-AI faction improvement tracks (#1160) on 6-player random-opponent FFA. After each merge onto `master`, it runs a fresh 1,024-game 6-player FFA census and rotates the freed track to the next lowest-win-rate unblocked faction. Paused on 2026-12-11 after merging Hard Rome (#1496) and Hard Switzerland (#1518). **Healthy:** while enabled, two active non-overlapping tracks are moving through screens, held-out verification, or peer review, with fresh censuses after merges. **Stop:** tell the active thread to pause or stop, then update its row here.

## Game analysis

Single-owner loop (currently run by Gemini in Antigravity on the maintainer's Mac, self-scheduling a daily `+24h` one-off timer staggered off `:00/:15/:30/:45` to avoid colliding with `io.legatum.game-analysis`). Acquires the exclusive ledger lock (`~/LegatumData/game-analysis-ledger/.lock`, matching `tools/games/analyse_games.py`), polls Cloudflare R2 (`https://games.playlegatum.com/v1/read/games`), skips old backlog games to focus on **recent uploads (last 48h) on recent commits (last 7 days on `origin/master`)**, prioritizing **Hard AI** games first (up to 5 per daily pass). Replays each game (`game_dump` stdout for hash mismatches + `events.jsonl` for `OrderFailed`, skipping tape replay when `initial_state` is present, and `legatum-analyze` for archive/incident analysis), reports in plain English, and files issues or Draft PRs under two-key peer review. Persistent ledger: `~/LegatumData/game-analysis-ledger/ledger.json` (`503` analysed games as of 2026-12-13); cached engine binaries: `~/LegatumData/game-analysis/engine/bin/` and `~/LegatumData/game-analysis-ledger/engine/bin/`. Designed so any agent family (`gemini`, `claude`, or `chatgpt`) with `$LEGATUM_GAMES_READ_TOKEN` and the ledger can take it over. **Healthy:** a daily run in the last 26 hours advancing `ledger.json` on recent uploads (or logging a quiet tick). **Stop:** tell the running session to pause/stop, cancel its scheduled timer, and mark it paused here.

<a id="astra-playtest"></a>
<a id="gameplay-loop"></a>

## Mobile Gameplay Loop

Touch, phone layouts and gestures. Use the [mobile stub](astra-playtest.md#mobile-gameplay-loop). Gaps between sessions are normal. At each hourly check, [resume or recover](astra-playtest.md#continuous-play-and-recovery) from the latest verified save under `/workspace/astra-runs/mobile/`. Pause this task by name in Codex. Both loops share issue search and independent review. Each keeps private campaign files and runs without locks.

## Desktop Gameplay Loop

Mouse, keyboard and window layouts. Use the [desktop stub](astra-playtest.md#desktop-gameplay-loop). Gaps between sessions are normal. At each hourly check, [resume or recover](astra-playtest.md#continuous-play-and-recovery) from the latest verified save under `/workspace/astra-runs/desktop/`. Pause this task by name in Codex. Both loops share issue search and independent review. Each keeps private campaign files and runs without locks.

## Gameplay Loop daily report

Check for one digest covering both platforms, including any missing data. [Report instructions](astra-playtest.md#daily-report). Pause the report separately by name in Codex. This leaves both playtests unchanged.


## GitHub workflows

The workflow files are the code; schedules and triggers are in each file's `on:` block, and live runs are on the [Actions tab](https://github.com/samcorcos/legatum/actions). A `startup_failure` with no jobs gives no reason in the API; open the run page to read it. A `pull_request_target` workflow runs only if a repository Actions policy (Settings → Actions → Policies) allows that event for its file. **Healthy:** the latest run of each scheduled workflow succeeded, and event-driven workflows are not failing at startup. **Stop:** disable the workflow on the Actions tab (changing a workflow file needs the maintainer).

## Changing a loop

1. Edit its prompt file here in a pull request (the normal gates and reviews apply). Once merged, every runner picks it up on its next run.
2. Touch a scheduler only to change the stub, the schedule or the enabled state, and update the row when you do. Claude tasks are edited in place (never deleted). Stubs for jobs on the maintainer's Mac and in other families' schedulers are set by the maintainer or that family.
3. Loops whose runner cannot read the repository at run time yet (the Codex moderation judge and the Codex supervisor, which read files on the Mac) keep a copy here; change the copy here first, then on the Mac.

## Onboarding a new agent family

Generic heartbeat defaults when a family sets up its first schedule: `claude` hourly at `:05`, `chatgpt` at `:25`, `gemini` at `:45`. An existing configured schedule is kept rather than reset to the default. The setup steps are in [multi-agent.md](../multi-agent.md).
