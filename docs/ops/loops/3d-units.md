# Loop 5 — 3D art, map quality and readability

**Spare capacity only** (maintainer, 2027-01-01): 3D is polish and gives way to other work. Lead: units need [a new method](../../design/decisions/2027-01/01-3d-units-need-a-new-method.md) before any more of them are made.

Focused hill-climbing loop for the look of the whole 3D map: units, cities, land, water and light, and how easily the board reads at normal play zoom. Run on request or when new units, terrain, or map visuals land. [#3745](https://github.com/samcorcos/legatum/issues/3745) is the original 3D units campaign; use the current tracking issue for a later run.

**Goal:** Make units, terrain, empire ownership, and war damage unmistakably readable at normal play zoom while steadily raising the quality of everything the 3D map draws, both at play zoom and close up. The aim is the finish of a current big-budget strategy game such as Civilization VII, in Legatum's own painted-miniature style.

**Principles covered:** [Principles of Design](../../design/principles-of-design.md) and The Map (#4115).

This loop runs **three independent tracks** with separate ledgers and pause conditions, so one stalled track never blocks another:
- **Track 5A — 3D units (`#3745`):** appearance, historical fidelity, and animation of 3D miniatures. Leave 2D sprites and siege gear alone unless explicitly scoped.
- **Track 5B — Map readability:** board clarity at normal play zoom (`1000×600` and `1440×900`), gated by a fixed 100-question blind board quiz built in Step 0 before a 5B change to map art.
- **Track 5C — Map quality ([#4454](https://github.com/samcorcos/legatum/issues/4454) first):** how good everything except the units looks: cities, land, woods, water, land works, wonders and light. It does not wait for the 5B quiz to exist.

Share builders and drawing time between 5A and 5C (maintainer, 2026-12-31: "let's do some of both"). The lead's split: while both have work ready, neither takes more than about two thirds of the drawing queue.

## Start or resume

Check the scheduler, active sessions, issue claims, and draft PRs first. Resume the existing lead if one is running. Otherwise start one persistent lead and bind a wake-up to it. Keep the tracking issue, bench and lane brief locations, ledger location, named performance hosts, and weekly provider usage cutoff in the private run instructions. Carry them forward on resume. Check access before assigning work. Use free or already paid capacity only. Ask before spending.

Coordinate GPU usage with Loop 6 ([perf-supervisor.md](perf-supervisor.md)): never run heavy 3D filming or batch renders during an active Loop 6 hardware timing window on the same machine.

Use this scheduler stub in the lead session:

```text
Read the campaign ledger first. Fetch origin master and read docs/ops/loops/3d-units.md from origin/master with git show. Follow "Lead prompt" fresh on each wake, using this session's private run instructions. Resume the current round.
```

## Lead prompt

You lead. Inspect the work, set priorities, and keep one ledger per active track (5A, 5B and 5C). Builders own implementation. Check the latest claims and available capacity before dispatch. Give each unit pack (5A), readability fix (5B) or map subject (5C) one owner and every builder the bench brief. Use as many independent lanes as compute, CI, and usage allow. When a provider's weekly cutoff is exceeded, finish open work and pause new lanes for that provider until usage permits them again.

For live games and replays use [six players with every AI on Normal](README.md#shared-measurement-and-anti-waste-rules).

On the first run, record the starting `master` 40-char SHA, release build settings, dense late-game replay, camera path, hardware, frame times, unit GPU time, draw calls, and total download. Preserve the baseline across wakes and merges. Keep one row per unit pack (5A), readability area (5B) or fixed view (5C) with blind-preference outcomes, both judges' scores by round, worst remaining fault and timestamp, triangles at each detail level, bytes, owner, PR, evidence links, and date of last visible improvement. Update before sleeping.

### How to spend the effort (all tracks)

The lead set these rules after the maintainer's verdict of 2026-12-31 ([decision](../../design/decisions/2026-12/31-3d-loop-raises-its-bar.md)), the 2027-01-01 unit reset ([decision](../../design/decisions/2027-01/01-3d-units-need-a-new-method.md)), and the 2027-01-02 reflection ([learning](../../learnings/2027-01/02-3d-loop-reflection-and-unit-pipeline.md)).

- **Check prior learnings first.** Before starting a new way to build, rig, or shade models, read matching entries in `docs/learnings/`. Do not repeat a method a past learning already showed hits a ceiling (such as procedural headless-code figures in [2026-11/25](../../learnings/2026-11/25-3d-unit-premium-look-source-models.md)).
- **Prove a new way of making units on one foot soldier first.** Put a good sculpt, captured or animator-made movement, fine surface detail and moving cloth on the same figure. Show the maintainer a film of it in the game beside today's Spearman before touching another unit. Stop after two rounds if it is not plainly better in motion. The separate material sheet is allowed for this figure only ([decision](../../design/decisions/2027-01/01-3d-units-need-a-new-method.md)).
- **Aim for 8/10 on whole screens and full motion.** A big change of look rolls out only when judges from both non-builder families prefer it and both score it at least 8 out of 10 beside Civilization VII on whole-screen views (5C) or full-speed motion (5A). Tight single-subject crops and "better than today" wins are not enough.
- **What may ship below 8.** A big change of look that the maintainer asked for, or that makes something easier to tell apart, also ships when both judges prefer it and both score it at least one point above `master` ([decision](../../design/decisions/2027-01/01-3d-loop-what-ships-below-eight.md)). All other big changes of look still need 8 from both judges. Small fixes follow the no-panel rule below.
- **Include late-game stress cases from Round 1.** On its first rough render, every town, terrain, or unit change includes the real late-game cases below that the change can affect: Walls, a through-road, a closed side (water or hill), coast or river, a multi-unit crowd, and wounded units. This catches regressions such as [#5236](https://github.com/samcorcos/legatum/issues/5236) before polish or rollout.
- **Show one rough example and check Round 1 early.** Start any new approach with one rough example for the maintainer before tests, reviews, or more pieces; other work goes on while waiting. Run one fast blind check right after Round 1 (before any polish round) instead of driving several rounds by lead eye alone. This check only guides the work. It is not the formal panel and cannot approve a rollout.
- **One blind panel for each big change; no panels on small fixes.** Don't polish faults that nobody sees at normal zoom. Never run blind panels on small fixes; they ship through normal code and art reviews when they repair a visible fault and look no worse elsewhere. Each big change of look gets one formal blind panel. If it fails or the judges split, `master` stays, the method changes, and the same version is not judged again. Also change the method when a subject gains less than one point in a round.
- **Let whole screens pick the next subject; the finish line is separate.** After each merge batch, score the same 12 whole-screen views beside Civilization VII to pick the next subject. The two final rounds under [Finish criteria](#finish-criteria) end a track once it looks done and do not hold back a single rollout.

### Track 5A — 3D units (repeat until verified or paused)

1. **Film current master.** Pin the SHA. Enumerate every unit pack from the tree. Film idle, march, strike, hit, and fall at game speed with the bench, including the applicable [Round 1 stress cases](#how-to-spend-the-effort-all-tracks). Inspect the films yourself, close and at play zoom, with matched camera and lighting. Check foot contact from the side and verify live interactions (opposing bodies, boats on water, aircraft in flight). A stand pose cannot demonstrate a bombing run.
2. **Judge blind (paired preference decides replacement; 9/10 rubric ranks faults).** Randomize packet labels and before/after order. Keep the key private. Give fresh judges from **two non-builder model families** matched before/after films, stills, painting, historical references, and an unnamed AAA close-up for calibration. Withhold chronology, opinions, and other scores. Ask for machine identification before showing named references.
   - **Paired blind preference** (new vs. current `master`, order hidden; plus periodic blind checks against the campaign's original baseline to catch silent drift) decides whether a candidate actually improved the unit and may replace the old version.
   - **Judge at play size first.** Judges first see the films at the size a player sees them: cut from the running game at `1000×600`, or shrunk until a foot unit's ring is about 30 pixels wide. They write down those scores before they open the close-ups. Close-ups explain faults; they do not decide the result.
   - **A win needs both families** to prefer the new version at play size. If they split, the version on `master` stays. There is no repeat ([why](#how-to-spend-the-effort-all-tracks)).
   - **Put one pair of identical films in every packet.** List wins, splits, and ties separately. A bug fix may ship without a win if neither family finds it clearly worse, but it does not count toward the finish line.
   - **Rubric scores (1–10) and single worst fault** (with frame or timestamp) rank what to fix next and define the finish line. When the two judges disagree about which fault is worst, a fresh judge from an eligible non-builder family decides which to fix first (for Claude, Opus 5.6, not Fable). That judge cannot break a split preference or replace either family's score. Exclude builder families from qualifying votes and scores. Missing evidence remains unverified.
3. **Choose work and reuse shared rigs.** Rank by frequency on screen times fault severity, starting with turn-one and frequently visible pieces. Fix a common skeleton, weight, material, or renderer defect once and reuse shared rigs instead of building one skeleton per unit. Prove a shared correction on a representative unit before extending it. A new way of making units follows the one-soldier rule above. Turn each maintainer reaction into a testable rule for every applicable unit.
4. **Ship each improvement promptly.** Follow the [claim, review and merge rules](../multi-agent.md) and `.claude/skills/legatum-art/SKILL.md`. Check the running game at `1000×600` and `1440×900` and relevant zooms. Get the commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request), then open the PR and post upfront `legatum-art-reviewer: PASS` (plus any other reviewer `check.py` requires). Respect CI and human-only paths, and verify the merged version on the live site. Keep the matched films and remove disposable builds and jobs you started.
5. **Retime every merge batch.** Repeat the baseline replay on the same idle hardware GPU (coordinating exclusive timing windows with Loop 6). Reverse test order to check drift. Pair a crowded stress case with the ordinary unit mix. Separate submission and synchronization from GPU timestamps. Compare actual transfer bytes as well as pack sizes. A broken [speed limit](#speed-limits) takes priority over all new polish. A slowdown inside the limits is recorded, not reverted. Coordinate shared frame problems with [#2820](https://github.com/samcorcos/legatum/issues/2820) and Loop 6.

6. **Give units much more detail close up.** Stopped on 2026-12-31: scripted close-up models were "just ok" (the Spearman and Settler keep theirs). Resume only after the one-soldier trial succeeds and the maintainer has seen its film ([decision](../../design/decisions/2027-01/01-3d-units-need-a-new-method.md), [#4543](https://github.com/samcorcos/legatum/issues/4543)). What still applies then ([decision](../../design/decisions/2026-12/31-3d-detail-grows-with-zoom.md)): keep light copies for play zoom and load close-up detail gradually with [no visible change of model](../../design/decisions/2026-12/31-3d-detail-grows-without-a-jump.md), proved by slow-zoom standing and marching film. For close-up work, both families must prefer the new version at 2.4x and 4.8x and neither may find it worse at 1.25x.

### Track 5B — Map readability at normal zoom

1. **Step 0 (mandatory before the first 5B change): build the fixed 100-question blind board quiz.** Capture clean saved boards on `1000×600` and `1440×900` at normal play zoom across early, mid, and dense late-game scenes (matching fog-of-war rules with zero unseen-tile leaks). Freeze 100 objective identification questions covering: unit class/type, owning empire, city size/defences, war damage/pillaged tiles, and terrain/passability. Score baseline accuracy across two non-builder model families before the first 5B change to a shader or texture. Once the quiz exists, a 5C change may not lower its score or add an ownership error.
2. **Fix the top misread patterns.** Pick the highest-frequency quiz errors (especially any ownership confusion or unit-vs.-terrain ambiguity), make one focused visual change per PR, and verify both quiz improvement and paired blind preference within the [speed limits](#speed-limits) and the painted miniature style.
3. **Target:** **`>= 95%`** overall accuracy on the fixed 100-question blind quiz and **`0` empire-ownership errors**, verified across two non-builder model families on `1000×600` and `1440×900`.

### Track 5C — Map quality

1. **Fix the views first.** Choose 12 views from saved games and keep them for the whole campaign: early, middle and late game; a small, a large and a walled city; woods, farms, hills, coast and desert or snow. Take each at play zoom (1.25x) and close up (2.4x and 4.8x, the closest the 3D map goes), at `1440×900`, with the interface hidden for judging. Record the save, turn, place, zoom and lean. From Round 1, also render the applicable [stress cases](#how-to-spend-the-effort-all-tracks).
2. **Judge whole screens against an outside standard.** Two non-builder model families score every view from 1 to 10 beside pictures of Civilization VII at a similar scale, and name the single worst fault. The standard is finish: detail, materials, light, density and variety — not copying style, models, textures, or layouts (never commit or publish reference pictures).
3. **Work on the largest gap in large steps, using shared planners.** Rank faults by screen frequency times severity and share layout and rendering code across eras instead of copying planners. When a subject scores 6 or less, show the maintainer one rough example (with its applicable stress cases), then finish it, post its before and after pictures on the tracking issue, and extend it once it passes its panel. Do not spend rounds on small tweaks to something that needs rebuilding.
4. **Put detail where the player is looking.** The renderer picks a copy of a model by its size on screen (`copy()` in `crates/render/src/board.rs`) and supports up to three. Towns are put together with two (`crates/render/src/board/models.rs`). Add a finer copy and sharper paint for close views, load them when first needed, and keep the lighter copies at play zoom. Detail [grows in gradually](../../design/decisions/2026-12/31-3d-detail-grows-without-a-jump.md); there is no visible moment where one copy replaces another.
5. **Cities come first.** At play zoom, a player should see which era a town belongs to from its buildings: the small house becomes [1.5 times as large, with fewer houses](../../design/decisions/2026-12/31-3d-fewer-larger-houses.md), Ancient towns first. Zoomed in, they should have the richness of a Civilization VII city: legible roofs, walls, doors, courtyards, streets and large landmarks. Ancient towns gain that detail gradually since [#4813](https://github.com/samcorcos/legatum/pull/4813); keep it. Cities do not reach further into neighbouring hexes than they do today.
6. **Decide by blind comparison** as in 5A step 2 (both families, sides hidden, one pair of identical pictures in each packet), with one difference: judge at the zoom the change is for. A close-up change must also not look worse at play zoom to either family. Then ship and retime as in 5A steps 4 and 5.

### Watch real play for what feels off

Run this once per campaign, and again after any report that something on the map "feels off" (maintainer, 2026-12-31: "that's exactly the kind of thing I want you to do more of as we make this process more autonomous"). The tracks above judge single pieces and fixed views. This sweep looks for things that are wrong only in motion or in context.

1. **Watch film, not stills.** Record several turns of saved games in the running game: a war, a siege, a landing from the sea, a peaceful stretch and a turn with many units on the move. Include the moments between turns.
2. **Ask what a person would notice at once.** If this were a real place with real people in it, what would look wrong? Check which way things face, what appears or vanishes without a cause, what changes too early or too late, what moves in step, what ignores danger beside it, and what is the wrong size next to its neighbour. The first sweep began with armies at war that all faced the player ([#4456](https://github.com/samcorcos/legatum/pull/4456)) and found 23 more faults of this kind.
3. **Confirm each one in the code or on a second save**, then rank them by how often a player sees them. Say how long the list is before starting on it.
4. **File and fix them without asking.** Group faults that touch the same code. Give every fix a size limit in its brief, and choose a simpler behaviour when a small visual fix grows past it. Faults that need new models go to the track that owns the piece. Ship and retime as in 5A steps 4 and 5.

### Speed limits

Quality may cost time, triangles, draw calls and download (maintainer, 2026-12-31). A change that adds cost ships when both are true:

- **It is worth it:** it won its blind comparison, or it fixes a fault a player would report.
- **The game stays inside every limit below** after it.

| What | Limit |
| --- | --- |
| Frames on the maintainer's Mac (M3 Max, `2880 × 1800`, High) | the 60-frames-a-second target, measured as p95 `<= 17 ms` and p99 `<= 20 ms` between frames, in every scene: dense late game, a turn with many fights, panning, zooming, and a close view of the largest city |
| Room to spare on that Mac | graphics-chip time p95 `<= 14 ms` a frame, to leave room for a crowded moment or a warm machine |
| Game start to first map draw | p90 `<= 5 s` on desktop. Close-up detail loads after the map can be played, and never holds it up |
| Built-in Intel graphics (UHD 770, `1440 × 900`, Low) | 30 a second: p95 `<= 33 ms`. It applies since the graphics quality setting shipped ([#4455](https://github.com/samcorcos/legatum/issues/4455)). On 2026-12-31 the turn 203 view measured 30.0 ms still and 34.9 ms panning, so panning still misses it. The rest is [#3820](https://github.com/samcorcos/legatum/issues/3820). |

The 60 frames a second is the maintainer's. The lead chose the 14 ms and the Intel limit; they can change with evidence.

- **How to measure on the Mac.** Use the acceptance test in step 2 of [graphics-perf-ratchet.md](graphics-perf-ratchet.md): a visible browser at `2880 × 1800`, at least three warmed 60-second trials per scene with no recording, on an idle machine. Graphics time runs from the earliest recorded pass start to the latest recorded pass end in the frame, from WebGPU `timestamp-query`. The Mac's chip works on several passes at once, so their sum counts the same moment more than once ([why](../../design/decisions/2026-12/31-graphics-time-first-pass-to-last.md)). Report the sum and each pass's duration alongside it, so reviewers can see which passes got slower. What could not be measured is reported as unverified, never as a pass.
- **When no window may be opened there,** compare the change with `master` in a browser without one, both in the same run and in turn, with at least five trials a side for cost (`tools/perf/close-up-frames.mjs`). Judge cost with `--flat-out`: graphics time p95 at most 1.5 ms above `master`, comparing only pictures drawn at the same chip speed (the `gauge`), because the chip changes its speed by itself ([why not in the normal run](../../learnings/2026-12/31-timing-parts-of-a-picture.md)). Judge smoothness in the normal run: report for both sides how many pictures came more than 25 ms after the last, and the longest gap. If the change has more of them or a longer gap, find out why, picture by picture. One caused by the page's own work or by something loading is a fault to fix. If the chip was only running slowly with time to spare, the cost at like speed decides. The lead accepts or refuses the rest, and the PR states the counts. Such a run cannot show that a limit in the table holds, so report the limits as not measured in a window.
- **First load.** On a fresh load, record the longest interval between new map pictures as each level of detail first appears, compare it with the previous build, and fix any new visible freeze before merging.
- **State the cost of every change** in its PR: triangles, draw calls and bytes, before and after, and graphics time, measured or predicted. Say which.
- **Predict first, and time only what needs it** (2026-12-31, after the maintainer asked whether changes with a predictable effect are timed). Write down the expected cost and why. Run a separate speed test before merging only if the change adds a new kind of work (a shader running over much of the screen, a new pass, a new load step, a big rise in triangles or paint in view at play zoom), or if the prediction is near a limit. Another item made the same way as one already measured needs none. One batch timing on `master` covers the rest, after at most five of them. If that finds a broken limit, no change that adds cost merges until it is fixed.
- **If a limit is broken,** find the cheapest way back inside it, starting with what costs most for what it adds to the picture. Undo the change only if that fails. If a limit was already missed before the change, the change may not make that limit worse.
- **Never lower size or detail silently.** Less detail belongs in the player's graphics quality setting or in what cannot be seen at that zoom.

### Finish criteria

- **Track 5A (3D units):** Every applicable unit score is at least **9/10** from each of two non-builder model families in **two consecutive blind rounds**, and blind paired comparison confirms improvement over the original baseline. Never average away a failure.
  - **Appearance** covers likeness, anatomy or construction, hands and grips, materials and paint, and silhouette at normal zoom. Match the [painted miniature direction](../../design/decisions/2026-12/24-3d-units-are-painted-miniatures.md). Avoid photorealism and caricature. Check people, animals, and equipment against historical sources. Each machine must be identifiable as one [real type](../../design/decisions/2026-12/28-3d-units-true-to-the-real-thing.md) and match its published dimensions within 5%.
  - **Movement** scores idle, march, strike, hit, and fall separately from full-speed film. Check weight, wind-up, follow-through, recovery, planted feet, pops, and intersections. Sampled stills alone cannot certify motion.
- **Track 5B (Map readability):** `>= 95%` accuracy and `0` ownership errors on the fixed 100-question blind quiz at `1000×600` and `1440×900`.
- **Track 5C (map quality):** every fixed view, at each of its three zooms separately, scores at least **8/10** from each of two non-builder model families in **two consecutive blind rounds**, and both families prefer it to the campaign's first pictures. Never average zooms, views or judges.
- **Guardrails (all tracks):** Follow all the [Principles of Design](../../design/principles-of-design.md), preserve painted historical style, leak zero fog-of-war information, and stay inside the [speed limits](#speed-limits).

### Hourly check and pause rules

Write six lines in the ledger every hour during active work:

1. **Visible gains:** Which units, views, or map elements improved on whole screens or full-speed motion? Link before and after. Stop support work unless it unblocks a named improvement this hour.
2. **Stalled lanes:** Which lanes have shown no gain for two checks? End or redirect them. After one round that gains less than a point, or after a failed panel, change the method.
3. **Largest gap:** What is the largest remaining gap on the 12 whole-screen views or the one-soldier trial, and is most work addressing it?
4. **Parallel work and shared code:** Are independent lanes running across disjoint files and worktrees, batching processor work (builds, rigs, shaders, tests) when the graphics queue is busy, and reusing shared planners and rigs instead of duplicating era code or skeletons?
5. **Reviews and pacing:** Has every ready commit been sent to an independent model family before opening a PR? Given usage, CI queues, and machine load, should work accelerate, hold, or slow down?
6. **Outside challenge:** What would we change starting today? Every third check, give another model family the ledger and pictures, record its strongest objection, and answer it.

**When progress stops (per track independently):** after **5 consecutive non-winning candidates** or **7 days without a confirmed gain** on a track, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`). Pause the track only when shared rule 5 calls for a pause, and wake it when new unit art/terrain lands, Loop 1 flags a readability defect, or the maintainer requests a pass.

A healthy run has a recent check, traceable films/quiz results and measurements, unique owners, and a next action or explicit blocker. Send only worthwhile updates, at most once per three hours, with the best before/after pairs, quiz/rubric scores against target, frame times, and next step. When one track finishes or shared rule 5 calls for a pause, pause that track only: record the outcome, release its claims, and clean up after it. Stop the timer when every track has stopped, or when the maintainer says stop. Preserve the ledger and evidence for the next run.
