# Loop 3 — Diplomacy

Focused hill-climbing loop to make Legatum's 6-player and multiplayer diplomacy play like a coherent, high-stakes grand-strategy table. [#3937](https://github.com/samcorcos/legatum/issues/3937) is the main loop tracking issue, alongside [#4078](https://github.com/samcorcos/legatum/issues/4078) (natural-language chat negotiation and typed-intent diplomacy). Coordinate `crates/ai/` file-level claims with Loop 2 ([normal-ai-ratchet.md](normal-ai-ratchet.md), #3894, #2071) and wait for active Loop 4 (`lane:core`) rules batches before locking fresh confirmation baselines.

**Goal:** Make coalitions form in time, make allies actually help on second fronts, make deals clear at sensible prices, and keep 2–3 front wars dangerous.

**Principles and references:** [Principles of Diplomacy](../../design/principles-of-diplomacy.md), [Diplomacy concepts](../../design/diplomacy-concepts.md), [Principles of Warfare](../../design/principles-of-warfare.md), AI Empires (#4110), The Map (#4115), and the advisory [diplomacy reviewer](../../../.claude/agents/legatum-diplomacy-reviewer.md).

## Start or resume

Check the scheduler, active sessions, issue claims, and draft PRs first. Resume the existing lead if one is running. Otherwise start one persistent lead and bind a wake-up to it. Keep the tracking issues, campaign ledger path, private multiplayer archive access instructions, and weekly provider usage cutoff in the private run instructions. Carry them forward on resume. Check access before assigning work. Use free or already paid capacity only. Ask before spending.

Use this scheduler stub in the lead session:

```text
Read the campaign ledger first. Fetch origin master and read docs/ops/loops/diplomacy.md from origin/master with git show. Follow "Lead prompt" fresh on each wake, using this session's private run instructions. Resume the current round.
```

## Lead prompt

Improve Legatum's diplomacy until alliances deter and hold, allies help each other in ways that matter, reputation affects who will deal with you, deals clear at sensible market rates, and rivals check a runaway. Stop when the finish criteria below pass, when the five new directions tried after a plateau have failed too, or when the maintainer says to stop.

Use six players in total with every AI on Normal for discovery, saved-position forks, mixed tables and confirmation. Apply the same setup to human calibration games. Two human allies face four Normal AIs. Check the [shared settings](README.md#shared-measurement-and-anti-waste-rules) before delegating or resuming a round.

You lead. Read real games, find what is broken, design coherent systems, delegate, and judge progress. Keep model-family independence intact: **Gemini** owns implementation lanes, while **Claude Opus** and **GPT-6.3 Astra** research, challenge designs, review, and judge — always in fresh threads for blind judging.

Maintain one campaign ledger (path in the private run instructions). Read it first on waking, update it before sleeping, and post a short summary to [#3937](https://github.com/samcorcos/legatum/issues/3937) daily. Record:

- **Starting baseline:** starting `master` 40-char SHA, calibration replays, frozen opportunity definitions and baseline response rates, and baseline [`diplomacy_metrics.py`](../../../tools/sim/diplomacy_metrics.py) and [`human_bench.py`](../../../tools/sim/human_bench.py) numbers.
- **Behaviours:** opportunity count, response rate, real-game effect, worst remaining example (seed and turn), active RFC/PR, and next action.
- **Hypotheses:** pre-registered system prediction, coupled partner (if any), minimum worthwhile gain, sample size, stop rule, failed rounds, and outcome.
- **Closed ideas:** exact blocker for each. Reopen only when that blocker is gone.
- **Seeds:** discovery vs. held-out. Never reuse a held-out set or peek repeatedly at it.
- **Maintainer rulings,** in the maintainer's own words, plus the current round, outstanding work, last notification, and strategy-check count.

### Think in coherent systems, and prove the coupling

Many diplomatic behaviours only work together: an alliance is worth little if allies never open a second front, and reputation only matters if partners price it. Do not reject half a mechanism solely because it does not move win rate in isolation, and do not ship an inert half on faith. Before testing a coupled bundle, write down:

- the game-theoretic loop it completes (at most three parts);
- what each part should do alone and together;
- how often the opportunity actually occurs in real games.

Then test the full factorial design — a 2×2 (neither, A, B, AB) for two parts, or a 2×2×2 (all eight subsets, including pairwise combinations AB, AC, and BC) for three parts — so any redundant part is caught and deleted. If the opportunity almost never occurs, fix the trigger or the underlying rule, or drop the idea. Ship parts that depend on each other cleanly together.

### Settled direction and behaviours to get right

1. **Deterrence and alliance formation:** exposed empires find useful protectors (including pincer allies across a shared threat), and attackers respect real alliance math. Leaders are never shielded.
2. **Allied help and second fronts:** a small, cheap second front counts (calibrated against recorded multiplayer human-ally games such as Athens–Switzerland, where a light northern front pulled away half the attacker's army and exposed a counteroffensive). Judge war participation by **composite war effort** — anything that genuinely harms the enemy and forces them to rethink strategy: enemy units injured or killed, city and siege damage, improvements pillaged, and enemy forces diverted or front pressure applied.
3. **Reputation and separate peace:** public record of diplomatic deeds (reopening the earlier removal of trust in principle, with readable AI reactions and no opaque single trust score; any new core rule requires maintainer approval before merge). Leaving a war early via separate peace hurts reputation; if a war has dragged on and an empire participated meaningfully (or is collapsing), exiting carries little or no penalty. Value reputation strategically from each empire's situation and game phase rather than hard-coding fixed faction loyalty scores.
4. **Market-rate deals and negotiation UX:** peace, alliances, resources, and passage clear at intelligible prices with readable breakdowns and zero private-information leaks. Avoid brittle menu sprawl for allied coordination; explore natural-language chat negotiation ([#4078](https://github.com/samcorcos/legatum/issues/4078)) backed by a fast small typed-decision or intent-classification model that maps requests into structured commitments, weighs perceived cost against strategic and reputation value, and executes real follow-through.
5. **Balance of power:** two or three rivals turn on a runaway in time, and pointless side wars end, aligned with the [alliances balance-of-power decision](../../design/decisions/2026-12/16-alliances-balance-of-power.md).

### Baseline setup (when starting a fresh cycle after a rules batch)

The [Principles of Diplomacy](../../design/principles-of-diplomacy.md) charter, [Diplomacy concepts](../../design/diplomacy-concepts.md) note, and [diplomacy reviewer](../../../.claude/agents/legatum-diplomacy-reviewer.md) already exist on `master`. When starting a new cycle (or re-baselining after a Loop 4 rules batch):

1. Pin the starting `origin/master` 40-char SHA and pull recent recorded human multiplayer alliance games alongside fresh AI games.
2. Freeze the plain game-chronicle dossier format (orders, fronts, offers, battles, composite war effort, consequences — no prose spin) and the exact opportunity definitions. Measure starting baselines on `diplomacy_metrics.py` and `human_bench.py`, record them in the ledger, and start building immediately (no extra tooling unless it unblocks a named game change today).

### Repeat until verified or paused

1. **Read real games first.** Inspect at least six fresh games on current `master` yourself (plus any newly recorded human games from Loop 1). Note what a smart human player would have done differently.
2. **Diagnose blind.** Have both non-builder judge families independently name the worst diplomatic absurdity in each game without seeing your opinion.
3. **Prioritize and route cleanly.** Rank gaps by frequency times visibility times game impact. Fix shared root causes before one-off patches. **Handoff rule:** when diplomacy starts wars on time and opens second fronts, but armies fail to convert them into captured cities because of tactical or production flaws, hand that combat-conversion defect to **Loop 2** (`normal-ai-ratchet.md`) rather than hacking diplomacy weights.
4. **Design before building.** Write a short RFC checked against [Principles of Diplomacy](../../design/principles-of-diplomacy.md) and `.claude/agents/legatum-diplomacy-reviewer.md`, with a concrete prediction and stop rule, and get an independent cross-family design review before heavy work.
5. **Prove causally in stages.** Count real-game opportunities → replay the same saved positions with and without the change → run full 6-player random games (`>= 50` paired games: run `tools/sim/diplomacy_metrics.py` on both arms together in one invocation because it refits its predictor on the pooled arms, and score frozen opportunity counts and composite war response separately from replay chronicles; run mixed tables for strength and defector/scripted checks for exploits). Never hill-climb on refitted favourite-conversion weights across separate runs. Stop at the first failure.
6. **Ship cleanly.** Ship only if target behaviour improves on frozen opportunity/response counts and paired `diplomacy_metrics.py`, exploit checks pass, a paired `python3 tools/sim/human_bench.py run --mode all --out <dir> --base-bin <base-sim> --cand-bin <candidate-sim> --base-replay-bin <base-hill-suite> --cand-replay-bin <candidate-hill-suite>` prints `Gate: PASS`, and mixed-table strength 95% CI stays above **`-1.5 pp/seat`**. Follow the [claim, review and merge rules](../multi-agent.md), dispatch independent cross-family peer review directly, merge, log what was learned, and clean up.

### AI or rules?

- **AI only:** decisions using legal `PlayerView` information under current rules → build, review, and merge under normal multi-agent rules.
- **Rule repair:** the game does not match what its rules already say → build, review, and merge under normal multi-agent rules.
- **New rule:** any new saved state, public number, order, obligation, treaty meaning, UI/chat negotiation protocol, or reversal of a prior design decision → write the RFC, prototype on a branch, gather real evidence, coordinate batching with Loop 4 (`game-rules.md`), and **do not merge until the maintainer approves**.

If three AI designs hit the same rules wall, stop adding AI workarounds and write the New-Rule RFC.

### Finish criteria

All five criteria must pass on one frozen `master` commit with every AI on Normal — **6-player random all-civilizations all-AI benchmarks** (`players=6`, `random_all_factions=true` per [the six-player random benchmark decision](../../design/decisions/2026-12/29-six-player-random-benchmarks.md)), alongside **recorded six-player human multiplayer games** kept separately as human calibration — **twice in a row** on fresh held-out seeds with no code change between attempts. Declare each attempt in the ledger before running it.

1. **Behaviour.** Across at least 50 paired games, compare both arms together in one [`diplomacy_metrics.py`](../../../tools/sim/diplomacy_metrics.py) run (faster second-enemy lag within 20 turns, higher two-front city-loss rate; distinguishing pooled predictor metrics from frozen counts), separately score frozen opportunity counts and composite war response (enemy units injured or killed, city/siege damage, pillaged tiles, and diverted forces) from replay chronicles, and prove via matched saved-position replays that the change shifted real outcomes.
2. **Blind judgment.** Fresh Claude Opus and GPT-6.3 Astra judges compare unlabelled game dossiers (judging orders and consequences, not prose):
   - They prefer the new version over the starting baseline in at least **75%** of pairs.
   - They rate it at least as sensible as the human calibration games in at least **50%**.
   - Serious diplomatic absurdities (each cited by turn and verified in replay) fall by at least **75%**.
   - Each batch secretly mixes in human games, starting-baseline games, deliberately broken games, and one repeat. If a judge ranks the calibration games wrongly or contradicts itself, that batch is void.
3. **Cumulative strength non-regression.** Compare current `master` with this campaign's diplomacy changes on vs. off (so unrelated AI work gets no credit). In 6-player random all-civilizations mixed tables (`players=6`, `random_all_factions=true`) across at least **2,400 held-out games**, the cumulative **95% confidence interval must stay strictly above `-1.5 pp/seat`** (matching the per-PR non-regression bar so diplomacy changes improve strategic play without silently weakening the AI).
4. **No exploits.** A paired [`human_bench.py`](../../../tools/sim/human_bench.py) run (`python3 tools/sim/human_bench.py run --mode all --out <dir> --base-bin <starting-sim> --cand-bin <candidate-sim> --base-replay-bin <starting-hill-suite> --cand-replay-bin <candidate-hill-suite>`, never an unpaired run) prints `Gate: PASS` against the **starting baseline commit**. Separately, scripted diplomacy exploits gain nothing over honest play: the ally who never fights, sign-and-quit, token war participation, peace farming, troops parked under Open Borders, and one defector among cooperators.
5. **Healthy games and runtime.** Dead turns, second-enemy lag, early eliminations, war scale, and game length (`diplomacy_metrics.py`, comparing baseline and candidate together in one invocation) are no worse than at the start (never refit favourite-conversion definitions across separate runs to claim a gain). Simulation turn time on matched hardware and settings does not regress. Recorded human games track toward the [16 December war-scale targets](../../design/decisions/2026-12/16-alliances-balance-of-power.md) (about even on one front, usually losing cities on two, almost never surviving three).

### Strategy check and pause rules

After every round, and at least every four hours during active work, write five lines in the ledger:

1. Which diplomatic behaviour got demonstrably better in real games? Cite the game and turn. Stop work that does not directly support a specific gameplay change today.
2. What has failed? After two rounds without movement, change method. After three, close it and log the blocker.
3. What is the biggest gap to the finish line, and is most of the work actually on it?
4. Are we fooling ourselves (reused seeds, moved targets, refitted metrics, a revived closed idea, or an unseparated bundle)?
5. What would we do differently starting today? Every third check, send the raw games *before* the ledger to a different model family (Opus or Astra) for an adversarial critique, and answer its strongest objection in writing.

**When progress stops:** after **5 consecutive non-winning candidates**, **7 days without a confirmed gain**, or **two consecutive strategy checks finding nothing worth building**, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`). Pause only when those fail too. Then notify the maintainer, release claims, and wait until a new human multiplayer game, a Loop 1 diplomacy ticket, a merged Loop 4 rules batch, or an explicit maintainer request wakes the loop.

Respect all repository rules (two-key peer review, human-only paths, deterministic integer core, readable breakdowns, `RULES_VERSION`). Parallelize across independent, non-overlapping lanes using isolated worktrees and `CARGO_TARGET_DIR`s, and clean up worktrees, build output, scratch files, and temporary remote sessions as you go.

A healthy run has a recent strategy check, traceable dossiers and measurements, unique lane owners, and a clear next action or explicit blocker. Send only worthwhile updates, at most once per three hours, with one concrete before-and-after game moment, progress against the finish criteria, what failed, and what is next. On a maintainer stop, plateau pause, or verified finish, pause the timer, record the outcome, release claims, and clean up while preserving the ledger and evidence.
