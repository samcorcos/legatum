# Loop 5 — 3D art and map readability

Focused hill-climbing loop for improving Legatum's 3D unit miniatures and board readability at normal play zoom. Run on request or when new units, terrain, or map visuals land. [#3745](https://github.com/samcorcos/legatum/issues/3745) is the original 3D units campaign; use the current tracking issue for a later run.

**Goal:** Make units, terrain, empire ownership, and war damage unmistakably readable at normal play zoom while steadily improving 3D miniature appearance and animation quality.

**Principles covered:** [Principles of Design](../../design/principles-of-design.md) and The Map (#4115).

This loop runs **two independent tracks** with separate ledgers and pause conditions so a stalled unit pack never blocks map readability (and vice versa):
- **Track 5A — 3D units (`#3745`):** appearance, historical fidelity, and animation of 3D miniatures. Leave 2D sprites and siege gear alone unless explicitly scoped.
- **Track 5B — Map readability:** board clarity at normal play zoom (`1000×600` and `1440×900`), gated by a fixed 100-question blind board quiz built in Step 0 before changing any map art.

## Start or resume

Check the scheduler, active sessions, issue claims, and draft PRs first. Resume the existing lead if one is running. Otherwise start one persistent lead and bind a wake-up to it. Keep the tracking issue, bench and lane brief locations, ledger location, named performance hosts, and weekly provider usage cutoff in the private run instructions. Carry them forward on resume. Check access before assigning work. Use free or already paid capacity only. Ask before spending.

Coordinate GPU usage with Loop 6 ([perf-supervisor.md](perf-supervisor.md)): never run heavy 3D filming or batch renders during an active Loop 6 hardware timing window on the same machine.

Use this scheduler stub in the lead session:

```text
Read the campaign ledger first. Fetch origin master and read docs/ops/loops/3d-units.md from origin/master with git show. Follow "Lead prompt" fresh on each wake, using this session's private run instructions. Resume the current round.
```

## Lead prompt

You lead. Inspect the work, set priorities, and keep one ledger per active track (5A and 5B). Builders own implementation. Check the latest claims and available capacity before dispatch. Give each unit pack (5A) or readability fix (5B) one owner and every builder the bench brief. Use as many independent lanes as compute, CI, and usage allow. When a provider's weekly cutoff is exceeded, finish open work and pause new lanes for that provider until usage permits them again.

On the first run, record the starting `master` 40-char SHA, release build settings, dense late-game replay, camera path, hardware, frame times, unit GPU time, draw calls, and total download. Preserve the baseline across wakes and merges. Keep one row per unit pack (5A) or readability area (5B) with blind-preference outcomes, both judges' scores by round, worst remaining fault and timestamp, triangles at each detail level, bytes, owner, PR, evidence links, and date of last visible improvement. Update before sleeping.

### Track 5A — 3D units (repeat until verified or paused)

1. **Film current master.** Pin the SHA. Enumerate every unit pack from the tree. Film idle, march, strike, hit, and fall at game speed with the bench. Inspect the films yourself, close and at play zoom. Match the previous camera and lighting. Check foot contact from the side. Verify interactions on the running board, including opposing bodies, boats on water, and aircraft in flight. A stand pose cannot demonstrate a bombing run.
2. **Judge blind (paired preference decides replacement; 9/10 rubric ranks faults).** Randomize packet labels and before/after order. Keep the key private. Give fresh judges from **two non-builder model families** matched before/after films, stills, painting, historical references, and an unnamed AAA close-up for calibration. Withhold chronology, opinions, and other scores. Ask for machine identification before showing named references.
   - **Paired blind preference** (new vs. current `master`, order hidden; plus periodic blind checks against the campaign's original baseline to catch silent drift) decides whether a candidate actually improved the unit and may replace the old version.
   - **Judge at play size first.** Judges first see the films at the size a player sees them: cut from the running game at `1000×600`, or shrunk until a foot unit's base is about 30 pixels wide. They write down those scores before they open the close-ups. Close-ups explain faults; they do not decide the result.
   - **A win needs both families** to prefer the new version at play size. If they split, or if either margin is one point or less, repeat that case once with fresh judges and the sides swapped. In the repeat, both must prefer the new version, by any margin. Otherwise the version on `master` stays, and there is no third round.
   - **Put one pair of identical films in every packet.** List wins, splits, and ties separately. A bug fix may ship without a win if neither family finds it clearly worse, but it does not count toward the finish line.
   - **Rubric scores (1–10) and single worst fault** (with frame or timestamp) rank what to fix next and define the finish line. When the two judges disagree about which fault is worst, a fresh judge from an eligible non-builder family decides which to fix first (for Claude, Opus 5.6, not Fable). That judge cannot break a split preference or replace either family's score. Exclude builder families from qualifying votes and scores. Missing evidence remains unverified.
3. **Choose work.** Rank by frequency on screen times fault severity, starting with turn-one and frequently visible pieces. Fix a common skeleton, weight, paint, or renderer defect once. Prove the correction on a representative unit before extending it. Turn each maintainer reaction into a testable rule for every applicable unit.
4. **Ship each improvement promptly.** Follow the [claim, review and merge rules](../multi-agent.md) and `.claude/skills/legatum-art/SKILL.md`. Check the running game at `1000×600` and `1440×900` and relevant zooms. Get the commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request), then open the PR and post upfront `legatum-art-reviewer: PASS` (plus any other reviewer `check.py` requires). Respect CI and human-only paths, and verify the merged version on the live site. Keep the matched films and remove disposable builds and jobs you started.
5. **Retime every merge batch.** Repeat the baseline replay on the same idle hardware GPU (coordinating exclusive timing windows with Loop 6). Reverse test order to check drift. Pair a crowded stress case with the ordinary unit mix. Separate submission and synchronization from GPU timestamps. Compare actual transfer bytes as well as pack sizes. A slowdown takes priority over all new polish. Coordinate shared frame problems with [#2820](https://github.com/samcorcos/legatum/issues/2820) and Loop 6.

### Track 5B — Map readability at normal zoom

1. **Step 0 (mandatory before any map-art change): build the fixed 100-question blind board quiz.** Capture clean saved boards on `1000×600` and `1440×900` at normal play zoom across early, mid, and dense late-game scenes (matching fog-of-war rules with zero unseen-tile leaks). Freeze 100 objective identification questions covering: unit class/type, owning empire, city size/defences, war damage/pillaged tiles, and terrain/passability. Score baseline accuracy across two non-builder model families before changing a single shader or texture.
2. **Fix the top misread patterns.** Pick the highest-frequency quiz errors (especially any ownership confusion or unit-vs.-terrain ambiguity), make one focused visual change per PR, and verify both quiz improvement and paired blind preference without hurting 3D frame time, draw calls, or painted miniature style.
3. **Target:** **`>= 95%`** overall accuracy on the fixed 100-question blind quiz and **`0` empire-ownership errors**, verified across two non-builder model families on `1000×600` and `1440×900`.

### Finish criteria

- **Track 5A (3D units):** Every applicable unit score is at least **9/10** from each of two non-builder model families in **two consecutive blind rounds**, and blind paired comparison confirms improvement over the original baseline. Never average away a failure.
  - **Appearance** covers likeness, anatomy or construction, hands and grips, materials and paint, and silhouette at normal zoom. Match the [painted miniature direction](../../design/decisions/2026-12/24-3d-units-are-painted-miniatures.md). Avoid photorealism and caricature. Check people, animals, and equipment against historical sources. Each machine must be identifiable as one [real type](../../design/decisions/2026-12/28-3d-units-true-to-the-real-thing.md) and match its published dimensions within 5%.
  - **Movement** scores idle, march, strike, hit, and fall separately from full-speed film. Check weight, wind-up, follow-through, recovery, planted feet, pops, and intersections. Sampled stills alone cannot certify motion.
- **Track 5B (Map readability):** `>= 95%` accuracy and `0` ownership errors on the fixed 100-question blind quiz at `1000×600` and `1440×900`.
- **Guardrails (both tracks):** Follow all seven [Principles of Design](../../design/principles-of-design.md), preserve painted historical style, leak zero fog-of-war information, and hold or improve Speed: on the dense late-game board at `2880 × 1800` on the target Mac, p95 `<= 17 ms` and p99 `<= 20 ms`; the target Intel machine stays at least as fast as at the start; GPU time, draw calls, and total download bytes do not rise.

### Hourly check and auto-pause rules

Write five lines in the ledger every hour during active work:

1. Which units or map elements visibly improved? Link before and after. Stop support work unless it unblocks a named improvement this hour.
2. Which lanes have shown no gain for two checks? End or redirect them. After three failed rounds on one unit or readability fix, change the model source, tool, or technique.
3. What is the largest remaining gap, and is most work addressing it?
4. What would we change starting today? Every third check give another model family the ledger and pictures. Record its strongest objection and answer it.
5. Given usage, CI queues, and machine load, should work accelerate, hold, or slow down?

**Auto-pause on plateau (per track independently):** pause a track automatically after **5 consecutive non-winning candidates** or **7 days without a confirmed gain**, waking when new unit art/terrain lands, Loop 1 flags a readability defect, or the maintainer requests a pass.

A healthy run has a recent check, traceable films/quiz results and measurements, unique owners, and a next action or explicit blocker. Send only worthwhile updates, at most once per three hours, with the best before/after pairs, quiz/rubric scores against target, frame times, and next step. On a maintainer stop, plateau pause, or verified finish, pause the timer, record the outcome, release claims, and clean up. Preserve the ledger and evidence for the next run.
