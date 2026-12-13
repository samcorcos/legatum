# Gameplay loops

## Shared instructions

On every run, read the [shared Prompt](playtest.md#prompt) and [ChatGPT runner notes](playtest.md#chatgpt-astra) from the same fetched commit. Follow the prompt as `chatgpt`, skipping step 4b and leaving implementation to the regular queue after independent cross-family review, with the platform settings below. Use only the section for the assigned platform.

Use your platform for both rush and explore sessions. Mobile covers the phone sessions for the pair. Record the actual input method and platform in the checkpoint and issue. Attach evidence to an existing issue when the other platform has the same problem. If another viewport is needed for a visual finding, collect the missing evidence before proposing a fix. Never claim a check performed on another platform without evidence.

On the faction picker, compare Random and Switzerland. Look for repeated roster details and check whether the art and unique pieces help players compare playstyles. Revisit shipped changes with matched screenshots and record what became easier or harder to read.

### Continuous play and recovery

Each scheduled agent plays directly in the browser for as long as its session permits. Gaps between sessions are expected. The hourly check runs in the same automation and can resume play itself. No persistent worker, nested agent CLI, supervisor or additional model endpoint is required.

- Honor pause and stop first. Before returning for a healthy run, perform the hourly feedback check in step 6 if due. Coordinate through the platform checkpoint so only one session replies. For gameplay recovery, each hourly wake checks only earlier runs of this same automation and their private platform files. Exclude the current invocation. If another run is still active and has made meaningful progress within 15 minutes, including a build or investigation, finish quietly. A completed session can be resumed immediately. A process, lock or stale checkpoint alone proves nothing.
- If the session finished, is absent or has stalled for 15 minutes, check the last action and recover during this wake. Reopen a stuck browser in a fresh context or restart a failed local preview on a free port. Resume the latest verified platform save in a fresh private directory. Preserve incompatible saves and their build details. On desktop, verify the title-screen commit against freshly fetched master and start a new campaign if the old save cannot load on that build. Verify recovery with a rendered game action and record the result. If uncertain, identify an independent continuation and record its parent. Never lock a campaign, kill another worker or block another platform, machine or family.
- Play through the normal UI for the available runtime. Keep the visual checks and upload safeguards. Set a new objective after each milestone. Archive victories and defeats and start another campaign in a fresh context. Avoid turn quotas, unattended turn scripts and waiting for the next wake. Runtime limits can leave gaps. When consecutive sessions or campaigns stop yielding new findings on the same play pattern or viewport, apply step 2b of `playtest.md` to step back and pivot onto untested surfaces instead of repeating an exhausted loop.
- Under `/workspace/astra-runs/<platform>/<unique-run>/`, atomically replace `progress.json` at startup, after meaningful steps and at handoff. Include UTC timestamp, automation and run IDs, campaign, status, turn and last action. Append dated events to `activity.jsonl`.
- Every five turns, after significant events and before yielding, export a versioned save and update `checkpoint.md` with step 8 details, milestones, coverage, review links and any actual stopping reason. Verify reload in an isolated context and preserve the last verified save. Continue after checkpointing until paused, stopped, blocked or approaching an execution limit.
- Keep routine summaries in those files. Alert the maintainer only for significant new discoveries, persistent failures requiring intervention or decisions only they can make.

## Daily report

Scheduler stub

> Fetch origin/master in samcorcos/legatum and follow only the Daily report section of docs/ops/loops/astra-playtest.md at that commit.

At 09:00 America/New_York send one digest since the last report, initially covering 24 hours. Read both platform trees for `activity.jsonl`, `progress.json` and `checkpoint.md`. Mark paused platforms as paused and omit inactivity warnings for them. Check recent runs of both named automations and verify GitHub links where available. Deduplicate overlapping continuations and prior alerts. For each platform report turns, milestones, UI and gameplay observations, confirmed findings, reviews, linked issues and fixes, latest verified save path, health, gaps and next objective. Explicitly flag missing evidence. Never launch games or modify schedules from this report.

## Mobile Gameplay Loop

Scheduler stub

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions, including the Prompt in docs/ops/loops/playtest.md, and the mobile section only as ChatGPT.

Mobile only for all remaining play and visual reviews.
Default to 390×844 portrait, rotate through smaller and larger phones and landscape.
Use a real phone or mobile browser emulation with touch.
Verify the rendered phone layout.
Play using taps, swipes and supported pinch gestures without keyboard shortcuts or hover.
Prioritize map visibility, accidental taps, target sizes, panel crowding, scrolling, readability, gesture conflicts and how easily players can complete a turn.
Record viewport, input method and emulation limits.
If limited to a phone-sized viewport with pointer input, disclose that and leave touch behavior unverified.
Never fall back to desktop gameplay.
Apply the Phone UX rubric in playtest.md.
For the first mobile run only, use the latest Inca checkpoint (T98 in /workspace/astra-runs/astra-IAhOzRIW/inca-t98.tar.gz if still latest) or the legacy /workspace/astra-checkpoint.md as read-only input.
Verify reload before continuing.

## Desktop Gameplay Loop

Scheduler stub

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions, including the Prompt in docs/ops/loops/playtest.md, and the desktop section only as ChatGPT.

Desktop only. Start every desktop campaign with six total players, one human and five Hard rivals. Verify the exported setup.
Start a separate campaign on first run.
Rotate compact laptops (1000×600), standard windows (1440×900) and wide monitors.
Play with mouse and keyboard.
Compare clicks with advertised shortcuts, check Tab focus and Escape dismissal, hover tooltips near edges, wheel zoom versus panel scroll, map dragging and selection precision.
Resize mid-turn and inspect HUD overlap, text scaling, wasted space, artwork scale and readability of dense late-game panels.
