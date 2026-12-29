# Hard AI: lightweight 2–3 unit allied second-front pinning (`allied_pinning = 3`, Round 1 Lane 3a)

Date: 2026-12-29  
Issue: [#3937](https://github.com/samcorcos/legatum/issues/3937) (Mode A Design Review: [#3937#issuecomment-8198931349](https://github.com/samcorcos/legatum/issues/3937#issuecomment-8198931349))  
PR: [#4106](https://github.com/samcorcos/legatum/pull/4106)  
Merge base: `a202003b3` (benchmarks run on code-identical pre-rebase `fccb6cf83` over `e19c0a002`; `RULES_VERSION = 196`, zero `crates/core` changes; Easy/Normal `default_ai_tapes` unchanged, Hard-only `scripted_hard_city_fire_tape` refreshed in `crates/sim/tests/pins.json`)

## Motivation & Athens–Switzerland Anchor

In the Round 0 multiplayer calibration game (`Athens*` + `Switzerland*` vs 4 Hard AIs, T59–T70), `Switzerland*` relieved an overwhelmed `Athens*` not by launching a full city-taking siege, but by staging **2–3 northern archers** onto India's flank. That small pin pulled **5/5 (100%) of India's army** north for 6 turns, emptying Fatehpur Sikri so `Athens*` captured it on T70.

Earlier Wave 1/2 work (`#4025`, `allied_second_front` on exclusive `OperationKind::Strike`) achieved **`0/1,053` eligible starts** because demanding a full city-taking strike force inside the exclusive `Operation` slot starved out marginal relief actions.

## Mechanism (`crates/ai/src/allied_pinning.rs`)

- **Gene (`crates/ai/src/params.rs`):** `allied_pinning: 3` (`0..=3`, Hard-only via `self.hard_defense()`; Easy and Normal ignore it completely).
- **Insertion point (`crates/ai/src/military.rs::plan_military`):** runs immediately after `raid_enemy_resources` (**outside** `if raid == 0`). Never claims the exclusive `Operation` slot (`operation.rs`), never declares a new war, never touches units standing in any of our own cities (so routine home garrisons, including the capital, stay free for the later `garrison_cities` pass), and never touches `allocation.protected_units`, `occupation_lock`, active campaign rosters, settler escorts, or defenders within `DEFEND_RADIUS` (`6` hexes) of home-danger cities.
- **Active-campaign guard (`has_active_campaign_against`):** skips any shared enemy `E` against which we already have an active `PlanKind::Campaign` or active `Campaign` siege struct. Counterfactual Probe A caught `-435` incremental city damage (`2100001` T179 `-222`, `2200010` T113 `-227`) when a marginal pin pulled trailing units away from our own siege of `E`; guarding against active self-campaigns eliminates that interference cleanly.
- **Part A (bit `1`, target generation):**
  - Triggers when a living direct ally `A` and our team `B` are both at War with a living shared enemy `E` (`v.teams_at_war(v.team, E) && v.teams_at_war(A, E)`) and `E`'s visible combat units threaten `A`'s known cities (`<=5` hexes, or `<=7` when damaged) or combat units (`<=3` hexes) in `B`'s legal `PlayerView` (shared Alliance vision only).
  - Ranks exposed `E` strategic/improved pillageable tiles and lightly guarded flank cities (`<=2` guards) within `10` hexes on a **distinct approach** (`>=4` hexes from `A`'s threatened front).
  - Commits **2–3** healthy (`>= march_min_hp`) free non-Scout field combat units (preferring ranged/mounted; or **1** mounted raider onto an unguarded `exposure_at == 0` strategic/improved tile).
- **Part B (bit `2`, safe threat-range engagement & retreat hysteresis):**
  - Prices the actual this-turn arrival hex `step`: requires `exposure_at(step) * 2 < u.hp`, `max_city_damage_at(u, step) * 2 < u.hp`, a strictly safer passable neighbor retreat hex whenever `exposure_at(step) > 0`, and local force parity (`ours_near >= enemy_guards_near`, excluding own units already ordered farther than 3 hexes away) or safe ranged standoff (`u.ranged > 0` outside enemy melee reach).
  - Immediately withdraws forward flank units (`allied_pin_retreat_hysteresis`) if superior enemy force arrives on that flank (diversion already succeeded), exposure turns unsafe, or home defense calls.

## Causal Evidence & Benchmarks (Fixed Code `fccb6cf83`)

### 1. Counterfactual Causal Probe A (pre-PR mechanism screen; 16 full 6p Hard games, `n = 133` starts)

Passed all 4 Astra gates across `16/16` games (`2100001..2100006` + `2200001..2200010`):
- **All starts (`n = 133`):** `30.1%` verified diversion (`40/133`, 2.0× the `>=15%` gate), `36.8%` combined diversion/harm (`49/133`, clearing `>=30%`), `0` incremental B home cities lost (`-2` net saved), `+0.045` mean B unit loss (5.5× under `<=0.25`).
- **2–3 unit pin cohort (`n = 44`) vs 1-unit cohort (`n = 89`):** verified diversion more than doubled (**`52.3%` vs `19.1%`**) and combined impact jumped (**`59.1%` vs `25.8%`**), motivating the `>=2` unit requirement for city/general flank pins.

### 2. Coupled 2×2 Paired Discovery Evaluation (`32` games, seeds `2200101..2200132`, 6p random-all-factions Hard, `0` panics)

| Arm (`allied_pinning`) | Diverged vs `00` | Dead Turns (mean / `>=30t`) | 2nd-Enemy Lag (med / `<=20t` / never) | `coalition_fought` | `leader_fought` | `leader_city_loss` | `city_strike_losses` | Facing 2 / 3+ Lose City |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`00` (`0`, off)** | — | `25.6` / `31%` | `35t` / `32%` / `6%` | `42.8/g` | `42.3/g` | `1.25/g` | `90.06/g` | `35%` / `64%` |
| **`10` (`1`, Part A only)** | `23/32` | `24.8` / `31%` | `35t` / `31%` / `6%` | `42.3/g` | `40.8/g` | `1.12/g` | `84.66/g` | `31%` / `42%` |
| **`01` (`2`, Part B only)** | `10/32` | `24.4` / `28%` | `35t` / `35%` / `3%` | `40.7/g` | `40.1/g` | `1.47/g` | `87.16/g` | `31%` / `61%` |
| **`11` (`3`, full coupled)** | `26/32` | **`20.9` / `22%`** | **`30t` / `41%` / `0%`** | `40.6/g` | `39.5/g` | `1.06/g` | **`81.88/g`** | `23%` / `49%` |

- **Where coupled `11` is strictly best across all four arms (32-game discovery sample):**
  - **Dead turns:** mean `20.9` (`-4.7t` vs `00`; vs `24.8` in `10` and `24.4` in `01`) and `>=30t` share `22%` (`-9 pp` vs `00`).
  - **Second-enemy lag:** median `30t` (`-5t`), within 20t `41%` (`+9 pp`), and `0%` never (vs `35t` across `00`, `10`, and `01`).
  - **City-fire safety (`city_strike_losses`):** `81.88/g` (`-8.18/g` vs `00`, vs `84.66/g` in `10` and `87.16/g` in `01`).
  - **Direct 32-game H2H (`11` vs `10`, `96` vs `96` seats):** `11` cut eliminations `17 -> 12` (`-5`) and raised mean final VP `6.25 -> 6.39` (`+0.14`, end cities `6.92 -> 6.95`; game wins `13–19`, within noise on `n = 32`).
- **Honest tradeoffs observed on this 32-game sample:** `coalition_fought` (`42.8 -> 40.6/g`), `leader_fought` (`42.3 -> 39.5/g`), `leader_city_loss` (`1.25 -> 1.06/g`; `01` was highest at `1.47/g`), and facing-2/3+ city loss (`35% -> 23%` / `64% -> 49%`) were lower in `11` than in `00`. Median wall time stayed flat (`18,154 ms -> 17,839 ms`, `0` panics).

### 3. Apples-to-Apples 6-Game Merge-Base Chronicle Check (`e19c0a002`, `RULES_VERSION = 196`, seeds `2100001..2100006`)

Comparing `allied_pinning = 0` vs `3` on the exact same merge base (`0` panics; `1` of `6` seeds — `2100005` — diverged after Fix 1 kept home garrisons home):
- **Leader & coalition fight turns:** `leader_at_war_turns 42.83 -> 47.17/g`, `leader_fought_turns 36.50 -> 39.83/g`, `coalition_fought_turns 36.50 -> 39.83/g`, `leader_city_loss_turns 0.00 -> 0.00/g`, `VP holds broken 0/6 -> 0/6`.
- **Chronicle diplomacy counts:** `joint_wars_secondary_helped 28/38 -> 28/38`, `next_turn_coalition_exits 26 -> 25`, `separate_peaces_collapsing 5 -> 3`, `separate_peaces_fought 24 -> 26`, `betrayals 1 -> 1`; on the single longer diverged seed (`2100005`, `225t -> 256t`), `blink_wars_le4t` moved `39 -> 43`, `alliance_flickers_le5t 2 -> 3`, `separate_peaces_early_abandon 4 -> 6`, and `zero_dmg_paid_peaces 9 -> 11` (Lane 1/2 scope).

### 4. Mixed-Table 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H (`ai-bench.yml`)

- **Run:** [`52615462088`](https://github.com/samcorcos/legatum/actions/runs/52615462088) (`2,400` games [`2,399` decided, `1` draw], `1,200` fresh paired seeds `2231001..2232200`, `20` shards × `60` games, `players=6`, `--random-all-factions`, Hard, `0` panics; Half A `b76619859eec85a904cb959a21997b6d64576305` [7 ON / 6 OFF] vs Half B `b1a18c3667ec394b105e6383fcded0d4c7c0f08b` [6 ON / 7 OFF]; temporary scratch branches deleted after run).
- **Headline (Strength Gate: 95% CI lower bound `> -1.50 pp/seat` -> PASS):**
  - **ON (`allied_pinning = 3`):** `1,197/2,399` (`49.90%` game share) | `1,197/7,200` (`16.62%/seat`, Wilson 95% CI `[15.78%, 17.50%]`)
  - **OFF (`allied_pinning = 0`):** `1,202/2,399` (`50.10%` game share) | `1,202/7,200` (`16.69%/seat`, Wilson 95% CI `[15.85%, 17.57%]`)
  - **Exact paired seed-level outcomes (`+1` ON 2–0 / `0` split 1–1 / `-1` OFF 0–2):** `115 / 968 / 117` (exact two-sided McNemar `p = 0.9477`)
  - **Paired delta:** **`-0.07 pp/seat`** (`SE = 0.42 pp/seat`), **paired 95% CI `[-0.90, +0.76] pp/seat`**, **bootstrap 95% CI `[-0.90, +0.75] pp/seat`** (both lower bounds clear `> -1.50 pp/seat` by `+0.60 pp/seat`).
  - **VP & survival:** mean final VP `6.345` ON vs `6.341` OFF (`+0.005`); eliminations `994/7,200 (13.81%)` ON vs `966/7,200 (13.42%)` OFF (`+28`).
  - **Per-faction spread:** `5/13` positive (Switzerland `+3.4 pp` [`p = 0.049`], Rome `+2.2 pp`, Sparta `+0.7 pp`, India `+0.2 pp`, Mongols `+0.2 pp`); `8/13` negative (Byzantium `-3.3 pp` [`p = 0.038`], Germany `-1.4 pp`, Egypt `-0.9 pp`, Russia `-0.7 pp`, Aztecs `-0.6 pp`, Celts `-0.4 pp`, Inca `-0.3 pp`, Athens `-0.2 pp`; none significant after 13-way correction).

### 5. Public Human Gate (`tools/sim/human_bench.py run --mode all`)

- **Comparison:** exact-head `fccb6cf83` (`allied_pinning = 0` vs `3`, 3/3 parts: `proxy`, `checkpoints`, `replay`; `Split: all`; `Smoke: no`).
- **Result: `Gate: PASS`** (`0` panics, `0` stalls):
  - **Proxy (`16/16`, 6p random full roster):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival rate `6/16 (37.5%) -> 6/16 (37.5%)`, **median Hard win turn `T247 -> T233.5`** (`avg 256.9 -> 234.7`).
  - **Checkpoints (`14/14`, `224` runs):** pooled `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `train 86/176 -> 86/176`, `defense 89.6% -> 89.6%`, `aztecs-hold-chalco-texcoco +3.8`, all 13 other checkpoints `+0.0`).
  - **Replay (`4` games, `256` runs):** `0` regressions (`pooled all hybrid conquest 0.0 -> 0.0`, `hybrid counter 39.1 -> 39.1`, `storm conquest 62.1 -> 62.1`, `storm counter 30.9 -> 31.2 [+0.4 pp]`, `race cities 4.0 -> 4.0`; `held_out rome-3` `+0.0` on all 5 metrics).

## Pin & Determinism Impact

- `crates/sim/tests/pins.json`: Easy/Normal `default_ai_tapes` **unchanged** (`default_ai_tapes_are_pinned` and all `12/12` `determinism` tests pass unchanged); Hard-only `scripted_hard_city_fire_tape` refreshed (`222413629244491946 -> 14361823980976632` via `tools/sim/repin.sh`, verified with `cargo test --release -p legatum-sim --bin legatum-sim`, `143/143` passed).
