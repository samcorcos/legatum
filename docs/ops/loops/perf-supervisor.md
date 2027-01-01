# Loop 6 — Performance (lean checks, real-player telemetry, and GPU ratchet)

Loop 6 keeps Legatum fast to load, smooth to render, and quick between turns. It brings together three linked procedures:
- **Nightly lean check and weekly improvement** (this file, method in [`.claude/agents/legatum-perf-supervisor.md`](../../../.claude/agents/legatum-perf-supervisor.md))
- **Weekly real-player performance report** ([player-perf-report.md](player-perf-report.md))
- **Hardware GPU graphics performance ratchet** ([graphics-perf-ratchet.md](graphics-perf-ratchet.md))

**Goal:** Cut player wait times, dropped frames, and download/compute costs until every target budget is met, then pause active optimization and keep only the cheap scripted regression alarm running.

**Principles covered:** [Principles of Design](../../design/principles-of-design.md) and [Principles of Empire Management](../../design/principles-of-empire-management.md).

For game experiments and replay comparisons use [six players with every AI on Normal](README.md#shared-measurement-and-anti-waste-rules).

## Target budgets and finish line

Active optimization stops when all of the following budgets pass on `origin/master`:
- **Dense 3D late-game board:** `p95 <= 17 ms`, `p99 <= 20 ms` at `2880 × 1800` (warmed 60 s trials on target hardware; see [graphics-perf-ratchet.md](graphics-perf-ratchet.md)).
- **Title screen load:** desktop `p90 <= 5 s`.
- **Game start to first map draw (`firstDrawMs`):** desktop `p90 <= 5 s`.
- **Early-game End Turn (`T1–50`):** `p50 <= 2 s`.
- **Dropped frames:** `p50 < 10%`.
- **Native lobby AI turn:** `p95 <= 1 s`.

**Better graphics may use this room.** A slower frame or a larger download that comes with a visual improvement is not a regression while every limit in Loop 5's [speed limits](3d-units.md#speed-limits) and every budget above, including title screen load and dropped frames, still holds. Record it. Raise an alarm when a limit is broken, or when cost rises with nothing to show for it.

**Measurement and guardrail rules:**
- Use interleaved before/after runs on identical idle-GPU hardware (never run concurrent Loop 5 renders or Loop 7 headless Chromium suites on the same host during timing windows).
- Require gains exceeding ~5% measurement noise, and confirm player-facing wins in `analyse_games.py perf-report --by-build` (`>= 20` games per device group).
- **Guardrails:** identical simulation hashes, pixel diff within same-device repeat noise, no regression on Loop 5's map readability quiz, and never weaken AI search or gameplay to buy speed.
- **Explicit finish line (pause to alarm):** once every budget passes, pause active optimization runs (`Weekly` and `graphics-perf-ratchet.md`) and keep only the cheap nightly regression check (which skips unchanged `origin/master` commits). After 5 consecutive non-winning candidates or 7 days without a confirmed gain, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`). Pause active optimization only when shared rule 5 calls for a pause, waking on a regression alarm or new heavy feature.

**Healthy:** when enabled, the perf ledger's last row is within the last 26 hours (skipping benchmarks cleanly when `origin/master` has not moved), and active weekly/GPU optimization runs only when at least one budget is missed or a regression alarm fires. **Stop:** pause the tasks in Scheduled.

## Stubs (the whole scheduled prompts)

```text
Run Legatum Loop 6 ("Nightly lean check") for samcorcos/legatum. Fetch origin, then read docs/ops/loops/perf-supervisor.md from origin/master and follow its "Nightly" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

```text
Run Legatum Loop 6 ("Weekly lean improvement") for samcorcos/legatum. Fetch origin, then read docs/ops/loops/perf-supervisor.md from origin/master and follow its "Weekly" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Nightly (regression alarm — 2:13 AM US Eastern)

```text
Nightly run of Loop 6 (regression alarm). Follow `.claude/agents/legatum-perf-supervisor.md` "Nightly" and "Real players' games: telemetry" on samcorcos/legatum `master`. Steps:
1. In `/home/user/legatum`, run `git fetch origin master` and `git checkout -q --detach origin/master` (clone fresh if missing).
2. Players' telemetry: run `LEGATUM_GAMES_READ_TOKEN=set-by-proxy LEGATUM_GAMES_URL=https://games.playlegatum.com python3 tools/games/analyse_games.py telemetry --hours 26 --min-turns 30 > <scratchpad file>` (the placeholder is not a secret: the cloud environment's network secret makes the proxy replace the Authorization header, so this session never sees the real key; never print or ask for it). A 404 means the secret is missing: note it in the ledger and skip. Keep records inside the container; surface numbers only. Judge Chrome-family games only (a game with `long_task_ms` 0 everywhere is another browser: do not judge or flag it). Compare builds by the MEDIAN game per stage, never the mean, and compare each game's website build (the engine commit for older records without one) with recent perf fixes before calling an older build a regression.
3. Skip unchanged `master`: if the last row of `/mnt/project-files/perf/ledger.jsonl` already has `head` equal to `origin/master`'s short SHA, skip the benchmarks. Otherwise run `LEGATUM_WASM_NO_OPT=1 LEGATUM_PERF_LEDGER=/mnt/project-files/perf/ledger.jsonl python3 tools/perf/lean_check.py --base <last head, or origin/master if that commit isn't in this repo> --head origin/master` (differing game hashes or digests mean a gameplay change, not a speed change).
4. Flag regressions per the agent file (cloud timing noise is about 5% even best of 3, so confirm any speed flag with an interleaved re-run and time the suspect directly before reporting), and flag any build or turn range clearly worse than the rest. Append a note row to the ledger. Where telemetry cannot explain a real regression, open a small PR adding the missing coarse, non-identifying telemetry. Use only this cloud container. Post to this thread only if something regressed, missed a budget in players' games, or broke, numbered if the maintainer must decide; otherwise end with no reply.
```

## Weekly (active optimization — Sunday 3:41 AM US Eastern, pause when budgets pass)

```text
Weekly run of Loop 6 (active performance improvement). Follow `.claude/agents/legatum-perf-supervisor.md` "Weekly" and "Real players' games: telemetry" on samcorcos/legatum `master` (fetch and detach to `origin/master` first; new work goes on a branch cut from it). Read `/mnt/project-files/perf/ledger.jsonl`, recent `player-perf-report` outputs, and `docs/status/perf-surface.md`.

First check the finish line: if every target budget in `docs/ops/loops/perf-supervisor.md` currently passes and no regression alarm fired, record that budgets are met, do not invent speculative optimization PRs, and pause active weekly optimization until a budget is missed or a regression fires.

When a budget is missed or a clear real-player hotspot exists:
- Pick the single biggest measurable win, reproducing the real-player hotspot from its tape or a matched benchmark before editing code.
- Open at most one or two small behavior-identical PRs (identical simulation hashes, pixel diff within repeat noise, no AI weakening), verify with interleaved before/after runs exceeding ~5% noise, run repository gates (`tools/gates/check.py --checks-only`), and get each commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request) by a different model family first. Never merge your own family's PR.
- After 5 consecutive non-winning candidates or 7 days without a confirmed gain, try five new directions (shared rule 5 in `docs/ops/loops/README.md`). Pause active optimization only when shared rule 5 calls for a pause.
- Clean up scratch files and temporary build output. Post one short plain-English reply with what changed, by how much, budget status, and the next target (numbered if the maintainer must decide).
```
