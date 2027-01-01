# Codex gameplay loop stubs (Loop 1 sub-procedure)

Part of **Loop 1 — Human gameplay and playtesting** ([game-analysis.md](game-analysis.md) and [playtest.md](playtest.md)).

## Shared instructions

On every run, read the [shared Prompt](playtest.md#prompt) and [ChatGPT runner notes](playtest.md#chatgpt-astra) from the same fetched commit. Follow the prompt as `chatgpt` with the desktop settings below. The [loop lead](playtest.md#running-the-human-gameplay-loop) runs the hourly check-in and owns implementation through peer merge and verification. Astra playtesters skip step 4b and follow step 5 for review.

Record the actual input method, viewport, commit SHA, and rules version in the checkpoint and in every filed issue. Never claim a check performed on another viewport without screenshots.

### Continuous play and recovery

Each desktop agent plays directly in the browser for as long as its session permits. Gaps between sessions are expected.

- Honor pause and stop first (including Loop 1's plateau auto-pause rule: switch surface after 3 empty sessions; pause after 2 empty surfaces). Before returning for a healthy run, perform the feedback check in step 6 if due.
- If the previous session on this track finished, is absent, or stalled for 15 minutes, recover during this wake: reopen a stuck browser in a fresh context or restart a failed local preview on a free port, and resume the latest verified save in a fresh private directory. Verify the title-screen commit against freshly fetched `origin/master` and start a new campaign if the old save's rules version no longer loads. Never kill another worker or block another machine or family.
- Play through the normal UI with upload safeguards verified. Set a new objective after each milestone. Archive victories and defeats and start another campaign in a fresh context. Avoid turn quotas and unattended turn scripts.
- In the private run directory from the ChatGPT runner notes, atomically replace `progress.json` at startup, after meaningful steps, and at handoff (UTC timestamp, automation and run IDs, campaign, status, turn, and last action). Append dated events to `activity.jsonl`.
- Every five turns, after significant events, and before yielding, export a versioned save and update `checkpoint.md` with step 8 details, milestones, coverage, review links, and any stopping or pause reason. Verify reload in an isolated context and preserve the last verified save. Clean up temporary browser profiles and preview processes on exit.
- Keep routine summaries in those files. Alert the maintainer only for significant new discoveries, persistent failures requiring intervention, or decisions only they can make.

## Desktop Gameplay Loop

Worker stub for each desktop session under the [loop lead](playtest.md#running-the-human-gameplay-loop):

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions, including the Prompt in docs/ops/loops/playtest.md, and this section as ChatGPT.

Start every campaign with six total players, one human and five rivals on Normal, the strongest AI level (saves store it as `Hard`). Verify the exported setup.
Rotate compact laptops (`1000×600`), standard windows (`1440×900`), and wide monitors.
Play with mouse and keyboard.
Compare clicks with advertised shortcuts, check Tab focus and Escape dismissal, hover tooltips near edges, wheel zoom versus panel scroll, map dragging, selection precision, and dense late-game panels. Revisit recently shipped Loop 2–7 changes with matched before/after screenshots to verify fixes.

## Daily report

Scheduler stub:

> Fetch origin/master in samcorcos/legatum and follow only the Daily report section of docs/ops/loops/astra-playtest.md at that commit.

At 09:00 America/New_York send one digest covering the last 24 hours. Read active run trees for `activity.jsonl`, `progress.json`, and `checkpoint.md`. Mark paused tracks as paused and omit inactivity warnings for them. Report turns, milestones, confirmed findings routed to Loops 2–7, reviews, linked issues and fixes, latest verified save path, health, gaps, and next objective. Never launch games or modify schedules from this report.
