# Hard AI Tactical Search — Deterministic Squad Restarts & Stage 2 Budget Recovery (2026-12-26)

## Diagnosis

Following Legatum's switch to deterministic combat (`crates/core/src/forecast.rs`), `BattleForecast::win_chance` is strictly binary (`0` or `100` — returning `100` only when a single unit kills the target alone) and `loss_chance` is likewise `0` or `100`. Auditing `crates/ai/src/search/joint_tactics.rs` revealed two structural defects left over from the pre-deterministic dice era:

1. **Binary `win_chance` lockout in `squad_restarts` (`storm`, `focus_kill`, `focus_threat`):**
   - `storm` gated melee charges on `breachable || f.win_chance >= 35`, and `breachable` summed only ranged damage while ignoring safe melee damage.
   - `focus_kill` gated melee attacks on `f.win_chance >= 25` and `focus_threat` on `f.win_chance >= 30` with no expected-damage fallback.
   - Under deterministic combat, any melee unit that could not one-shot a target alone was silently locked out of all three coordinated squad restarts, even when combined-arms ranged + melee volleys secured a clean kill or city breach at `loss_chance == 0`.
2. **Duplicate deterministic rollouts wasting Stage 1 & Stage 2 search budget:**
   - Combat has no dice, so `Rollouts::score` sees only `2` distinct Turn-1 foe responses (`Hard` and `Sortie`, alternating by `i % 2`) and caches seed-independent rollouts.
   - Stage 1 and Stage 2 still charged `SEARCH_SAMPLES = 4` per candidate, re-evaluated `best_orders` on every Stage 2 unit (`current_screen`), and re-confirmed each Stage 2 winner on `SEARCH_SAMPLES = 4`, burning 50–67% of the per-theater rollout budget (`DEFAULT_BUDGET = 140`) on duplicate deterministic evaluations.

## Change (`crates/ai/src/search/joint_tactics.rs`)

- **Deterministic `squad_restarts`:**
  - `storm`: include safe (`loss_chance == 0`) melee city damage in `breachable`, and allow melee city charges when `breachable || f.win_chance >= 35 || (f.loss_chance == 0 && f.expected_damage_to_defender >= f.expected_damage_to_attacker)`.
  - `focus_kill`: allow melee attacks when `f.win_chance >= 25 || (f.loss_chance == 0 && f.expected_damage_to_defender >= 25)`.
  - `focus_threat`: allow melee attacks when `f.win_chance >= 30 || (f.loss_chance == 0 && f.expected_damage_to_defender * 100 >= f.expected_damage_to_attacker * 75)`.
- **Stage 1 & Stage 2 budget recovery:**
  - Retire `SEARCH_SAMPLES = 4` and evaluate Stage 1 squad restarts and Stage 2 coordinate descent directly on `SCREEN_SAMPLES = 2` (1 Hard-foe + 1 Sortie-foe), comparing Stage 2 unit trials directly against `best_score` without re-evaluating `best_orders` or re-confirming on duplicate seeds. Stage 3's disjoint `CONFIRM_SAMPLES = 12` confirmation gate (`mean_d >= MIN_GAIN && lhs >= 2 * ss`) stays intact.
- **Line budget (#1160):** Deduplicated repeated move/charge/forecast boilerplate inside `squad_restarts` via local helpers, landing at **-21 net lines** (`135` added / `156` deleted) in `crates/ai/`. Zero `crates/core` edits; Easy and Normal are unchanged.

## Verification

### 1,024-Game Paired Screen (`ai-bench.yml`, 6p Hard FFA, `--random-all-factions`)
- Run `51869193334` (`499aedbac` `k=0,jt,vf,wp,exp` vs `2d0953e84` `k=0,jt,vf,wp`, seeds `4800001..4801024`, `0/0` panics):
  - Win rate: `163/1,024 (15.92%) -> 173/1,024 (16.89%)` (`+0.98 pp`, `+6.1%` rel, flips `+97/-87`, `p = 0.5071`)
  - VP share: `16.58% -> 16.90%` (`+0.32 pp`), Eliminations: `215 -> 192` (`-23`, `-10.7%`), avg turn time `2.5ms -> 2.5ms`.

### Pre-Declared Untouched 4,096-Game Held-Out (`ai-bench.yml`, 6p Hard FFA, `--random-all-factions`)
Two disjoint 2,048-game batches on exact pinned SHAs (`499aedbac` `k=0,jt,vf,wp,exp` vs `2d0953e84` `k=0,jt,vf,wp`, `0/0` panics):
- **Batch A** (`51872134865`, seeds `7900001..7902048`): `329 -> 377/2,048` (`+2.34 pp`, `+209/-161`, `p = 0.0144`), VP share `16.57% -> 16.73%` (`+0.16 pp`), elims `421 -> 411` (`-10`), avg `2.8ms -> 2.9ms` (max `150ms -> 111ms`).
- **Batch B** (`51872137877`, seeds `8000001..8002048`): `350 -> 372/2,048` (`+1.07 pp` observed, `+192/-170`, `p = 0.2697`), VP share `16.70% -> 16.88%` (`+0.19 pp`), elims `391 -> 392` (`+1`), avg `2.6ms -> 2.7ms` (max `158ms -> 88ms`).
- **Pooled 4,096 untouched paired games:**
  - **Win rate:** `679/4,096 (16.58%) -> 749/4,096 (18.29%)` (**`+1.71 pp`**, `+10.3%` rel)
  - **Exact two-sided McNemar:** `+401 / -331`, **`p = 0.0107`**
  - **VP share:** `16.63% -> 16.80%` (**`+0.17 pp`**), **Eliminations:** `812 -> 803` (`-9`)
  - **Per-faction breadth (0 significant regressions; 9/13 positive, 1 flat):** Inca `+4.7 pp` (`p = 0.049`), Sparta `+4.6 pp` (`+1.08 pp` VP), Rome `+3.6 pp`, India `+3.5 pp`, Aztecs `+2.4 pp`, Celts `+2.2 pp`, Egypt `+1.5 pp`, Germany `+1.2 pp`, Switzerland `+1.0 pp`, Mongols `+0.0 pp`, Athens `-0.3 pp` (`p = 1.000`, VP `+0.44 pp`), Byzantium `-0.3 pp` (`p = 1.000`), Russia `-2.0 pp` (`p = 0.545`).

### Human Benchmark & Test Hygiene
- **Unified 3-part `tools/sim/human_bench.py --mode all` (`master-12ccf0d68` vs `jt-det-restarts-budget`):** **`Gate: PASS`**
  - `proxy`: `16/16 -> 16/16` Hard stops (`0/16` Proxy wins, `0/0` panics), median Hard win turn `T265 -> T257.5` (`-7.5` turns).
  - `checkpoints`: `126/224 (56.2%) -> 127/224 (56.7%)` (`+0.4 pp`, `+1/-0`), `held_out` `31/48 (64.6%) -> 32/48 (66.7%)` (`+2.1 pp`), `defense` `99.0% -> 100.0%` (`germany-defend-essen` `93.8% -> 100.0%`).
  - `replay`: `+0.0` across all 35 rows (`256` pooled runs).
- All `1,176` `legatum-ai` unit tests, `12/12` `legatum-sim --test determinism` pins, Easy/Normal `default_ai_tapes_are_pinned`, and `145/145` `legatum-wasm` tests pass unchanged; Hard-only `scripted_hard_city_fire_tape` in `crates/sim/tests/pins.json` refreshed (`17960154533300414115 -> 6627864493421328703`).

## Failed / Dropped Parallel Experiments (Not Shipped)
- `gemini/exp-gen-jt-pillage-multicity` & isolated `pillage-only` / `multicity-only`: screen noise (`+3.03 pp` on 1,024g) washed out on 4,096g held-out (`+0.78 pp`, `p = 0.2473`, `+25` elims).
- `gemini/exp-gen-jt-air-context`: pre-combat AirStrike preview washed out on 4,096g held-out (`-0.34 pp`, `p = 0.5610`).
- `gemini/exp-gen-value-fn-refit`: refitted `value_fn` weights scored `-0.39 pp` (`p = 0.816`) on 1,024g.
- `gemini/exp-mongols-keshig-door` (`+0.05 pp`, `p = 0.966` on 3,840g held-out) and `gemini/exp-mongols-post3036-scaling` (`-0.4 pp`, `p = 0.810` on 960g).
- `gemini/exp-rome-colonia-victrix` (`-1.9 pp`, `p = 0.181` on 960g) and `gemini/exp-rome-det-xp-hunt` (`+0.4 pp`, `p = 0.829` on 960g).
- `gemini/exp-celts-wild-hold-defense` (`-0.9 pp`, `p = 0.289` on 960g) and `gemini/exp-sparta-expansion-unlock` (`-3.5 pp`, `p = 0.020` on 960g).
