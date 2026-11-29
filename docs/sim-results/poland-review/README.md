# Poland review evidence

This folder answers PR #460’s review of the atomic muster planner, faction evidence, teaching coverage and visible assets. It is author evidence for review, not a specialist or human approval.

## Integration and implementation

Upstream `af44f8d4` is merged, including observer mode, the Deals/Egypt advisor lessons, the HiDPI town rendering fix, and pillaging and Egypt’s **+50% Food**. Rules 71 combines those changes with Poland. Fork prototype rules 68–70 are superseded; saves from other rule versions are refused. Current fixtures were refreshed without migrating historical saves, and native scenario/determinism tests passed.

The muster planner now stages four feasible assignments and any guard moves before it adds orders or destinations. It leaves all units available if the fourth city is unreachable, an owned guard is already ordered, or a teammate’s army blocks the city. Six focused tests cover these failures, the complete muster, extra cities/veterans, and denying an opponent’s goal.

The advisor inventory is in [advisor-discovery.md](../../design/advisor-discovery.md). Poland now has direct triggers for Grain Trade’s Gold breakdown, the available Cloth Hall and Hussar build controls, Open city during occupation, and General Muster’s progress disclosure. Lessons respect queued orders, previously learned/dismissed tips and relevant unsafe or unavailable states. Hussar teaching includes double paid upkeep and losing the charge on upgrade. Muster explains its condition and loss without a fastest-VP plan. The three new selectors have mounted-component tests.

## Reproduce the current paired screen

The executable was built from source commit `48182461` (see each extract’s full revision and binary SHA-256). No faction numbers were changed in this review. Every arm uses the same compiled executable, seeds and AI; only the named `--rule-off` switch differs.

```sh
poland_audit_script="$PWD/docs/sim-results/poland-review/run.py"
git worktree add --detach /tmp/legatum-poland-source 48182461
cd /tmp/legatum-poland-source
cargo build --release -p legatum-sim
python3 "$poland_audit_script" --out /tmp/poland-audit \
  --binary target/release/legatum-sim --games 96 --seed 48212826 --threads 12
python3 "$(dirname "$poland_audit_script")/summarize.py" /tmp/poland-audit
```

For a checkout of the final PR, the same Rust simulation rules and AI code are present; the later upstream merge adds observer views and WASM observer controls. Eight independent Hard scripted AI seats, 48×32 standard map, standard game speed and default turn limit, all twelve factions rotated by `--all-factions`. Seed list: **48212826 through 48212921 inclusive** in each of seven arms. The complete setup, actual commands, binary hash, source revision and original report SHA-256 are in each `.json.gz` extract. The extracts retain every game’s results and players, omit unrelated bulky telemetry/wonder summaries, and preserve `telemetry.poland` as `poland`. Full uncompressed reports are recreated by `run.py`.

[summary.json](summary.json) is produced solely from these extracts by [summarize.py](summarize.py). Marginal rates use wins per faction appearance and Wilson 95% intervals. Pair comparisons exclude a seed from both sides if either game panicked or stalled; draws count as no win. Paired intervals use 10,000 bootstrap resamples with seed 460. Exact McNemar p-values are descriptive, unadjusted for six comparisons.

This is a small **mechanic screen**, not the project’s approximately 2,000-game balance gate or an estimate of expert-human strength. No balance pass is claimed. A switch-off comparison measures the current AI’s response to the entire altered game; it does not isolate the theoretical value of an ability in skilled hands.

### Current results

All **672/672 games completed**, with no panics, stalls or excluded seeds. Each arm has 64 Polish appearances. Baseline Poland won **14/64 (21.88%; Wilson 95% interval 13.50–33.43%)**. Baseline wins per 64 appearances for the other factions were Celts 13, Germany 13, Athens 11, Switzerland 10, India 8, Sparta 8, Byzantium 7, Aztecs 5, Rome 4, Egypt 2 and Mongols 1. These small samples do not establish the factions’ population ranking or satisfy the global balance target.

| Disabled Polish mechanic | Poland wins / 64 | Change from baseline | Paired bootstrap 95% interval |
| --- | ---: | ---: | ---: |
| Grain Trade | 7 | −10.94 percentage points | −21.88 to 0.00 |
| Mounted occupation departure | 15 | +1.56 | −7.81 to +10.94 |
| Hussar charge | 14 | 0.00 | −9.38 to +9.38 |
| Cloth Hall bonus | 13 | −1.56 | −10.94 to +7.81 |
| Double paid military upkeep | 22 | +12.50 | +1.56 to +23.44 |
| General Muster goal | 15 | +1.56 | 0.00 to +4.69 |

The direction of the Grain Trade and upkeep results is consistent with an economic strength paying for an expensive army. The samples are too small to quantify each mechanic reliably: even the upkeep comparison has exact McNemar p=0.0574, before accounting for multiple comparisons. Muster has only one discordant pair; its interval does not establish that the goal is harmful. The unchanged Hussar win count does not establish that its charge has no value.

Across the 64 baseline Polish seats, Grain Trade had a positive rate in all 64, Cloth Halls appeared in 55 (26,420 city-turns), Hussars in 36 (1,654 unit-turns), actual charge events in 24 (191 events), and departures from previously occupied cities in 33 (154 events). Six seats reached General Muster for 211 held turns. These observations show use by the scripted AI, with the counter limitations below. Grain Trade, charge and Muster counters become zero in their respective switch-off arms.

### What the usage counters mean

`crates/sim/src/poland_telemetry.rs` is read-only and never changes orders, RNG or core state.

- `hussar_charge_events`: actual battle breakdowns containing a positive Winged Hussar charge line.
- `occupied_departures`: actual move events leaving a city occupied at the preceding turn boundary. This is a conservative count: same-turn entry/capture and departure are omitted; boundary diplomacy can release occupation before a recorded move, so it is not an exact causal count of moves enabled by the exception.
- `grain_gold_rate_sum` / `military_upkeep_rate_sum`: sums of core-derived rates at living Poland’s resolved-turn boundaries, **not cash actually received or paid**. Grain includes the optional decadence cut.
- `cloth_hall_city_turns` / `hussar_unit_turns`: owned Market/Cuirassier presence at boundaries. In their switch-off arms these are the ordinary replacement pieces; presence alone does not prove a special bonus fired.
- `muster_turns` and `first_muster_turn`: Poland’s own goal condition reached, not any captured foreign goal. A zero is reported as zero, not evidence that the goal is easy or useful.

The scripted AI already values actual city yields, trains units from faction-specific stats, moves unlocked mounted units, and has the dedicated muster planner. The report separates actual charge/movement events from passive presence and rate observations.

## Historical Grain Trade holdout

[historical-before.json.gz](historical-before.json.gz), [historical-after.json.gz](historical-after.json.gz) and [historical-report.json](historical-report.json) preserve the earlier evidence. Historical extracts keep all game outcomes, seeds, exclusions and each player’s identity, AI settings, survival and final outcome/economy totals; verbose per-player AI event logs are omitted, with the exact projection recorded in each file. Each side attempted 576 seeds, **12282026 through 12282601**. Baseline seed **12282568** panicked at `crates/core/src/rules/movement.rs:2263` (`no entry found for key`); its successful candidate counterpart is also excluded from the paired calculation. The remaining 575 pairs include 383 appearances by Poland: **34/383 (8.88%) before**, **73/383 (19.06%) after**. The script recomputes these counts and uncertainty from the game extracts.

These were dirty, pre-merge prototypes with Egypt’s old +100% Food. Their original metadata did **not** record an exact commit. The preserved report contains binary/source hashes and the actual commands, but a clean revision for either historical executable cannot be honestly asserted. `05008df2` later committed the Grain Trade implementation; that does not prove its entire tree exactly matches those builds. The new committed-source switch-off screen above supplies the reproducible comparison the old record lacked. Historical results are not presented as current balance or current CI.

## Visual and verification evidence

Screenshots in [screenshots](screenshots/) are captured by `app/e2e/poland.spec.ts` at **1000×600** and **1440×900**. They include faction selection, a played/resumed game, the Cloth Hall in production, Grain Trade’s Gold breakdown, General Muster progress and the Hussar charge forecast. The browser test checks real WASM start, turn resolution, exact save/reload round trip, faction art loading and the charge line. The late-game position is an explicitly constructed test fixture, not an ordinary game’s earned progress.

Additional 1440×900 captures show the Hussar on grassland, desert and forest at normal and far zoom. The visual review checks the paired portrait, faction wing marks, miniature, Cloth Hall and muster scene against adjacent factions; source/derivative paths and ownership are documented under `app/src/assets`. Full-resolution masters remain local as already disclosed in PROVENANCE; bundled derivatives suffice to build/play.

Local validation is recorded in [verification.md](verification.md). GitHub CI and the repository’s specialist/peer approvals must be assessed on the pushed head separately. A local test run does not approve fork workflows or satisfy maintainer approval.
