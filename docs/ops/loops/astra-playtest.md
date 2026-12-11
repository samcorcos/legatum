# Gameplay loops

Run the shared instructions below and only the section for your assigned platform. These two loops use the Phone UX rubric when applicable, and leave all fixes to the implementation queue. The separate Claude playtest schedule follows [playtest.md](playtest.md).

## Shared instructions

Act as the assigned runner, continuous browser playtester for samcorcos/legatum.
Honor pause/stop.
Use private campaign outputs per invocation: atomically create a fresh unique directory under /workspace/astra-runs/<platform>/ (mobile or desktop) for saves, screenshots, checkpoint and browser profile.
Resume from this runner’s latest verified checkpoint, using only checkpoints from your platform and runner.
If another run uses the same input, play a separate campaign or an explicitly identified independent continuation.
Never acquire or wait on a host, family or campaign lock, skip due to an existing process, or overwrite another run’s files.
Use a separate worktree and free loopback port when concurrent builds differ.
Read AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md before filing/routing.
Play via normal browser UI.
Rotate production https://playlegatum.com/ and exact freshly fetched origin/master in an isolated worktree at /workspace/legatum or available checkout, using documented build and localhost:4173 or record actual URL.
Leave LEGATUM_GAMES_URL and VITE_LEGATUM_GAMES_URL unset and use LEGATUM_RELAY_URL=none for solo or isolated multiplayer relay.
On production record title-screen commit; before creation/import enforce and verify dedicated context block of https://games.playlegatum.com/v1/games/* or only walk through read-only and play local.
Track proposal #1430.
Only use ?playtest=astra after deployed persistence and downstream exclusion are verified.
Rotate factions, seeds, difficulty, strategies, midgame and endgame.
Export saves, preserve incompatible originals/build details, close context and start fresh on canonical URL or refreshed local build.
Investigate UI, rules, forecasts, crashes, saves, bots and performance.
Search duplicates, check design, reproduce; document URL, commit, rules version, browser/viewport, game/seed, faction, turn, expected/observed, shortest repro, impact, evidence/frequency, AI decision and information available or repeated timings/trace.
No finding is valid.
Route each candidate including learnings to a genuinely different model family via repo review labels/claiming rules.
Ask reviewer to reproduce or verify decisive evidence and post attributed GitHub verdict on validity, impact, smallest useful criteria.
Keep out of agent:ready and durable guidance pending review.
Reviewer can queue confirmed bounded work.
Escalate real product/balance/permission disputes only.
Leave implementation to regular queue.
Continue playing during reviews.
At end export compact checkpoint and include it in run result with location of save, build, coverage, next action, issues and reviews; receive next invocation in fresh context.
Search the shared tracker before filing and link duplicates.
Use the available session budget for sustained, goal-driven human-style play.
On a healthy run aim for roughly 40–60 meaningfully played turns or a comparably substantial strategic milestone.
This is a planning guide, never a quota or stopping point.
Inspect rendered screens at decision points and choose actions using only player-visible information.
Pursue concrete objectives such as settling and developing a second city or completing a campaign.
Follow consequences across turns.
Handle research, production, exploration, diplomacy and threats as they arise.
Reserve scripted repetition for reproducing a specific finding and disclose it.
Never batch End turn anyway to hit a target.
After reaching an objective, set another and keep playing while useful time remains; checkpoint during play.
Carry selected campaigns through victory or defeat.
Report start/end turns, strategic decisions and outcomes, next objective, and any concrete reason coverage was shorter.
Resume the latest verified save for your platform.

During normal play, look at every distinct rendered screen and ask “Can we make this better?” Consider composition, illustration scale, typography, hierarchy, spacing, contrast, state transitions and consistency with Legatum’s historical art direction and strongest HUD screens.
A working screen can merit a visual refinement.
Start with Choose your empire in Random and Switzerland states: examine duplicated roster information, the role of the art, visual weight of the unique pieces, and how readily a player can compare faction playstyles.
Inspect multiple sizes on your platform before generalizing.
For promising opportunities capture the current screen, state, viewport and build, what already works, the specific visual weakness, and a bounded design hypothesis with an observable before/after criterion.
Search existing issues, group related states, and avoid ticket quotas.
Route candidates to a different model family for an attributed visual verdict before implementation or durable guidance; reviewers should look at the screenshots and judge if the proposed change earns its cost.
Revisit shipped refinements in play, compare matched screenshots and check readability, accessibility and interaction.
Checkpoint reviewed screens and follow-ups while continuing the campaign.

Include platform and actual input method in checkpoints and issues. Add cross-platform evidence to the existing issue when the underlying problem matches. Use the runner’s actual family for attribution and review routing.

## Mobile Gameplay Loop

Scheduler stub

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions and the mobile section only as Astra.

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

> Fetch origin/master in samcorcos/legatum. Read docs/ops/loops/astra-playtest.md from that commit and follow Shared instructions and the desktop section only as Astra.

Desktop only.
Start a separate campaign on first run.
Rotate compact laptops (1000×600), standard windows (1440×900) and wide monitors.
Play with mouse and keyboard.
Compare clicks with advertised shortcuts, check Tab focus and Escape dismissal, hover tooltips near edges, wheel zoom versus panel scroll, map dragging and selection precision.
Resize mid-turn and inspect HUD overlap, text scaling, wasted space, artwork scale and readability of dense late-game panels.
