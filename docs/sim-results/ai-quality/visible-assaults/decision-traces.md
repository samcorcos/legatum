# Bounded defense decision traces

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

Refs #366; follows the predeclared [case inventory](case-audit.md). This is diagnostic evidence, **not acceptance of invasion defense**. No policy, defaults, pins, rules, core or AI code changed.

## Method and integrity

The opt-in `rush_ladder --decision-trace DIR --trace-window START:END` writes the exact measured player's planning view, brain-returned orders, submitted orders, and separately named **omniscient `post_hoc_events`**. Events are output only, never supplied to a brain. Inclusive windows are 7102 T290–294, 7105 T122–132, 7110 T283–286, and 7149 T261–264, both arms. Arm 0 is baseline (`invasion_defense=0`); arm 1 is candidate (`=1`). No seed selection changed after viewing traces.

Eight traced games and eight trace-disabled games ran to completion (700-turn ceiling). All eight full JSON outcome rows match trace-on versus trace-off and the original benchmark raw rows exactly, including all episode fields. Their published projections match `full-games-7101-7400.jsonl`. Core, AI, WASM, Cargo manifests/lock and toolchain inputs are unchanged from frozen engine `1f7db8eed96d513a7b1acc70b8ad72c27458a398` (empty `git diff` for those paths). The retained outcomes, full gzipped traces and hash manifest are in [decision-traces/](decision-traces/). There are 43 trace records; 7102 baseline ended T277, so its declared window correctly has zero records. It is not an observation of a safe city in that window.

Run `python docs/sim-results/ai-quality/visible-assaults/decision-traces/verify.py` to verify retained outcome equality, published projections, uncompressed trace hashes, windows and planning/order metadata. The original raw-row equality was checked against the original local benchmark output before interpretation; that original full 600-row raw file is not duplicated here.

Reproduce each seed with fresh result/trace paths (resumed result rows are skipped, not replayed):

```sh
CARGO_TARGET_DIR=/tmp/legatum-traces cargo build --release -p legatum-sim --example rush_ladder
/tmp/legatum-traces/release/examples/rush_ladder \
  --arm baseline:invasion_defense=0 --arm candidate:invasion_defense=1 \
  --mode duel --players 6 --games 1 --seed 7105 --turns 700 \
  --out /tmp/7105-on.jsonl --decision-trace /tmp/trace-7105 --trace-window 122:132
```

Repeat with the other three seed/window pairs; omit both trace flags for the control run. Trace files refuse overwrites. Files contain entire actual views, not a reconstructed radius approximation. Purchase options are planning-time options, not proof a purchase would resolve successfully or save the city.

## Observations in the candidate arm

| Case | Actual planning and resolution evidence | Interpretation limit |
| --- | --- | --- |
| 7102 city 42, Mediolanum | A Mechanised Infantry garrison is present T293–294. 391 Gold at T293; Combat Drone buy cost 1008, while some obsolete units are affordable. Enemy drone 301 is visible T293; it bombards the city for 233, breaching walls. T294 orders set Walls and leave the garrison in place; drone 301 deals 237, destroys the garrison and razes the city. | This is not an empty-city loss. Modern bombardment defeats the existing defense. It does not establish that buying an old unit would prevent razing, nor provide a matched baseline window. |
| 7105 city 38, Puteoli | Gold never exceeds 56 in T124–132; cheapest unit option costs 144. Production changes SaltpetreWorks → Arquebusier (T126) → Walls (T127) → SaltpetreWorks (T129) → Arquebusier (T132). Musket 186 occupies the city T126–128 but is ordered away T129. Spearman 164 is sent back and reinforces T131; city is captured T132 after bombardment and assaults. | Not Gold hoarding. Production continuity and defender retention are concrete hypotheses. Baseline and candidate have identical complete views, orders and events throughout this window, so these symptoms are not evidence of a candidate-specific regression. |
| 7110 city 12, Thessalonica | City12 retains full 200 HP and Walls in T286 planning. Resolution records bombardment and capture of **capital21**, then `CapitalFell {capital:21,cities:[12,16,28]}`, followed by their transfers to player 5. City12 has no direct incoming city battle at its loss. | An unattributed loss is a capital-fall transfer here, not proof of a local missing defender. 923 Gold and an affordable Mechanised Infantry option at city 12 T283 do not make that purchase a demonstrated solution to capital21 falling. |
| 7149 city 45, Ravenna | Mech 572 is ordered away T261, then ordered back T262; enemy Autonomous Armour 423 kills it while leaving its tile that turn. Walls are selected T263, then replaced with Rocket Artillery T264 (Walls 48/100). Player2's Rocket Artillery 530 reduces the city to 0 HP; player 4's Mech 480 subsequently moves into the city and captures it. | The eventual captor differs from the bombardment attacker, explaining why captor-matched assault attribution misses this loss. Defender movement and build continuity deserve investigation, but no counterfactual rescue was tested. |

The last two explanations come from post-hoc events, not omniscient facts assumed available to the planner. In particular, capital transfers and competing attackers must not be treated as ordinary unobserved direct assaults when interpreting the aggregate metric.

## Recommendation and next step

ChatGPT recommends keeping #366 open. These four selected losses do not estimate population frequency or establish a beneficial policy intervention. Retain the existing inconclusive full-batch result. Before another policy change, investigate the **production-switch / defender-retention mechanism** exposed by 7105 and 7149 using their actual visible views and order paths; separate capital-fall and competing-captor outcomes in analysis rather than counting them as proof of absent local defense. Any candidate fix should state its mechanism, use new predeclared public evaluation seeds and preserve independent/private acceptance. Do not tune against these four examples or claim a saved city without a counterfactual experiment.

Validation: release build, 11 example tests (including three new trace tests), formatting, and artifact verifier passed. The trace is opt-in and introduces no default-run telemetry files.

Written by ChatGPT (OpenAI; agent: chatgpt).
