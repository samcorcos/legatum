# Hard AI: smooth peaceful defensive pincer blocs (`defensive_bloc = 2`, Slice 2a)

Date: 2026-12-29  
Issue: [#3978](https://github.com/samcorcos/legatum/issues/3978) (parent [#3937](https://github.com/samcorcos/legatum/issues/3937))  
PR: [#4024](https://github.com/samcorcos/legatum/pull/4024)  
Design decision: [`docs/design/decisions/2026-12/29-defensive-bloc-ramp.md`](../../design/decisions/2026-12/29-defensive-bloc-ramp.md)

## Mechanism

- **Gene (`crates/ai/src/params.rs`):** `defensive_bloc: 2` (`0..=2`; shared `DecisionParams` default is `2` across all levels, with behavior gated strictly to Hard by `runaway_gene(4)` — Easy and Normal never evaluate `runaway_bloc_value`).
- **Scoring (`crates/ai/src/runaway.rs::runaway_bloc_value(&self, other: TeamId) -> i32`):**
  - Previously, `runaway_bloc_value` gated every coalition-bloc bonus behind `reachable_war_force(threat)` (an offensive attack check) **and** a seeded `wary_draw` coin flip at `strength_w%`. Two weaker neighbours at Peace with a mutual stronger threat could almost never both clear the force gate and win independent coin flips on the same turn.
  - With `defensive_bloc == 2`, when **both** teams are acquainted (`alliance_acquainted(v)`, turn `> 15`), **both** are at actual `RelationState::Peace` with `threat` (excluding both `War` and `Alliance` on either leg), **both** have positive reach (`helper_reach_percent > 0`), and `other` is neither `diplomatic_target()` nor holding victory (`rival_hold_of(v, other).is_none()`), the bonus uses a smooth deterministic ramp with no force gate and no draw:
    `raw * (4 * strength_w).min(100) / 100`.
  - Turns `1..=15`, partners already at War or allied with `threat`, and leader/holder partners keep the legacy `reachable_war_force` + `wary_draw` path unchanged. `runaway_bloc_waives_size` and its draw remain untouched.
- **Explanation readability (`crates/ai/src/diplomacy.rs::treaty_score_with_veto`):** promoted `"Coalition against a runaway leader"` above `"Shared vision"` so the bloc reason surfaces cleanly instead of being folded into `"Other factors"`.

## Causal Probe (8 × 6p Live Hard, T1..200)

On `261` peaceful pincer pairs (`B` at Peace with mutual threat `T`; full breakdown in [#3978#issuecomment-8176750713](https://github.com/samcorcos/legatum/issues/3978#issuecomment-8176750713)):

- **Mode 0 (baseline):** `bloc_wary_draw = 90` + `bloc_force_gate = 64` accounted for `154/256 (60.2%)` of blocked pairs, producing `5` A-offers, `21` B free-accepts, and `0` mutual same-turn Alliances.
- **Mode 1 (force gate relaxed, draw kept):** failed the stop bar (`+1` flip in `1` game, `wary_draw 90 -> 144`, `0` mutual) and was dropped.
- **Mode 2 (smooth deterministic ramp):** lifted peaceful pincer A-offers **`5 -> 14` (`2.8×`, `+9/-0` across `4` games & `5` peoples)**, B free-accepts **`21 -> 32` (`+11` across `5` games & `5` peoples)**, and mutual same-turn Alliances **`0 -> 4`**, while keeping the legacy force gate intact on `B at War with T` (`n = 115`).

## Benchmarks

### 1. Disjoint 600-seed H2H half-roster swap (`defensive_bloc = 2` vs `0`)

- **Run:** [`52470711971`](https://github.com/samcorcos/legatum/actions/runs/52470711971) (`1,200` total games, `600` seeds `1725001–1725600`, 6p random all-factions Hard, Standard pre-1a baseline; scratch swap branches deleted after run).
- **Headline:** **`625/1,200 (52.08%, 17.36%/seat)` ON vs `575/1,200 (47.92%, 15.97%/seat)` OFF** (`+50` wins, `+1.39 pp/seat`, `+8.7%` relative lift; unpaired sign `p = 0.1572`, **paired seed-level McNemar `88` ON > OFF vs `63` OFF > ON, `p = 0.0504`**).
- **Survival & VP:** eliminations/seat fell **`24.67% (888/3,600) -> 23.56% (848/3,600)` (`-40` eliminations)**; mean final VP across all `3,600` seats per arm (using each run's actual faction assignments) rose **`5.898 (21,234/3,600) -> 5.979 (21,525/3,600)`**.
- **Per-faction breadth:** `10/13` factions positive in H2H, led by **Athens `6.1% -> 10.8% (+4.7 pp)`**, Aztecs `11.0% -> 15.7% (+4.6 pp)`, Russia `18.2% -> 21.8% (+3.6 pp)`.

### 2. Isolated 600-game paired Standard all-on (`ally_deterrence = 0`)

- **Run:** [`52470574435`](https://github.com/samcorcos/legatum/actions/runs/52470574435) (`4a1760fe9` vs `f8829d2b2`, `600` paired games, seeds `1720001–1720600`, `0` panics, `600/600` decided, `551/600` diverged).
- **Diplomacy & tempo:** `alliances_signed 6.60 -> 7.25/g` (`+392`), `alliances_broken 2 -> 0`, **`second-enemy lag` tightened `30t -> 25t` (`within 20t: 42% -> 45%`)**, median length `251 -> 251`, `caps/g 24.84 -> 24.48`, `T16–60 city drops/g 1.68 -> 1.66`, `elims<T100/g 0.273 -> 0.263`, `upkeep_disbands/g 1.40 -> 1.44`.
- **Tradeoffs:** dead turns median `31 -> 30` (mean `+1.1`, paired `265` fewer vs `252` more), weak-seat 30t city loss flat (`10.41% -> 10.55%`), spread `22.0 -> 23.4 pp` (early conquerors Germany `-5.8 pp`, Sparta `-4.2 pp`).

### 3. Coupled 1a + 2a 600-game paired Industry-default all-on (`ally_deterrence = 1`)

- **Run:** [`52486027854`](https://github.com/samcorcos/legatum/actions/runs/52486027854) (`648fa9514b8729360a24bb23ddee77fc7fd3b809` vs `863f47764b9fe4eab2de0238c2d7ea4fb518966d`, `600` paired games, seeds `1730001–1730600`, `0` panics, `600/600` decided, `537/600 = 89.5%` diverged).
- **Alliances & combat:** `alliances_signed 3,819 (6.37/g) -> 4,084 (6.81/g)` (`+265`), `alliances_broken 1 -> 0`, pair re-signings `1.49 -> 1.77/g` (`max_pair = 5 -> 5`), median length `249 -> 252` (mean `253.1 -> 252.5`), `caps/g 18.05 -> 17.97`, `early_war_caps/g 1.78 -> 1.75`, `upkeep_disbands/g 2.30 -> 2.40`.
- **Diplomacy metrics:** `second-enemy lag` median `25t -> 25t` (`within 20t: 46% -> 46%`, **`never: 5% -> 3%`**); facing 2 enemies city loss `37% -> 35%`, 3+ enemies `n = 782 -> 819` (`51%`, `cities x0.92`); faction spread `26.0 -> 25.9 pp` (Germany `34.1% -> 31.9%`, Sparta `8.1% -> 6.0%`, Russia `19.9% -> 24.5%`, Byzantium `9.6% -> 12.3%`, Celts `11.9% -> 14.6%`).
- **Honest tradeoffs / metrics that moved against us:**
  - Dead turns rose from median `7 -> 11` (mean `25.5 -> 27.1`, `+1.5`, paired `202` fewer vs `228` more; `>= 30t: 31% -> 35%`).
  - `coalition_city_loss_turns` dipped slightly (`1.255 -> 1.203`).
  - Early eliminations `<T100` ticked `0.283 -> 0.293` and symmetric all-on weak-seat 30t city loss stayed flat (`17.87% -> 17.90%`) — symmetric all-on lobbies give defensive blocs to every weaker rival, whereas the asymmetric H2H swap (`-40` eliminations, `+50` wins, Athens `+4.7 pp`) isolates the individual seat's advantage.

### 4. Bloc Size & 10-Turn Alliance Churn Check (32 paired Industry-default Hard games)

- **Head:** `863f47764` (`defensive_bloc = 0` vs `2`, seeds `1735001–1735032`, `ally_deterrence = 1`, `0` panics).
- **Largest simultaneous connected Alliance bloc:** `{2: 8, 3: 20, 4: 4}` -> `{2: 3, 3: 22, 4: 7}` (**max `4` in both arms, zero 5- or 6-player megablocs**; turns with bloc `>= 4`: `46/8,004 (0.57%) -> 124/7,911 (1.57%)`).
- **Exit -> re-sign churn within 10 turns:** `13/147 (8.8%) -> 15/158 (9.5%)` (`+2` events across `32` games; total signs `177 -> 199`, exits `147 -> 158`, all-horizon re-signs `36 -> 48`).

### 5. Public Human Gate (`tools/sim/human_bench.py`)

- **Head & command (exact post-#4049 + rules-191 + `RelationState::Peace` code head `b56c961ed`, zero Rust changes after):**
  ```sh
  python3 tools/sim/human_bench.py run --mode all \
    --base-params base.json --cand-params cand.json \
    --baseline-label base-1a --candidate-label cand-1a-2a \
    --out /tmp/hb-2a-final/out --threads 4 --sim-bin target/release/legatum-sim
  ```
  (`base.json`: `{"schema":1,"name":"base-1a","decisions":{"defensive_bloc":0}}`; `cand.json`: `{"schema":1,"name":"cand-1a-2a","decisions":{"defensive_bloc":2}}`).
- **Result: `Gate: PASS`** (`3/3` parts: `replay`, `checkpoints`, `proxy`; `Split: all`; `Smoke: no`):
  - **Proxy (`16/16`, 6p random full roster):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, `0` panics, `0` stalls, avg turns `246.8 -> 251.2`, VP holds broken `1/20 (5.0%) -> 3/19 (15.8%)`.
  - **Checkpoints (`14/14`, `224` runs):** pooled WR `118/224 (52.7%) -> 118/224 (52.7%)` (`+0/-0`, `p = 1.0000`; `war-india-sparta-t142 +138.1`, all others `+0.0`).
  - **Replay (`4` games, `256` runs):** `0` regressions (`pooled all hybrid counter 38.7% -> 39.1% [+0.4 pp]`, `storm counter 30.5% -> 30.9% [+0.4 pp]`, `race cities 4.1 -> 4.0 [-0.1]`, `held_out rome-3` `+0.0` on all 5 metrics).
- *(Earlier coupled pre-#4049 head `863f47764` and pre-1a/Standard head `f8829d2b2` also passed `human_bench.py run --mode all` with `Gate: PASS`.)*

## Pin Impact

- `crates/sim/tests/pins.json`: `default_ai_tapes_are_pinned` (Normal scripted and random seats) **unchanged**; Hard-only `scripted_hard_city_fire_tape` refreshed (`15167635748232894134 -> 8952857601810760411` via `tools/sim/repin.sh`, verified on both `b56c961ed` and merged `#3959` master).
