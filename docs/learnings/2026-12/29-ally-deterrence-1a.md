# Slice 1a (`ally_deterrence`): pricing automatic defensive allies in war declarations

- **Date:** 2026-12-29
- **Tracking:** [#3937](https://github.com/samcorcos/legatum/issues/3937), PR [#3955](https://github.com/samcorcos/legatum/pull/3955)
- **Gene:** `ally_deterrence` (`1`, Hard only, `crates/ai/src/params.rs`, `crates/ai/src/plan.rs`)

## Problem

Under the rules, declaring War on a team automatically brings its direct Allies into the war as defenders (`action.new_wars`). Previously `Planner::price_campaign`, `Planner::snipe_candidates`, `Planner::retaliation_permille`, and `Planner::new_war_terms` priced only the target's own retaliation and ignored automatic defensive allies. As a result, Alliances did not deter opportunistic wars in `crates/ai/src/plan.rs`, making diplomacy look flat in isolated benchmarks ("pointless allies" coupled equilibrium).

## Change

- Added `Planner::defensive_allies_joining(&self, target: TeamId) -> Vec<TeamId>` reading `action.new_wars` for legal `DeclareWar { against: target, breach: false }` (Hard only, gated by `ally_deterrence > 0`, returns empty when already at war or when `target` is `diplomatic_target()` or holding victory).
- Added `Planner::war_retaliation_permille(&self, team: TeamId, committed: &[UnitId]) -> i32`, which looks up `defensive_allies_joining(team)` internally and sums `retaliation_permille` across `team` and each joining defender (capped at `1000`), used by `price_campaign` and `snipe_candidates`.
- Added the `"defensive allies"` term (`-chance * 4 * helper_reach_percent(d, v.team) / 10_000`) to `new_war_terms` so `plan_trace` and war decisions visibly report defensive-ally deterrence (Pillar 5). `contain_candidates` is untouched (Pillar 11).

## Evidence

1. **Same-state causal probe (`16 × 6p` Live Hard games, post-`win_plan`, `ally_deterrence` 0 vs 1, run on `eb12a47be`):**
   - Standard (8 games, seeds `1610001–1610008`): Alliance deterrence `1/28 (3.6%) -> 8/28 (28.6%)` (`7` flips, `0` reverse, `4/8` games, `4` peoples: Byzantium, Celts, Mongols, Rome).
   - Deals + Missions + Industry (8 games, seeds `1610101–1610108`): Alliance deterrence `2/25 (8.0%) -> 6/25 (24.0%)` (`4` flips, `0` reverse, `3/8` games, `3` peoples: Aztecs, Byzantium, Inca).
   - Pooled: **`3/53 (5.7%) -> 14/53 (26.4%)`** (4.7× deterrence), `11` flips across `7/16` games and `6` peoples, `0` reverse flips.
2. **`tools/sim/human_bench.py --mode all` (paired `ally_deterrence=0` vs `1`, built on `eb12a47be`; `crates/ai/src` logic is identical on the rebased head while `crates/core` moved in the rebase onto `11dd82689`):**
   - Command:
     ```sh
     python3 tools/sim/human_bench.py run --mode all --threads 4 \
       --sim-bin target/release/legatum-sim \
       --base-params base-1a-off.json --cand-params cand-1a-on.json \
       --baseline-label master-off --candidate-label ally-deterrence-on
     ```
   - **`Gate: PASS`** — Proxy Hard stop `16/16 -> 16/16` (`+0.0 pp`, Proxy survival `18.8% -> 12.5%`, median win T270.5 -> T272); 14 checkpoints `123/224 -> 123/224` (`+0/-0`, `p=1.000`, `swiss-hold-biel` `+0.6` score); 256 recorded human replays `0` regressions across all 4 games.
3. **600-seed H2H half-roster swap (`1,200` games, Standard Missions + Deals ON, Actions run `52451664423`, seeds `1620001–1620600`):**
   - Note: this run used the same `1620001–1620600` seed pool as the Standard all-on run (`52453725756`), so the two runs are not independent samples.
   - `267/600` seeds diverged; `1,200/1,200` decided. Wins ON `603/1200 (50.25%, 16.75%/seat)` vs OFF `597/1200 (49.75%, 16.58%/seat)` (`+6` wins, `+0.17 pp/seat`, sign `p=0.885`; paired `31 vs 28`, McNemar `p=0.795`). Confirms no self-harm from holding back against allied targets.
4. **600 paired 6p all-on games, Standard Missions + Deals ON (`f957b1720` vs `eb12a47be`, seeds `1620001–1620600`, Actions run `52453725756`):**
   - `600/600` decided in both arms; `266/600` (`44.3%`) diverged.
   - Median length `258 -> 258` (mean `263.9 -> 264.4`, within 250–300t).
   - No frozen map: `city_captures/g` `25.69 -> 25.80`, `early_war_captures/g` `1.79 -> 1.79`, `elims<T100/g` `0.288 -> 0.285`, `dip.declarations/g` `24.54 -> 24.15`, `dip.peace_agreements/g` `27.35 -> 26.59`.
   - No leader shielding: `dip.coalition_city_loss_turns` `1.843 -> 1.863`, `leader_city_loss_turns` `1.828 -> 1.843`, `favourite converts` `52% -> 52%`, `second-enemy lag` `25t -> 25t`.
   - **Tradeoff / worse metric:** dead turns increased slightly (median `28 -> 31`, mean `38.7 -> 39.4`, paired fewer in `108` vs more in `138`, mean change `+0.7`).
   - Faction spread `18.1 pp -> 20.0 pp` (all 13 peoples within ±2.2 pp).
5. **600 paired 6p all-on games, Industry + Missions + Deals ON (`0afe384dd` vs `8874e82e1`, seeds `1630001–1630600`, Actions run `52451668892`):**
   - `599/600` decided in both arms; `269/600` (`44.8%`) diverged.
   - Median length `256 -> 256` (mean `259.3 -> 258.9`).
   - No frozen map: `city_captures/g` `18.42 -> 18.42`, `early_war_captures/g` `1.73 -> 1.73`, `elims<T100/g` `0.303 -> 0.302`, `dip.declarations/g` `24.56 -> 24.41`.
   - No leader shielding: `dip.coalition_city_loss_turns` `1.285 -> 1.353`, `leader_city_loss_turns` `1.272 -> 1.338`, paired dead turns `106` fewer vs `96` more (median `8 -> 8`, mean `25.6 -> 26.4`, `+0.8`).
   - **Tradeoff / worse metric:** median `second-enemy lag` rose `25t -> 30t` (`within 20t`: `43% -> 41%`).
   - Faction spread `21.9 pp -> 23.0 pp` (all 13 peoples within ±1.7 pp).

## Takeaway

Pricing automatic defensive allies in `plan.rs` lifts same-state Alliance deterrence 4.7× without freezing the map, shielding leaders, or hurting AI win rate, with minor noise-level drift in Standard dead turns (`+0.7` mean) and Industry second-enemy lag (`25t -> 30t`). Because deterrence alone only changes attacks on *existing* Alliances, the full coupled payoff requires pairing it with standing defensive pincer blocs (Slice 2a, [#3978](https://github.com/samcorcos/legatum/issues/3978)) and allied second-front execution (Slice 1c).
