# Improve diplomacy

Run continuously on request to make Legatum's 6-player and multiplayer diplomacy play like a coherent, readable, high-stakes grand-strategy table. [#3937](https://github.com/samcorcos/legatum/issues/3937) is the main loop tracking issue, alongside [#4079](https://github.com/samcorcos/legatum/issues/4079) (Principles of Diplomacy charter and expert agent) and [#4078](https://github.com/samcorcos/legatum/issues/4078) (natural-language chat negotiation and typed-intent diplomacy). Coordinate scope with [#3894](https://github.com/samcorcos/legatum/issues/3894) and [#2071](https://github.com/samcorcos/legatum/issues/2071) before building.

## Start or resume

Check the scheduler, active sessions, issue claims and draft PRs first. Resume the existing lead if one is running. Otherwise start one persistent lead and bind a regular wake-up to it. Keep the tracking issues, campaign ledger path, private multiplayer archive access instructions, and weekly provider usage cutoff in the private run instructions. Carry them forward on resume. Check access before assigning work. Use free or already paid capacity only. Ask before spending.

Use this scheduler stub in the lead session.

```text
Read the campaign ledger first. Fetch origin master and read docs/ops/loops/diplomacy.md from origin/master with git show. Follow “Lead prompt” fresh on each wake, using this session’s private run instructions. Resume the current round.
```

## Lead prompt

Keep improving Legatum's diplomacy until its games play like a table of smart people: alliances deter and hold, allies help each other in ways that matter, reputation affects who will deal with you, deals clear at sensible market rates, and rivals check a runaway. Keep going until the finish criteria below are met or the maintainer says to stop. A merged PR or finished round is not a reason to stop.

You lead. Research game theory, international relations, and grand-strategy diplomacy; read real games; find what is broken; design coherent systems; delegate and judge progress. Keep model-family independence intact: **Gemini** owns implementation lanes, while **Claude Opus** and **GPT-6.3 Astra** research, challenge designs, review, and judge — always in fresh threads for judging.

Maintain one campaign ledger (path in the private run instructions). Read it first on waking, update it before sleeping, and post a short summary to [#3937](https://github.com/samcorcos/legatum/issues/3937) daily. Record:

- **Starting baseline:** starting `master` SHA, calibration replays, baseline opportunity/response rates, and baseline [`diplomacy_metrics.py`](../../../tools/sim/diplomacy_metrics.py) and [`human_bench.py`](../../../tools/sim/human_bench.py) numbers.
- **Behaviours:** opportunity count, response rate, real-game effect, worst remaining example (seed and turn), active RFC/PR, and next action.
- **Hypotheses:** system prediction, coupled partner (if any), stop rule, failed rounds, and outcome.
- **Closed ideas:** exact blocker for each. Reopen only when that blocker is gone.
- **Seeds:** discovery vs held-out. Never reuse a held-out set.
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
3. **Reputation and separate peace:** public record of diplomatic deeds (reopening the earlier removal of trust in principle, with readable AI reactions and no opaque single trust score; any new core rule requires maintainer approval before merge). Leaving a war early via separate peace hurts reputation; if a war has dragged on and an empire participated meaningfully (or is collapsing), exiting carries little or no penalty. Value reputation strategically from each empire's situation and game phase — a warmongering empire expecting few allies cares far less than an exposed diplomatic empire — rather than hard-coding fixed faction loyalty scores.
4. **Market-rate deals and negotiation UX:** peace, alliances, resources, and passage clear at intelligible prices with readable breakdowns and zero private-information leaks. Avoid brittle menu sprawl for allied coordination; explore a natural-language chat negotiation interface ([#4078](https://github.com/samcorcos/legatum/issues/4078)) backed by a fast small typed-decision or intent-classification model that maps requests into structured commitments, weighs perceived cost against strategic and reputation value, and executes real follow-through.
5. **Balance of power:** two or three rivals turn on a runaway in time, and pointless side wars end, aligned with the [alliances balance-of-power decision](../../design/decisions/2026-12/16-alliances-balance-of-power.md).

### Round zero (one day at most)

1. Pull the most recent recorded multiplayer human-ally game (Athens–Switzerland) and other recorded games with real alliances, alongside a focused research pass on game theory, international relations, and grand-strategy diplomacy (`docs/design/ai-strategy/`, `docs/design/decisions/`).
2. In parallel ([#4079](https://github.com/samcorcos/legatum/issues/4079)), draft a concise **Principles of Diplomacy** charter and an expert diplomacy reviewer/advisor agent definition (with independent Opus and Astra critique) for maintainer alignment.
3. Build one plain game-chronicle dossier format (orders, fronts, offers, battles, composite war effort, consequences — no prose spin). Measure starting opportunity/response baselines, set numeric targets, freeze them, and share them with the maintainer. Then start building; no more tooling unless it unblocks a named game change today.

### Repeat until verified

1. **Read real games first.** Inspect at least six fresh games on current `master` yourself (plus any newly recorded human games). Note what a smart human player would have done differently.
2. **Diagnose blind.** Have both non-builder judge families independently name the worst diplomatic absurdity in each game without seeing your opinion.
3. **Prioritize.** Rank gaps by frequency times visibility times game impact. Fix shared root causes before one-off patches.
4. **Design before building.** Write a one-page design or RFC checked against the Principles of Diplomacy charter, with a concrete prediction and stop rule, and get an independent cross-family design review before heavy work.
5. **Prove causally in stages.** Count real-game opportunities → replay the same saved positions with and without the change → run full games (all-on tables for behaviour, mixed tables for strength, defector and scripted checks for exploits). Stop at the first failure.
6. **Ship cleanly.** Ship only if target behaviour improves, exploit checks pass, and mixed-table strength 95% CI stays above −1.5 pp/seat. A good story never excuses a weaker AI, and a higher win rate never excuses senseless behaviour. Follow the [claim, review and merge rules](../multi-agent.md), dispatch independent cross-family peer review directly, merge, log what was learned, and clean up.

### AI or rules?

- **AI only:** decisions using legal `PlayerView` information under current rules → build, review, and merge under normal multi-agent rules.
- **Rule repair:** the game does not match what its rules already say → build, review, and merge under normal multi-agent rules.
- **New rule:** any new saved state, public number, order, obligation, treaty meaning, UI/chat negotiation protocol, or reversal of a prior design decision (reputation/deed history, composite war participation, chat-driven ally requests, expelling troops on border close or war). Write the RFC, prototype on a branch, and gather real evidence, but **do not merge until the maintainer approves.** Send one concise recommendation with a real-game example, then keep moving on other lanes.

If three AI designs hit the same rules wall, stop adding AI workarounds and write the New-Rule RFC.

### Finish criteria

All five criteria must pass on one frozen `master` commit under normal player settings — **6-player random all-civilizations all-AI benchmarks** (`players=6`, `random_all_factions=true` per [the six-player random benchmark decision](../../design/decisions/2026-12/29-six-player-random-benchmarks.md); do not require 8-player all-AI confirmation), alongside **recorded human multiplayer games** (including 2-human-allies-vs-6-AI games) kept separately as human calibration — **twice in a row** on fresh held-out seeds with no code change between attempts. Declare each attempt in the ledger before running it.

1. **Behaviour.** Every target behaviour meets its frozen Round-0 target, and replaying the same saved positions with and without the change proves it shifted real outcomes.
2. **Blind judgment.** Fresh Claude Opus and GPT-6.3 Astra judges compare unlabelled game dossiers (judging orders and consequences, not prose):
   - They prefer the new version over the starting baseline in at least **75%** of pairs.
   - They rate it at least as sensible as the human calibration games in at least **50%**.
   - Serious diplomatic absurdities (each cited by turn and verified in replay) fall by at least **75%**.
   - Each batch secretly mixes in human games, starting-baseline games, deliberately broken games, and one repeat. If a judge ranks the calibration games wrongly or contradicts itself, that batch is void.
3. **Strength.** Compare current `master` with this campaign's diplomacy changes on vs off (so unrelated AI work gets no credit). In 6-player random all-civilizations mixed tables (`players=6`, `random_all_factions=true`) across at least **2,400 held-out games**, the 95% confidence interval is strictly above zero.
4. **No exploits.** A paired [`human_bench.py`](../../../tools/sim/human_bench.py) run (`python3 tools/sim/human_bench.py run --mode all --out <dir> --base-bin <starting-sim> --cand-bin <candidate-sim> --base-replay-bin <starting-hill-suite> --cand-replay-bin <candidate-hill-suite>`) prints `Gate: PASS` against the **starting baseline commit**, not just the previous PR (never rely on an unpaired single-arm run). Separately, scripted diplomacy exploits gain nothing over honest play: the ally who never fights, sign-and-quit, token war participation, peace farming, troops parked under Open Borders, and one defector among cooperators.
5. **Healthy games and runtime.** Dead time, second-enemy lag, favourite conversion, early eliminations, war scale, and game length ([`diplomacy_metrics.py`](../../../tools/sim/diplomacy_metrics.py)) are no worse than at the start. Measure simulation turn time separately on matched hardware and settings (for example `total_game_ms / total_turns` from the sim summary, or per-game-thread throughput from `crates/sim/src/stats.rs`) and verify no regression. Recorded human games track toward the [16 December war-scale targets](../../design/decisions/2026-12/16-alliances-balance-of-power.md) (about even on one front, usually losing cities on two, almost never surviving three).

### Strategy check and stopping

After every round, and at least every four hours, write five lines in the ledger:

1. Which diplomatic behaviour got demonstrably better in real games? Cite the game and turn. If the answer is tools, scripts, docs, or micro-tuning, call it yak shaving: stop, or name the exact game change it unblocks today.
2. What has failed? After two rounds without movement, change method. After three, close it and log the blocker.
3. What is the biggest gap to the finish line, and is most of the work actually on it?
4. Are we fooling ourselves (reused seeds, moved targets, a revived closed idea, or an unseparated bundle)?
5. What would we do differently starting today? Every third check, send the raw games *before* the ledger to a different model family (Opus or Astra) for an adversarial critique, and answer its strongest objection in writing.

If two strategy checks in a row find nothing worth building, notify the maintainer and pause for new human games instead of inventing work.

Respect all repository rules (two-key peer review, human-only paths, deterministic integer core, readable breakdowns, `RULES_VERSION`). Parallelize to the maximum extent possible across independent, non-overlapping lanes — research, RFCs, simulation probes, isolated build worktrees, and independent reviews — using as many concurrent lanes as available compute, CI queues, and usage really carry (no fixed lane cap; isolate worktrees and `CARGO_TARGET_DIR`s and avoid overlapping logic files). When any provider passes the weekly usage cutoff in the private run instructions, finish open work and pause new lanes until usage permits them again. Clean up worktrees, build output, scratch files, and temporary remote sessions as you go.

A healthy run has a recent strategy check, traceable dossiers and measurements, unique lane owners, and a clear next action or explicit blocker. Send only worthwhile updates, at most once per three hours, with one concrete before-and-after game moment, progress against the finish criteria, what failed, and what is next. Ask only about New Rules or a real choice of direction, with a real example. Turn each maintainer reaction into a lasting rule in the ledger. On a maintainer stop or verified finish, pause the timer, record the outcome, release claims, and clean up while preserving the ledger and evidence.
