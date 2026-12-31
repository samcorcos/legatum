# Human gate: recorded games, checkpoints and the Proxy

`tools/sim/human_bench.py` is the merge gate for Hard AI changes. It measures Hard against human play, not only AI against AI, from files in this repository. A Hard default change (a gene default, a faction branch, a shipped behaviour) merges only with a paired run that prints `Gate: PASS`, posted on the pull request with the candidate's head SHA. There are no exceptions. Pair it with hosted `ai-bench.yml` censuses for win rates across factions.

## Parts

1. **Recorded human games** (`tools/sim/fixtures/human-games/`, `tools/sim/human_replay.py`). Games the human won, checked in as orders only: the turn-1 position, and per turn the human seat's orders and where its own units and cities stood. Seat labels are anonymised (`Player 1`, `AI 2`), and no other seat's orders, names, times or identifiers are kept. `crates/sim/examples/hill_suite.rs --game` plays each game on the current engine, with the arm under test in every AI seat:
   - `hybrid` (turns 1 to 60): the human's recorded orders, translated to the live game. Hard fills in any order that no longer applies.
   - `storm` (turns 1 to 60): Hard with the scripted rusher in the human seat. It declares on the recorded first victim on the recorded war turn and sends every unit at it. This is the stand-in once recorded orders stop fitting.
   - `race` (turns 1 to 100): Hard with the arm's params in the human seat, counting its cities against the human's.

   Metrics per run, from the AI's side: `conquest`, the human seat takes a city by the recorded first capture plus 10 turns (lower is better); `counter`, the human seat loses a city by turn 60 (higher is better); `cities`, the race seat's cities at the start of turn 100 (higher is better).
2. **Checkpoints** (`tools/sim/fixtures/human-checkpoints.json`, `legatum-sim scenario`). Positions cut from recorded games. Hard plays the selected seat, which is the human's side in most checkpoints. The objectives cover stopping a leader, exploiting a timing window, and defending cities. The defense set includes Athens against a turn-16 Spartan rush and the Aztecs defending Chalco and Texcoco from turn 115. By default `legatum-sim scenario` runs plain `ScriptedBrain` (no search) on the evaluated seat and `fast_hard()` on Hard rivals to keep historical baselines byte-identical; pass `--search <spec>` (e.g. `--search live`) and optionally `--rival-search <spec>` when evaluating searched Hard play on the scenario seat or rivals.
3. **Proxy** (`legatum-sim --proxy 0 --rotate-proxy --proxy-version 7 --difficulty hard --players 6 --random-all-factions`). A scripted human-style seat against five Hard scripted AIs on a seeded six-player draw without replacement from all civilizations (rotating only the Proxy's seat modulo 6, without modifying the drawn lineup): Hard stop rate, Proxy win and survival rates.

## Pass rule

A paired run (baseline against candidate, same salts and seeds) fails when any of these holds:

- **Recorded games**, pooled over every game, per mode and metric: the candidate moves the metric the wrong way by more than its margin (`conquest` 5 points, `counter` 10 points, `cities` 0.7), or the paired interval of the move (2.5 standard errors) lies wholly on the wrong side. The margins are about twice the A/A spread between two disjoint 64-salt ranges of the same build (pooled over the three games: `conquest` 2.1 points, `counter` 1.0 to 4.7 points, `cities` 0.35); Z = 2.5 keeps the chance that a neutral change fails one of the five pooled rows near 3%. With the checkpoint and Proxy tests, the whole gate fails a neutral change roughly 10% of the time.
- **Checkpoints**: pooled, or any one category (`defense` included), loses more runs than it gains with exact McNemar p < 0.05.
- **Proxy**: the candidate panics, or Hard stops the Proxy less often with McNemar p < 0.05. With 16 paired games, failing on stop rate requires at least six losses, and six suffice only with zero gains (exact two-sided McNemar p = 0.03125; 8 losses with 1 gain and 10 losses with 2 gains also fail at p = 0.039). From a 16/16 baseline, that tripwire catches a fall to a 75% Hard stop rate about 19% of the time and a fall to 50% about 90% of the time.

Defaults: 64 runs per recorded game and mode, 16 per checkpoint, 16 Proxy games (seeds 1–16, six-player full random roster). A single-arm run reports numbers and no verdict. Every report prints a `## Coverage` summary directly above the gate verdict listing the parts run, their counts, any split/category/id/smoke filters, and the Proxy protocol; a filtered, `--smoke`, or partial run is not a full merge-gate pass.

## What it is and is not

The recorded-game part is a regression tripwire for Hard AI defaults on three recorded Rome openings and one Inca game. The runs vary dice and AI draws on four fixed maps, so its intervals say nothing about maps it has not seen; more recorded wins widen it. At baseline the recorded Rome orders never land (`hybrid` conquest 0%; on inca-1 they do, 100%, until the 2026-12-12 emergency-pass fix), so `hybrid` catches an early defence that comes too late, and `storm` conquest on rome-2 is already 100%, so it can only show gains there. `hybrid counter` is mostly the recorded orders marching away from home and carries little signal. On inca-1, the share of runs where the human loses a city by turn 60 fell from 73% to 9% with #4205, and forcing one Celtic Scout back onto its old route for turns 19 to 24 restored 73% (#4372). Trace a sharp change in one game before acting on it. The gate constrains Hard AI defaults only, not deliberate rules changes, such as one that makes early rushes stronger.

## Held-out games

Each game and checkpoint is `train` or `held_out`. Never trace or tune on a `held_out` one. While iterating, run the gate with `--split train`; run it on everything only for the final run posted on the pull request. Each new recorded human win enters as `held_out`, and the oldest `held_out` game then moves to `train`. Every public file can be read by anyone, so the held-out set guards against our own tuning, not against outsiders.

## Usage

Build both binaries (the replay uses the `hill_suite` example beside `legatum-sim`):

```sh
cargo build --release -p legatum-sim --bin legatum-sim --example hill_suite
python3 tools/sim/human_bench.py run --smoke --out /tmp/human-bench-smoke
```

Paired, two builds (each build's `target/release/examples/hill_suite` is found beside its `legatum-sim`):

```sh
python3 tools/sim/human_bench.py run \
  --base-bin /path/to/base/target/release/legatum-sim \
  --cand-bin /path/to/cand/target/release/legatum-sim \
  --baseline-label master --candidate-label my-branch \
  --out /tmp/human-bench-paired
```

For checkpoints marked `current`, each simulator uses `scenario --fixture` to apply its own rules number. Both builds must load the same recorded state and verify its hash. If either fails, the run stops. A simulator built before `--fixture` still needs the checkout’s rules number. Numeric saves keep their original number.

A gene change can use one build with `--base-params` / `--cand-params`. `--mode replay`, `--mode checkpoints` or `--mode proxy` runs one part. The recorded games take about 4 minutes per arm on 4 cores.

Offline reporting from saved outputs takes `--replay-base DIR --replay-cand DIR` next to the Proxy and checkpoint options:

```sh
python3 tools/sim/human_bench.py report \
  --replay-base /tmp/human-bench-paired/replay/base --replay-cand /tmp/human-bench-paired/replay/cand \
  --checkpoints-base /path/to/base-checkpoints/ --checkpoints-cand /path/to/cand-checkpoints/ \
  --baseline-label master --candidate-label cand --md report.md --json summary.json
```

## Adding a recorded game

Replay the recording on its own engine with `audit_states` (0 hash mismatches), then cut it on the current engine:

```sh
hill_suite --tape TAPE.json --states STATES.jsonl --seat 0 --end 101 --id rome-4 --extract tools/sim/fixtures/human-games/rome-4.json
```

Pass `--accept-rules 49` (or 50 to 54) for states from those rules. Before committing, check the file holds no names, times or identifiers (`python3 -m unittest tools/sim/test_human_bench.py` checks seat labels and common leaks), give it an id that says nothing about when it was played, and register it in `manifest.json` as `held_out`. After an intentional state-format change, `rehash_scenarios` re-encodes the games' positions as it does the scenarios'.

## Baseline

Rules 124 (master `7fc74e5`), shipped Hard in every AI seat, one arm with default counts: 64 runs per recorded game and mode, 16 per checkpoint, 16 Proxy v7 games. The whole run takes about 6 minutes on 4 cores. The human's numbers are from the recordings.

**Recorded games**

| game | split | recorded first capture | hybrid conquest | hybrid counter | storm conquest | storm counter | race cities at turn 100 (human) |
|---|---|---|---:|---:|---:|---:|---:|
| rome-1 | train | Celts, turn 25 | 0% | 73% | 2% | 8% | 6.2 (11) |
| rome-2 | train | India, turn 26 | 0% | 0% | 100% | 6% | 5.2 (16) |
| rome-3 | held_out | Celts, turn 23 | 0% | 2% | 0% | 11% | 3.5 (14) |
| inca-1 | train | Celts, turn 25 | 100% | 6% | 100% | 12% | 3.2 (11) |

Today's Hard survives the human's recorded orders in every run, but the scripted rusher still takes India's city in every run of rome-2, and Hard in the human's seat founds a quarter to a half of the human's cities. The inca-1 row was measured later, on master `d12f137` (rules 137): there the recorded orders take the Celtic capital in every run (the Celts leave one Spearman at home and switch builds while it is bombarded), so `hybrid` conquest on inca-1 can only show gains.

**Storm counter after conquest points changed (2026-12-31)**

The rusher lost a city by turn 60 in **48/256 runs (18.8%)** at `316ac089d1` ([#4660](https://github.com/samcorcos/legatum/pull/4660)), down from 79/256 at `30d34e46b0`. The counter counts each run once. It misses cities a rival takes first and says nothing about who holds them at the end.

On the same 64 salts of `inca-1`, the count fell from 36 to 5 between `e0d58a0216` and `316ac089d1`. In [two matched runs](https://github.com/samcorcos/legatum/issues/4674#issuecomment-8251885539), taking the Celtic capital and one other city used to trigger a coalition against the Inca. Their strength was 96% of average, so the new rules gave those conquests 92% weight. The capital counts twice, so the two cities earned 11.04 points instead of the 12 needed for a coalition. Sparta attacked the Mongols instead. The Inca took Karakorum on turn 59 in one run and turn 42 in the other (previously turn 39 in both) and held it at turn 60.

Timing explains part of the drop. In 9 of the 31 runs that stopped counting, the Inca never took Karakorum. In another 9 they first took it on turns 57–59, leaving little time to lose it. Across the 64 runs the Inca ended with 303 cities in total, up from 254, and founded 75, up from 34. This measures one opening through turn 60.

**Checkpoints** (Hard's win or hold rate)

| category | checkpoint | split | won or held |
|---|---|---|---:|
| `defense` | `swiss-hold-biel`, `war-german-air-early`, `war-india-sparta-t142` | train | 16/16 each |
| `defense` | `germany-defend-essen` | held_out | 0/16 |
| `stop_leader` | `war-swiss-tepid-t220` | held_out | 16/16 |
| `stop_leader` | `war-break-the-hold-t168`, `athens-take-german-city`, `war-sparta-next-door-t101` | train | 0/16 each |
| `timing_push` | all four (`mongols-turn-on-the-banker` held_out) | mixed | 0/16 each |

In this baseline, Hard won or held in 64 of 192 runs (33%). Each checkpoint gave the same outcome in all 16 runs, although scores varied by about 10 to 200 points between p10 and p90. The paired gate uses run-level flips, so a partial regression can fail it. Six losses with zero gains give an exact McNemar p-value of 0.03125. Repeats at the same checkpoint share one starting position. More distinct checkpoints would broaden coverage.

**Checkpoint baseline after city upkeep ended (2026-12-31)**

Across 14 checkpoints with 16 runs each, Hard won or held **101/224** at `30d34e46b0` ([#4601](https://github.com/samcorcos/legatum/pull/4601)) and again at `a40e84d063`, down from **128/224** at `4d75be4daa`. Training wins fell from 96/176 to 85/176. Only one training checkpoint changed, `war-sparta-next-door-t101` (16/16 to 5/16). Held-out wins fell from 32/48 to 16/48.

Hard plays both sides. In [run 0](https://github.com/samcorcos/legatum/issues/4674#issuecomment-8251611623), Sparta went to war on turn 112 in both builds. Athens had founded Sounion, its seventh city, on turn 101. Removing the 7 Gold upkeep raised its income on turn 102 from 13 to 20. Under the old rules the Mongols took Laurion from Athens by turn 112. Athens had 139 Gold on turn 113, bought a Spearman on turn 114 and lost Sounion on turn 115. Under the new rules Athens kept Laurion, had 345 Gold on turn 113 and bought a Musketman that turn. It held Sounion through turn 120. The upkeep saving explains only part of the Gold gap. Athens also spent differently, and we did not trace why the Mongol attack changed. Stronger defence lowered the attacker's score in this run. Whether the same explanation applies to the other losses is unknown. We traced only this training run and counted held-out results in aggregate.

**Six-player random-roster Proxy v7 baseline (`--players 6 --random-all-factions`, #3943, #3949, #4042)**: The first post-#3949 measurement describes [`d5094131e`](https://github.com/samcorcos/legatum/commit/d5094131e2e798ddd900d99f555318315268ea70) only (rules 186; [calibration record](https://github.com/samcorcos/legatum/issues/3943#issuecomment-8179116506)) — it was not measured on later `master` revisions. That revision includes both merged defaults — #3891 (Missions standard: missions and deals on) and #3952 (Industry standard, fixing #3930) — with peace start, barbarians off, default headless Hard opponents, and no search override. A same-build A/A check (`--mode proxy` with one pinned release binary in both arms, SHA-256 `65d1ebc8b898b80823d228c22c66877bbffc576a081fefb13e01e096fd005744`, built from a Git-free source export of `d5094131e` so the raw report leaves the commit field blank) ran 16 valid pairs on seeds 1–16 with 0 panics, matched lineups of six distinct random civilizations within every pair, Proxy rotation across all six seats, all 13 civilizations appearing (9 as the Proxy), 0 flips in either direction (exact two-sided McNemar `p = 1`), and no gameplay differences after excluding timing. At `d5094131e`, Hard stopped the Proxy in 16/16 games (Wilson 95% interval 80.6–100%); the Proxy won 0/16 and survived 4/16, with every game ending on VP (median turn 237). The below-6-of-16 threshold for returning to design review was not reached on `d5094131e`.

Reproduce that `d5094131e` check with `python3 tools/sim/human_bench.py run --mode proxy --base-bin "$BIN" --cand-bin "$BIN" --proxy-games 16 --proxy-version 7 --threads 4 --seed 1 --out "$OUT"`. Limitations: this same-build check is 16 pairs using one pinned executable (not 32 independent observations) and covers the Proxy portion alone (no recorded human games or checkpoints were scored, so it is not a full human-gate run). Because the stop rate is already at its 16/16 ceiling, it can flag regressions only and makes no claim about human strength or live searched Hard play. Recalibration status: re-record after any simulator-, rules-, or Hard-default change after `d5094131e` that alters default simulated Proxy play, and return to design review if Hard stops fewer than 6 of 16. After #3955 (`648fa9514`, Hard `ally_deterrence = 1` default) and #4049 (`b94862dab`, alliance upkeep funding) landed, a separate same-build six-seat re-record was completed on pinned [`e834fb3e2`](https://github.com/samcorcos/legatum/commit/e834fb3e2af0a218c2fc0dee0ef9e82c8f676fa2) (rules 186; [recalibration record](https://github.com/samcorcos/legatum/issues/3894#issuecomment-8181217407)): Hard stopped the Proxy 16/16 times with 4 Proxy survivors, median turn 238, full parity, and 0 flips (do not borrow #3955's eight-seat run as six-seat evidence). Both `d5094131e` and `e834fb3e2` are pinned historical builds — neither claims calibration for current `master` (subsequent default changes still trigger recalibration) or strength against humans. Keep six-seat measurements separate from the historical eight-seat baseline below — never compare six-player random-roster Proxy rates against eight-seat runs (six seats puts fewer rivals on the same 48×32 map and draws uniformly from all 13 civilizations rather than omitting Egypt, Rome, Russia, and Inca).

**Historical eight-seat Proxy v7 baseline (do not rerun or compare against six-seat runs)**: On `7fc74e5` (rules 124, legacy eight-player `--players 8` without `--random-all-factions`), Hard stopped the Proxy in 16 of 16 games (interval 81 to 100%); the Proxy won none and survived to the end in 1. The Proxy test can only catch a change that makes Hard clearly worse at stopping it; it says nothing about gains. A Proxy that plays closer to the recorded human tactics (issue #1104) would make it informative. Historical eight-seat Proxy outputs remain readable offline via `human_bench.py report`, and pairing six-seat against eight-seat arms is refused.

To reproduce only the historical 12-checkpoint baseline (without rerunning the legacy eight-seat Proxy), use the runner, manifest, and simulator from `7fc74e5` with `python3 tools/sim/human_bench.py run --mode checkpoints --sim-bin target/release/legatum-sim --out DIR`. For current runs, use `python3 tools/sim/human_bench.py run --mode all --sim-bin target/release/legatum-sim --out DIR` on `master` (six-player random-roster Proxy alongside recorded games and checkpoints).

Known-bad check (rules 121): the same run with the early Walls defence switched off for the AI seats (`rush_walls` 0, `rush_prior_turn` 0) prints `Gate: FAIL`. The recorded orders then take a city in 34% of runs (100% on rome-3), and the scripted rusher in 98%.
