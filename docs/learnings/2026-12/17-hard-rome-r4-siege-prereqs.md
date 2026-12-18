# Hard Rome R4: Siege tech prerequisites and Colonia Victrix preservation (#2172)

**Date:** 2026-12-17
**PR:** #2173 (`gemini/hard-rome-2172`, Hard Rome only — zero `crates/core` edits, Easy/Normal and non-Rome lobbies unchanged)

## Root cause

Forensic breakdown of 128 baseline 6-player Hard FFA games (`530001..530128`) showed a stark split at Turn 100:

| Bucket | Share | Win rate | Alive | Avg cities T50 | First promo | First founded | Captures |
|---|---:|---:|---:|---:|---:|---:|---:|
| `c100 <= 2` | 30.5% (39/128) | **0.0%** (0/39) | 33.3% | 1.18 | T52.5 | T74.3 | 1.38 |
| `c100 = 3..4` | 25.8% (33/128) | 12.1% (4/33) | 81.8% | 2.91 | T35.9 | T45.2 | 5.33 |
| `c100 >= 5` | 43.8% (56/128) | **17.9%** (10/56) | 92.9% | 3.98 | T28.7 | T37.4 | 7.95 |

In stalled games, neighboring Hard AIs routinely finished Walls by Turns 9–27. Rome's opening correctly rejects walled targets without siege, forcing it to wait for `Mathematics` (Siege tier I). `research.rs` already boosted `Mathematics` after `IronWorking`, **but did not boost `Mathematics`'s other two prerequisites (`Writing` and `Irrigation`)** (and had no post-`Mathematics` boost for `Masonry` ahead of `Engineering`/`Machinery`).

## Changes (across 4 files in `crates/ai/`)

1. **`research.rs`:** After `IronWorking` is known (while `!Mathematics` and a rival city is reachable), boost `Writing | Irrigation` by `+350` (never delaying `BronzeWorking -> IronWorking`). After `Mathematics` (while `!Engineering`), boost `Masonry` by `+200`. Raise `Mathematics` `180 -> 350`, `Engineering` `120 -> 250`, and `Machinery` `150 -> 300`.
2. **`military.rs`:** Lower `rome_barbarian_xp_hunt` immediate melee win-chance threshold `70 -> 60` (keeping `loss_chance <= 15`) while `own_cities < 4` so recruits earn first promotions faster.
3. **`rome_found_now.rs`:** Sort founding veterans lowest-level first, rest wounded Level-2+ melee below 70 HP when `Colonia Victrix` is open, and hold back the single highest-XP Level-2+ melee candidate from ordinary founding once `own_cities >= 3`.
4. **`params.rs`:** Add three Hard-Rome-only decision genes gating the behaviors above (`rome_siege_prereq_push = 1`, `rome_barb_hunt_min_win = 60`, `rome_colonia_holdback = 1`; shared defaults preserve `master` behavior so Easy/Normal/non-Rome stay bit-identical and `human_bench.py` `--seat-arm off` isolates the defending seats cleanly). Also keep the five Hard Rome close-out genes retained from the earlier R4 v2/v4 baseline screens: `army_war_extra = 2` (up from 1, keeps enough wartime mass to garrison + besiege simultaneously), `engaged_assault_keep = 1` (prevents abandoning an already-engaged assault on a damaged open city), `campaign_march_patience = 12` (allows an unwalled campaign to stage without aborting on a transient forecast dip), `infantry_bonus = 100` (biases below-quota production toward Rome's melee/founder line), and `air_tech = 400` (prevents late-game bomber/air-defense stall once `Flight` is known).

## Screen findings (what did NOT work)

- Removing `Mathematics/Engineering/Machinery` crashed Rome `-2.1 pp` (`v1`, survival `-9.4 pp`).
- Wall-avoidance (`target_wall_cost = 180`, `siege_shooters = 2`) hurt `-0.2 pp` (`v3`).
- Global early science/defense (`scribe_bias = 120`, `ruin_bonus = 80`, `science = 140`, `walls = 250`, `capital_keep = 1`) crashed `-2.9 pp` (`v6`) by delaying `IronWorking` and early melee.
- Pushing aggression/army sliders (`mil = 125`, `surplus = 140`, `rush = 6`, `knobs 95/85/98/100/75`) dipped `-1.4 pp` (`v7`).
- Extra scout / wider hunt (`roman_hunt_radius = 16`, `scout_priority_bonus = 150`) and delaying `hard_core_infra` to `cities >= 5` both gave back part of the gain (`v10 +0.4 pp`, `v11 +0.6 pp`).
- Raising the early return in `siege_buy.rs::plan_rome_peace_siege_buys` from `3` to `5` was a **no-op** (caught in peer review) because the inner `for u in buyers` loop still broke at `have >= 3 || iron <= reserve_iron`. Reverted cleanly so R4 stays bit-identical to the benchmarked binary; actually raising the loop cap can be screened separately in a future round.

## Verification

- **512-game screen (`530001..530512`, 6p Hard FFA):** `59/512 (11.5%) -> 66/512 (12.9%)` (`+1.4 pp`, `+40/-33`, `VP Share Δ +0.36 pp`, `0/0` panics). First promotion shifted `T36.3 -> T34.0` (`-2.3t`), first founded city `T47.5 -> T43.9` (`-3.6t`), captures `5.27 -> 5.77` (`+0.50`).
- **Pre-declared untouched 4,096-game held-out (`730001..734096`, `b9b495a2c` vs `origin/master 7a2716fa6`, `include_faction=rome`, `players=6`, 0/0 panics):**
  - `50032977453` (`730001..731024`): `106/1024 -> 116/1024` (`+1.0 pp`, `+69/-59`, `p=0.426`, `VP +0.42 pp`)
  - `50032984161` (`731025..732048`): `109/1024 -> 134/1024` (`+2.4 pp`, `+82/-57`, `p=0.041`, `VP +0.68 pp`)
  - `50032989741` (`732049..733072`): `99/1024 -> 99/1024` (`+0.0 pp`, `+61/-61`, `p=1.000`, `VP +0.25 pp`)
  - `50032995149` (`733073..734096`): `93/1024 -> 119/1024` (`+2.5 pp`, `+81/-55`, `p=0.032`, `VP +1.22 pp`)
  - **Pooled:** **`407/4096 (9.94%) -> 468/4096 (11.43%)` (`+1.49 pp` [+15.0% rel], `+293/-232`, exact two-sided McNemar `p = 0.0088`, mean `VP Share Δ +0.64 pp`, 4/4 batches `>= 0` WR and positive VP Share Δ).**
- **Local tests:** `cargo fmt --all --check`, `1,154/1,154` `legatum-ai --lib` (2 ignored), `12/12` `determinism` tape pins unchanged.
- **Unified 3-part `tools/sim/human_bench.py` (`--base-bin` candidate binary with `--base-params` restoring `origin/master`'s 9 Rome defaults vs `--cand-params` with Hard Rome R4 builtins, so `hill_suite`'s `--seat-arm off` cleanly isolates defending seats in `storm`/`hybrid` while `--seat-arm on` measures Rome in `race`):** **`Gate: PASS`**
  - `checkpoints`: **`Gate: PASS`** (`90/224 -> 90/224`, `+0.0 pp`, `+0/-0`, `p=1.0000`, `held_out` `16/48 -> 16/48`; two-binary comparison also `108/224 -> 108/224`, `+0/-0`).
  - `proxy`: **`Gate: PASS`** (`16/16 -> 16/16`, `+0.0 pp`, `+0/-0`, `0/0` panics).
  - `replay` (64 salts/game): **`Gate: PASS`** — every `hybrid` and `storm` metric is `+0.0 (+0.0 to +0.0)` across all 4 games; pooled `race cities` improved **`4.8 -> 5.2` (`+0.4`, CI `+0.1 to +0.7`)**, driven by `rome-3` (`held_out`) **`3.2 -> 5.0` (`+1.8`, CI `+0.9 to +2.7`)** (`rome-1` `6.3 -> 6.2`, `rome-2` `5.5 -> 5.4`, `inca-1` `4.0 -> 4.0`).

