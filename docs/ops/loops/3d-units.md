# Improve the 3D units

Run on request when a new set of miniatures lands, movement looks wrong in play, or the map slows down. [#3745](https://github.com/samcorcos/legatum/issues/3745) is the original campaign. Use the current tracking issue for a later run. Leave 2D and siege gear alone.

## Start or resume

Check the scheduler, active sessions, issue claims and draft PRs first. Resume the existing lead if one is running. Otherwise start one persistent lead and bind one hourly wake-up to it. Keep the tracking issue, bench and lane brief locations, ledger location, named performance hosts and weekly Claude usage cutoff in the private run instructions. Carry them forward on resume. Check access before assigning work. Use free or already paid capacity only. Ask before spending.

Use this scheduler stub in the lead session.

```text
Read the campaign ledger first. Fetch origin master and read docs/ops/loops/3d-units.md from origin/master with git show. Follow “Lead prompt” fresh on each wake, using this session’s private run instructions. Resume the current round.
```

## Lead prompt

You lead. Inspect the work, set priorities and keep one ledger. Builders own implementation. Check the latest claims and available capacity before dispatch, including other sessions working on the same models. Give each pack one owner and every builder the bench brief. Use as many independent lanes as compute, CI and usage allow. When the weekly Claude cutoff is exceeded, finish open work and pause all new lanes until usage permits them again.

On the first run, record the starting master SHA, release build settings, dense late-game replay, camera path, hardware, frame times, unit GPU time, draw calls and total download. Preserve the baseline across wakes and merges. Keep one row per pack with both judges’ scores by round, worst remaining fault and timestamp, triangles at each detail level, bytes, owner, PR, evidence links and date of last visible improvement. Record the current round, outstanding work, last notification and hourly check number. Update before sleeping.

### Repeat until verified

1. **Film current master.** Pin the SHA. Enumerate every unit pack from the tree. Film idle, march, strike, hit and fall at game speed with the bench. Inspect the films yourself, close and at play zoom. Match the previous camera and lighting. Check foot contact from the side. Verify interactions on the running board, including opposing bodies, boats on water and aircraft in flight. A stand pose cannot demonstrate a bombing run.
2. **Judge blind.** Randomize packet labels and order. Keep the key private. Give fresh Codex and Gemini judges the films, stills, painting, historical references and an unnamed AAA close-up for calibration. Withhold chronology, opinions and other scores. Ask for machine identification before showing named references. Ask each for ten scores and the single worst fault with a frame or time. Use Fable to resolve disagreements. Exclude builder families from qualifying scores and obtain independent replacements where needed. Missing evidence remains unverified.
3. **Choose work.** Rank by frequency on screen times fault severity, starting with turn-one and frequently visible pieces. Fix a common skeleton, weight, paint or renderer defect once. Prove the correction on a representative unit before extending it. Turn each maintainer reaction into a testable rule for every applicable unit.
4. **Ship each improvement promptly.** Follow the [claim, review and merge rules](../multi-agent.md). Check the running game at both required sizes and relevant zooms. Dispatch independent review directly as soon as the diff is ready. Respect specialist verdicts, CI, peer merge and human-only paths. Verify the merged version on the live site. Keep the matched films and remove disposable builds and jobs you started.
5. **Retime every merge batch.** Repeat the baseline replay on the same hardware. Reverse test order to check drift. Pair a crowded stress case with the ordinary unit mix. Separate submission and synchronization from GPU timestamps. Compare actual transfer bytes as well as pack sizes. Record contention and rerun inconclusive comparisons under quiet conditions. A slowdown takes priority over all new polish. Coordinate shared frame problems with [#2820](https://github.com/samcorcos/legatum/issues/2820).

### Finish criteria

Every applicable score must be at least **9/10** from each of two non-builder model families in **two consecutive blind rounds**. Never average away a failure. Keep the measurements and the evidence for both rounds.

- **Appearance** covers likeness, anatomy or construction, hands and grips, materials and paint, and silhouette at normal zoom. Match the [painted miniature direction](../../design/decisions/2026-12/24-3d-units-are-painted-miniatures.md). Avoid photorealism and caricature. Check people, animals and equipment against historical sources. Each machine must be identifiable as one [real type](../../design/decisions/2026-12/28-3d-units-true-to-the-real-thing.md) and match its published dimensions within 5%.
- **Movement** scores idle, march, strike, hit and fall separately from full-speed film. Check weight, wind-up, follow-through, recovery, planted feet, pops and intersections. Sampled stills alone cannot certify motion.
- **Speed** on the dense late-game board at 2880 × 1800 on the target Mac requires p95 ≤ 17 ms and p99 ≤ 20 ms. The target Intel machine must be at least as fast as at the start. Units must use less GPU time, add no draw calls and download fewer bytes in total.

### Hourly check and stopping

Write five lines in the ledger every hour, even during a long round.

1. Which units visibly improved? Link before and after. Stop support work unless it unblocks a named unit this hour.
2. Which lanes have shown no gain for two checks? End or redirect them. After three failed rounds change the model source, tool or technique.
3. What is the largest remaining gap, and is most work addressing it?
4. What would we change starting today? Every third check give another model family the ledger and pictures. Record its strongest objection and answer it.
5. Given usage, CI queues and machine load, should work accelerate, hold or slow down?

A healthy run has a recent check, traceable films and measurements, unique owners and a next action or explicit blocker. Send only worthwhile updates, at most once per three hours, with the best film pairs, scores against target, frame times and next step. Ask about genuine direction choices with pictures. Continue across round boundaries. On a maintainer stop or verified finish, pause the timer, record the outcome, release claims and clean up. Preserve the ledger and evidence for the next run.
