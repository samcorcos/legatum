# Improvement loops

This folder holds the prompts of Legatum's recurring agent loops: one file per loop, with its goal, measurement bar, stop rule, scheduler stub, and how to tell it is healthy or stop it.

There is no live schedule or status registry here. Each scheduler is the only record of what is currently enabled, on what schedule, and when it last ran:

- **Claude:** claude.ai → Scheduled (cloud scheduled tasks).
- **ChatGPT / Codex:** Scheduled tasks in ChatGPT/Codex; Codex jobs on the maintainer's Mac are launchd jobs under `~/Library/LaunchAgents/`.
- **Gemini:** Antigravity Automations, or a Remote Agent `/schedule`.
- **T3 Code:** scheduled tasks on the maintainer's machine.
- **GitHub workflows:** each file's `on:` block in `.github/workflows/`, and live runs on the [Actions tab](https://github.com/samcorcos/legatum/actions).

Public-repo hygiene: no account ids, machine names, secrets, local user paths, or budget amounts in these files.

## The seven improvement loops

Legatum uses **one shared diagnostic feeder** (Loop 1) and **six focused hill-climbing loops** (Loops 2–7) mapped to the [Principles charters](../../design/design-doc.md#principles-charters). Each loop has a concrete goal, a falsifiable measurement of progress, guardrails, and a [rule for when to change direction and when to pause](#shared-measurement-and-anti-waste-rules).

| Loop | Prompt file | Role & plain-English goal | Principles covered | Primary measure of progress |
| --- | --- | --- | --- | --- |
| **1. Human gameplay & playtesting** | [game-analysis.md](game-analysis.md) (with [playtest.md](playtest.md), [playtest-setup.md](playtest-setup.md)) | “Run the human gameplay loop” starts [continuous desktop play and fixes](playtest.md#running-the-human-gameplay-loop). Find player friction and AI failures, then work with Loops 2–7 to fix them and verify the results in play. Uploaded games have a separate daily pass. | All gameplay & [Design](../../design/principles-of-design.md) charters | Cohort confirmed defects per 100 eligible games; late-game human inputs per turn and total active seconds (`analyse_games.py workload`); verified fixes and new `held_out` games. |
| **2. AI strength & faction balance** | [normal-ai-ratchet.md](normal-ai-ratchet.md) | Make the AI beat its previous version (starting with the weakest factions) and beat humans more often, while closing the best/worst faction win-rate gap toward `1.5×`. | [Factions](../../design/principles-of-factions.md), [Warfare](../../design/principles-of-warfare.md), [Economy](../../design/principles-of-economy.md), [Victory](../../design/principles-of-victory.md), AI Empires (#4110) | Shared changes: mixed-table half-roster swap 95% CI strictly `> 0`. Single-faction changes: paired 6-player random census exact McNemar `p < 0.05` and CI `> 0`. |
| **3. Diplomacy** | [diplomacy.md](diplomacy.md) | Make coalitions form in time, allies actually fight on second fronts, deals clear cleanly, and 2–3 front wars remain dangerous. | [Diplomacy](../../design/principles-of-diplomacy.md), [Warfare](../../design/principles-of-warfare.md), AI Empires (#4110), The Map (#4115) | Paired `diplomacy_metrics.py` runs (`>= 50` games) + separately scored replay opportunity/composite war response counts + round-end blind cross-model game-dossier preference (`>= 75%`) and `75%` fewer verified absurdities, with cumulative strength non-regression (`95% CI > -1.5 pp/seat`). |
| **4. Game rules, economy & victory** | [game-rules.md](game-rules.md) | Reduce dead turns after the winner is decided, cut stalled missions and repetitive chores, and keep multiple strategies and factions viable. | [Victory](../../design/principles-of-victory.md), [Economy](../../design/principles-of-economy.md), [Warfare](../../design/principles-of-warfare.md), [Empire Management](../../design/principles-of-empire-management.md), [Factions](../../design/principles-of-factions.md), The Map (#4115) | One target per campaign: `>= 10%` relative gain (95% CI excluding zero) on `>= 2,048` paired 6-player random games (`+ 2,000` held-out for faction ratio) for dead turns, stalled chapters, or faction spread; paired desktop playtests or human cohorts (`>= 30` games / `500` turns) for human workload. |
| **5. 3D art, map quality & readability** | [3d-units.md](3d-units.md) | Make units, terrain, ownership, and damage easier to identify at normal play zoom while raising the quality of the whole 3D map: units, cities, land, water and light. | [Design](../../design/principles-of-design.md), The Map (#4115) | Track 5A (3D units): blind before/after preference across two non-builder model families plus 9/10 fault rubric. Track 5B (map readability): fixed 100-question blind board quiz at `1000×600` & `1440×900` (`≥ 95%` accuracy, `0` ownership errors). Track 5C (map quality): 12 fixed views, at play zoom and close up, scored blind against Civilization VII's finish (`≥ 8/10` from two families). Added cost is allowed inside the [speed limits](3d-units.md#speed-limits). |
| **6. Performance** | [perf-supervisor.md](perf-supervisor.md) (with [player-perf-report.md](player-perf-report.md), [graphics-perf-ratchet.md](graphics-perf-ratchet.md)) | Cut player load times, turn waits, frame drops, and download/compute costs until every budget is met, then keep only the regression alarm running. | [Design](../../design/principles-of-design.md), [Empire Management](../../design/principles-of-empire-management.md) | Interleaved before/after hardware timings on idle GPUs exceeding ~5% noise and real-player `perf-report --by-build` (`>= 20` games/device group) meeting every budget (dense 3D p95 `<= 17 ms` / p99 `<= 20 ms`, title screen p90 `<= 5 s`, game start to first map draw p90 `<= 5 s`, early-turn p50 `<= 2 s`, dropped frames `< 10%`, native AI p95 `<= 1 s`). |
| **7. Oldest-first UI audit & polish** | [ui-audit.md](ui-audit.md) | Audit every player-facing UI surface oldest-first against [Principles of Design](../../design/principles-of-design.md), removing clutter, moving popups on demand, and modernizing dated controls. | [Design](../../design/principles-of-design.md), [Empire Management](../../design/principles-of-empire-management.md) | Per-surface ledger audit (Delete → On-demand → Merge → Keep → Redesign), live `1000×600` & `1440×900` before/after screenshots, `legatum-ui-reviewer: PASS`, and `≥ 5/6` blind preference across two non-builder families for redesigns. |

Operational and growth jobs stay separate from the seven product-improvement loops: [constraints.md](constraints.md) (hourly: finds and fixes what slows development down), [codex-moderation.md](codex-moderation.md), [feedback-triage.md](feedback-triage.md), [daily-lessons.md](daily-lessons.md) (daily: turns the day's merges and corrections into better principles and rules, and finds what they left out of date), [mac-housekeeping.md](mac-housekeeping.md), [commitments-check.md](commitments-check.md), [growth-daily.md](growth-daily.md), and [growth-weekly.md](growth-weekly.md). Retired prompts ([codex-supervisor.md](codex-supervisor.md) and [claude-playtest.md](claude-playtest.md)) stay only for archive or redirect compatibility.

## Shared measurement and anti-waste rules

**Use six players in total and set every AI to Normal.** This applies to every improvement loop until the maintainer changes it, from discovery and playtests through saved-position experiments and confirmation. Count humans among the six. Check the setup before starting or resuming a game. Keep results from other setups out of the comparison. Required regression checks such as `human_bench.py`, `compare_games.py` and `lean_check.py` keep their fixed setups.

For AI benchmarks use `players=6`, `random_all_factions=true` and `difficulty=hard` in Actions. The current simulator uses `--players 6 --random-all-factions --difficulty normal`. Saves and tapes store Normal as `Hard`. See the [January 1 decision](../../design/decisions/2027-01/01-six-player-normal-loops.md).

Every improvement loop follows these rules:

1. **Pre-register before running.** Record baseline commit SHA, candidate commit SHA, hypothesis, primary metric, minimum worthwhile gain, sample size, regression checks, and stop rule before running the confirmation test.
2. **Cheap ceiling check first.** Before building a complex change, check how often the problem occurs in real games or saves. Drop ideas that are too rare to matter or smaller than ~5% measurement noise.
3. **One look at held-out evidence per candidate.** Keep discovery data separate from confirmation data. Never tune on `held_out` games, seeds, or checkpoints, and never peek repeatedly at a confirmation set until it turns green.
4. **Never count activity as progress.** PR count, report count, experiments tried, and hours worked are not improvement. Inconclusive results count as unverified.
5. **Try five new directions before stopping.** After **5 consecutive non-winning candidates** or **7 days without a confirmed gain**, stop the current approach, but keep the loop running on its own:
   - **Step back.** Read the failures together and write down why each one failed.
   - **Choose five new directions.** Each is a different idea about what causes the problem or how to solve it. A new number, name or threshold for an idea that failed is not a new direction. Look outside the current method: other games, real history, a different part of the system, or a different tool. Ask an agent from another model family for ideas, and have it confirm that each one is new.
   - **Try all five.** Rules 1 to 4 still apply. An idea that fails the cheap ceiling check is replaced and does not count as one of the five.
   - **A confirmed gain ends the step back.** Return to normal work and start both counts again.
   - **Pause only when all five have failed,** or when you and the other family cannot find another new direction worth testing. Tell the maintainer what was tried, why each direction failed, and what would make the loop worth restarting. The 7-day limit does not cut the five short.

   A loop that reaches its finish line (like Loop 6's budgets) still pauses at once. After a pause, resume only on a concrete wake event: a merged rules batch, a new human win or Loop 1 feeder ticket, a regression alarm, or an explicit maintainer request.

## Intelligent parallelization across and within loops

Maximize parallel work across independent loops and lanes without corrupting measurements or causing merge conflicts. Use isolated git worktrees, separate `CARGO_TARGET_DIR` directories, file-level claims, and one integrator per loop.

Legend: **P** = run freely in parallel · **C** = coordinate shared boundary · **B** = batch or serialize around the conflict.

| Loop pair | Mode | Coordination rule |
| --- | :---: | --- |
| **Loops 1 + 2 + 5 + 7** | **P** | Run these loops concurrently when capacity allows (isolated worktrees; coordinate GPU windows if Loop 6 is timing). |
| **Loops 2 & 3** | **C** | Share `crates/ai/`. Claim individual files (diplomacy PRs often touch `crates/ai/src/search/win_plan.rs`). |
| **Loop 4 with Loops 2 or 3** | **B** | Prototype and test Loop 4 rules changes in parallel, then merge rules in **batches** (`RULES_VERSION` bump once per batch). Pause new Loop 2/3 confirmation baselines while a rules batch is landing, then re-baseline once on the merged batch. |
| **Loop 6 with Loops 5 or 7** | **C** | Loop 6 needs exclusive **idle-GPU timing windows** on the measurement host. Do not run concurrent 3D renders (Loop 5) or headless Chromium screenshot suites (Loop 7) during a hardware timing run. |
| **Within Loop 7** | **C** | Audit and fix disjoint UI surfaces in parallel (one ledger file per surface under `docs/status/ui-audit/` prevents ledger conflicts). Serialize edits to shared hubs (`app/src/ui/CityPanel.tsx`, `app/src/store.ts`, shared CSS). |
| **Within Loop 2 or 5** | **P** | Run multiple disjoint factions (Loop 2) or disjoint 3D unit packs (Loop 5) concurrently with separate worktrees, target dirs, and owners. |

## Answering "What loops can I run right now?"

When the maintainer asks *"I have a lot of tokens available, what loops can I run?"* (or similar), **do not guess from memory**. Inspect live repository state first, then answer in plain English with concrete outcomes and a recommended parallel batch:

1. **Check live state (run in parallel):**
   - Open PRs and active `lane:*` / `claimed:*` labels (`gh pr list --state open`, and claimed issues with the files their ownership comments name, checking especially whether a `lane:core` rules batch is currently landing).
   - Recent `origin/master` commits (`git log -n 20 --oneline origin/master`) to see what just changed in rules, AI, UI, art, or perf.
   - Open high-priority issues and seed tickets (e.g. `Normal AI`, `Performance`, `lane:ui`, `needs-design-review`, and Loop 1 feeder tickets).
   - Current ledgers and status docs: [`docs/status/state-of-the-ai.md`](../../status/state-of-the-ai.md), [`docs/status/faction-ratchet-ledger.md`](../../status/faction-ratchet-ledger.md), [`docs/status/perf-surface.md`](../../status/perf-surface.md), and any `docs/status/ui-audit/` entries.
   - Host load and active GPU/CI contention (`~/.local/bin/legatum-run status` if local, plus recent GitHub Actions runs).
2. **Tell the maintainer clearly:**
   - **What each of the 7 loops produces** in one plain sentence (outcome, not mechanics).
   - **Which loops are highest value right now** based on what is actually stale, newly shipped, or bottlenecked in the codebase.
   - **Which loops to hold or sequence** right now (for example, holding heavy Loop 2/3 AI confirmation runs while a `lane:core` rules batch is mid-merge, or separating Loop 6 GPU timings from Loop 5 renders).
   - **A concrete parallel batch** ready to launch immediately on approval.

## Keeping a long task moving

The lead of a long task with many parts ("keep working until...", "handle all the tickets") sets one hourly timer in its own thread and follows [check-in.md](check-in.md) on each run (maintainer, 2026-12-30). So does the lead of a running loop whose file says nothing about how it wakes up. A loop file with its own stub, schedule, reporting limit or pause rule wins, and an existing timer is reused.

## Prompt and scheduler rules

1. **Prompts live here; schedulers hold only a stub.** A loop's prompt is a file in this folder. Its scheduler holds only a short stub that fetches `origin/master` and follows that file, read fresh on every run. So a change merged here reaches every runner of that loop, in every agent family, on its next run, with no one editing a scheduler. Each file shows its stub. A prompt that exists only in a scheduler is drift: move it here and replace it with the stub.
2. **Improve a loop by pull request.** When a run learns something every runner of its loop should do differently, it proposes a small pull request to the loop's file (normal gates and cross-family review). It never edits its own stub or another family's scheduler to carry the change.
3. **Check the scheduler before creating a loop,** so you never create a duplicate.
4. **Stop means stop.** When the maintainer says stop, pause the loop in its scheduler. Claude scheduled tasks are paused, never deleted: deleting one deletes the history of every run.
5. **A loop with nothing left to do is paused,** not left running.

## Changing a loop

1. Edit its prompt file here in a pull request (the normal gates and reviews apply). Once merged, every runner picks it up on its next run.
2. Touch a scheduler only to change the stub, the schedule or the enabled state. Claude tasks are edited in place (never deleted). Stubs for jobs on the maintainer's Mac and in other families' schedulers are set by the maintainer or that family.
3. Loops whose runner cannot read the repository at run time (the Codex moderation judge, which reads files on the Mac) keep a copy here; change the copy here first, then on the Mac.

## Retired review heartbeats

Scheduled review sweeps and hourly agent heartbeats (including the former `claude-heartbeat.md` loop) are retired (2026-12-27). Peer reviews, code reviews, and design reviews are dispatched directly to an independent model family in T3 Code via `delegate_task` as soon as a commit or RFC is ready, before a new PR opens; see [multi-agent.md](../multi-agent.md). The one exception is the nightly [player feedback triage](feedback-triage.md) (maintainer, 2026-12-28). The hourly [check-in](check-in.md) is different: it moves a thread's own task forward and does not look for other agents' work to review.
