# Anti-Blink-War `dogpile_peace` Guard, Role-Aware Fresh-War Commitment & Deterministic Coalition/Victory-Hold Peace Guard

Date: 2026-12-30  
Issue: [#3937](https://github.com/samcorcos/legatum/issues/3937)  
Mode A Design Review: Opus 5.6 amended review summarized on [#3937](https://github.com/samcorcos/legatum/issues/3937) (at `origin/master` `24c81de54`; initial 2×2/H2H/`human_bench` verified on `e830596eb`; rebased and 60-game behavior benchmark verified on `9040a53f4`)

## Root Cause Found in Mode A Review

Replaying the six fresh Round 1 games (`2200201..2200206`) during Mode A design review, Claude Opus 5.6 established that **48 of 77 Peace agreements signed at war age `<= 4` turns (62%)** were already refused by `crates/ai/src/diplomacy.rs` and then overridden into free Accepts by Layer 1's `dogpile_peace` override in `crates/ai/src/search/win_plan.rs::refine_diplomacy` (including all 4 Inca→Byzantium 2-turn wars in `2200203`, where Byzantium's defensive ally automatically joined and made Inca face 2 enemy teams on turn 1 of its own war). Of the remaining 29 Peaces that `diplomacy.rs` accepted on score, `settle_pull` (`"settle to face the leader"`, `+30`) fired in **27 of 29** cases, and `plan_peace`'s `floor.max(sum)` erased ordinary negative Peace terms. Separately, Peace refusal against coalition targets and Victory Holders relied on `runaway_refuses_peace` -> `wary_draw` (which re-rolls every 8 turns and allowed `2200205` T256 Peace with a leader/holder).

## Mechanism (100% AI-Only; Zero `crates/core` Edits)

1. **Fresh-War `dogpile_peace` Override Guard (`crates/ai/src/search/win_plan.rs::refine_diplomacy`):**
   - Right after `proposer_vp_threat` (which already protects all `VictoryHold`, near-VP, and `pact.target` proposers), skips overriding a declined Peace when:
     - `war_age < FRESH_WAR_TURNS` (`5`), AND
     - `r.declarers.contains(&view.team)` (we declared the war or voluntarily joined via Call to Arms or launched Coalition Pact — victims and defensive auto-joiners keep the override), AND
     - none of `byz_cap_threatened`, `ctx.my_hold`, or `own_cap_collapsing` is true.

2. **Role-Aware `"fresh war"` Commitment Penalty & `settle_pull` Gate (`crates/ai/src/diplomacy.rs`):**
   - `fresh_war_peace_penalty` (Hard only): applies `-25` at `age <= 2`, `-15` at `age 3`, `-10` at `age 4`, and `0` at `age >= 5` ONLY when `chose_fresh_war(other)` is true (`r.declarers.contains(&v.team)` and `age < 5`). Victims and defensive auto-joiners are never penalized.
   - Exempts `endangered_by(other)`, `severe_war_reversal(other)`, `collapsing()`, `city_falling_to(other)`, `own_hold`, `rome_walled_peace` / `rome_walled_no_siege_peace`, and `coalition_disengage`.
   - Applied **outside** `plan_peace`'s `floor.max(sum)` so a Peace plan cannot erase commitment on a war we chose; `mission_peace` (`+60`) is also applied outside `floor.max(sum)` so an active Peace mission cleanly beats `-25..-10`. Magnitude `-25` at `age <= 2` allows real extortion tribute (`TRIBUTE_MAX = 250`, `+25` score) to clear.
   - Gates `settle_pull` (`"settle to face the leader"`) to return `None` during fresh wars we chose (`chose_fresh_war(enemy) && !collapsing()`).
   - Keeps `("separate alliance peace", +15)` untouched so a side facing an enemy alliance can still peel one enemy off.

3. **Deterministic Public Coalition Pact / Victory-Hold Peace Guard (`crates/ai/src/{runaway,diplomacy,settlement}.rs`):**
   - `coalition_pact_or_hold_active` / `coalition_pact_or_hold_refuses_peace` (Hard only, gated on `runaway_coalition` bit 1; never calls seeded `wary_draw`): reads strictly public `PlayerView` fields (`pact.target`, `pact.launched`, `victory_hold`, war `effective_turn`) and refuses Peace against a launched coalition `pact.target` for `< 8` turns (`LAUNCHED_PACT_MIN_WAR_TURNS`) and throughout any active rival `VictoryHold`, escaping only on `city_falling_to(against)` or `collapsing()` in standard games, or `team_collapsing()` across all Limited Wars Peace paths (so ordinary Peace offers, quotes, and empty-claims fallbacks count teammates' cities and defenders consistently with `settlement_vetoed`).
   - Wired into `wants_peace_why` (`"coalition pact or victory hold"`), `treaty_score_with_veto` (`Err(TreatyVeto::Private)`), and `response_base_score` (`Err(TreatyVeto::Private)`), **taking precedence over `rome_walled_peace` and `rome_walled_no_siege_peace`** (preserving the walled opening exit for ordinary non-pact/non-Hold wars) so outgoing offers, incoming proposals, and `suggest_deal_gold*` quotes all refuse consistently across all Gold and GPT terms (no bribery bypass and zero `FRESH_PEACE_SCORE_GRACE` mismatch).
   - Under Limited Wars, `settlement.rs::settlement_vetoed` applies `coalition_pact_or_hold_active` where `team_collapsing()` can lift the launched-pact check, while the separate `rival_hold_of` check at `settlement.rs:476` still vetoes city settlements even under team collapse, and core's forced weariness Peace is preserved.

## Pillar 5 (Fog of War & Deal Quote Integrity) Audit

- All new guards read strictly `PlayerView` public facts (`Relation::{state, effective_turn, declarers}`, `pact::{target, launched}`, `standings[].victory_hold`) or existing `PlayerView`-only Peace-safety predicates (`endangered_by`, `collapsing`, `team_collapsing`, `city_falling_to`), and never emit a typed refusal reason leaking private plans (`DealSuggestion::Refused { reason: None }`).
- `fresh_war_peace_penalty` is constant in Gold and monotonically less negative as war age increases (`-25 -> -15 -> -10 -> 0`); `settle_pull` and `coalition_pact_or_hold_refuses_peace` likewise only relax as war age increases.
- Quote monotonicity & survival are verified on two separate layers:
  - **Exhaustive unit deal-scorer sweep (`crates/ai/src/diplomacy.rs`):** checks every integer Gold value in `-999..=999` through `deal_response_with_veto` with `0` accept-to-refuse reversals.
  - **Sampled live brain sweep & unconditional T+1 survival (`crates/ai/tests/diplomacy.rs`):** sweeps boundaries (`-999`, `0`, `999`), multiples of `50`, and `±5` Gold around the quote through full `ScriptedBrain::orders` + `SearchConfig::fast_hard()` with `0` reversals; asserts an affordable positive quote `q > 0` matches the live scan's first accepted Gold, is accepted on Turn `T+1` when submitted via `resolve_turn`, and is explicitly declined on a parallel `0`-Gold Turn `T+1` submission while the fresh-war penalty binds.

## Verification & Benchmarks

### 1. 60-Game Paired Behavior Run (`2240001..2240060`, rebased on `origin/master` `9040a53f4`, 6p Hard `--random-all-factions`, Fast Hard, `0` panics)

Both arms (`base` = `origin/master` `9040a53f4`, `cand` = final PR head) were evaluated together in **one** `python3 tools/sim/diplomacy_metrics.py --arm base ... --arm cand ...` invocation (per Loop 3 steps 5–6), plus frozen Peace-age buckets (measured on exact `relation.effective_turn` war durations, excluding elimination-ended wars) and composite war response from replay chronicles:

| Metric (`60` paired games, `2240001..2240060`) | Base (`9040a53f4`) | Candidate | Delta |
|---|---:|---:|---:|
| Panics | 0 | 0 | 0 |
| Avg turns / median length (`diplomacy_metrics.py`) | `274.40` / `266` | `269.07` / `264` | `-5.33` / `-2t` |
| Wars started | `2,113` (`35.22/g`) | `1,867` (`31.12/g`) | `-246` (`-11.6%`) |
| Peaces signed (both sides alive) | `1,837` (`30.62/g`) | `1,583` (`26.38/g`) | `-254` (`-13.8%`) |
| **Peaces `<= 2t`** | `56` (`0.93/g`) | **`16` (`0.27/g`)** | **`-40` (`-71.4%`)** |
| **Peaces `<= 4t` (free / paid)** | `586` (`9.77/g`, `388 / 198`) | **`159` (`2.65/g`, `83 / 76`)** | **`-427` (`-72.9%`; free `-78.6%`, paid `-61.6%`)** |
| **Peaces `5–8t`** | `263` (`4.38/g`) | `336` (`5.60/g`) | **`+73` (`+1.22/g`, clears `<= +1.5/g`)** |
| **Combined Peaces `<= 8t`** | `849` (`14.15/g`) | **`495` (`8.25/g`)** | **`-354` (`-41.7%`)** |
| Peaces `> 8t` | `988` (`16.47/g`) | `1,088` (`18.13/g`) | `+100` (`+10.1%`) |
| Re-declares `<= 15t` | `367` (`6.12/g`) | **`275` (`4.58/g`)** | **`-92` (`-25.1%`)** |
| Launched-pact Peace `< 8t` | `66` | **`15`** | **`-51` (`-77.3%`)** |
| Peace with either side on `VictoryHold` | `16` | `24` | `+8` (see note below) |
| Zero-damage paid Peaces | `19` | `14` | `-5` (`-26.3%`) |
| Declarer cities lost (share of total captures) | `312 / 981` (`31.8%`) | `392 / 1,196` (`32.8%`) | `+80` (`+1.0 pp` share) |
| Ended wars with composite war effort (battle/cap/pillage) | `1,550 / 1,837` (`84.4%`) | **`1,370 / 1,583` (`86.5%`)** | **`+2.1 pp`** |
| Ended wars with city capture | `480 / 1,837` (`26.1%`) | **`561 / 1,583` (`35.4%`)** | **`+9.3 pp`** |
| Composite war response: battles / unit dmg / city dmg / pillages per game | `865.0` / `44,251` / `11,241` / `10.38` | `889.3` / `46,069` / `13,050` / `8.72` | `+2.8%` / `+4.1%` / `+16.1%` / `-16.0%` |

**Combined `diplomacy_metrics.py` (`60` paired games, one invocation, refitted 5-fold predictor):**
- **Median game length:** `266 -> 264` (`-2t`)
- **Second-enemy lag:** **`median 30t -> 20t` (`-10t` faster)**; `within 20t: 44% -> 53%` (`+9 pp`); `never: 0% -> 2%`
- **War scale:** facing 2 enemy teams `lose a city 39% -> 36%` (`n = 177 -> 186`, `cities x1.00 -> x1.00`); facing 3+ `49% -> 49%` (`n = 73 -> 67`, `x1.00 -> x1.00`); eliminated before T100 `0.20 -> 0.22/g`; `13` factions won in both arms
- **Honest tradeoffs on `60` paired games:**
  - **Dead turns** rose `median 0 -> 8`, `mean 15.4 -> 24.5` (`+9.1t`, `30+: 23% -> 30%`; paired `15` fewer vs `25` more), and `favourite converts` rose `40% -> 57%` (`decided turn median 258 -> 246`).
  - **Peace with either side on `VictoryHold`** counted `16 -> 24` when counting both holder-accepted pre-hold proposals and collapsing-rival escapes (`city_falling_to` / `collapsing()`): the guard prevents a non-collapsing rival from proposing or accepting Peace against an active `VictoryHold`, whereas a holder (`own_hold` / `ctx.my_hold`) may still accept an open pre-hold proposal and a collapsing rival retains its escape hatch.
  - **Declarer cities lost** rose `312 -> 392` alongside a `+21.9%` rise in total city captures (`981 -> 1,196`), keeping the declarer share of captured cities flat (`31.8% -> 32.8%`).

### 2. 2×2 Discovery Ablation (`24` paired seeds `2240001..2240024` on `e830596eb`, 6p Hard `--random-all-factions`, Fast Hard)

| Arm | Avg Turns | Wars/g | Peaces/g | Peaces `<= 2t` (/g) | Peaces `<= 4t` (/g) [Δ vs `00`] | Free / Paid `<= 4t` | Peaces `5–8t` (/g) [Δ vs `00`] | Re-declares `<= 15t` (/g) | Launched Pact Peace `< 8t` | Victory-Hold Peace | Declarer Cities Lost (share of total caps) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`00` (baseline `e830596eb`)** | 279.0 | 36.04 | 31.21 | 25 (`1.04/g`) | 250 (`10.42/g`) | 186 / 64 | 99 (`4.12/g`) | 182 (`7.58/g`) | 39 | 8 | 129 / 400 (`32.2%`) |
| **`10` (`dogpile_peace` guard only)** | 289.6 | 37.62 | 32.83 | 18 (`0.75/g`) | 201 (`8.38/g`, `-19.6%`) | 142 / 59 | 116 (`4.83/g`, `+0.71/g`) | 174 (`7.25/g`) | 53 | 13 | 134 / 460 (`29.1%`) |
| **`01` (fresh-war + pact/hold guard only)** | 284.0 | 35.04 | 30.46 | 8 (`0.33/g`) | 179 (`7.46/g`, `-28.4%`) | 112 / 67 | 114 (`4.75/g`, `+0.62/g`) | 172 (`7.17/g`) | 9 | 12 | 171 / 489 (`35.0%`) |
| **`11` (both coupled)** | **276.3** | **32.75** | **27.67** | **7 (`0.29/g`, `-72.0%`)** | **72 (`3.00/g`, `-71.2%`)** | **43 / 29** | **139 (`5.79/g`, `+1.67/g`)** | **145 (`6.04/g`, `-20.3%`)** | **5 (`-87.2%`)** | **3 (`-62.5%`)** | **163 / 491 (`33.2%`)** |

**Super-additive coupling:** Neither half alone clears the `>= 50%` reduction target (`10`: `-19.6%` because `diplomacy.rs` still accepted via `settle_pull`/`plan_peace`; `01`: `-28.4%` because `win_plan.rs::dogpile_peace` overrode declines back into free Accepts). Coupled `11` cuts `<= 4t` Peaces by **`-71.2%`** (`250 -> 72`), combined `<= 8t` Peaces from `349 -> 211` (`-39.5%`), `<= 2t` Peaces by **`-72.0%`**, and `< 8t` launched-pact Peaces by **`-87.2%`** (`39 -> 5`). On the 24-seed discovery batch `5–8t` Peaces rose `+1.67/g` (`4.12 -> 5.79/g`); on the full 60-seed paired run above (`2240001..2240060` on `9040a53f4`), `5–8t` rose `+1.22/g` (`4.38 -> 5.60/g`), clearing `<= +1.5/g`.

### 3. 6-Game Chronicle Check (`2200201..2200206`)

On `origin/master` `9040a53f4` (exact `effective_turn` war durations): `<= 4t` Peaces fell `62 -> 16` (`10.33 -> 2.67/g`, **`-74.2%`**; free `43 -> 3` **`-93.0%`**, paid `19 -> 13`), `<= 2t` fell `6 -> 1` (`-83.3%`), `5–8t` rose `+0.83/g` (`26 -> 31`), combined `<= 8t` fell `88 -> 47` (`-46.6%`), re-declares `<= 15t` fell `46 -> 36` (`-21.7%`), launched-pact `< 8t` fell `8 -> 1` (`-87.5%`), Victory-Hold Peace fell `3 -> 0`, ended wars with composite war effort rose `80.7% -> 90.7%`, and avg turns fell `274.7 -> 267.2`. Earlier on `e830596eb`, `<= 4t` Peaces fell `69 -> 15` (`-78.3%`, free `55 -> 5` `-90.9%`), `5–8t` rose `+0.33/g` (`24 -> 26`), launched-pact `< 8t` fell `15 -> 1`, and `Inca <-> Byzantium <= 4t` in `2200203` fell `5 -> 0`.

### 4. Fresh 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H on GitHub Actions (`ai-bench.yml`)

Measured on `e830596eb` prior to the narrow Round 1 review fixes (pact/Hold precedence over Rome/Sparta walled opening + Limited Wars voluntary settlements, neither of which moved `scripted_hard_city_fire_tape` on `e830596eb` or `9040a53f4`):

- **Actions Run:** [`52650158698`](https://github.com/samcorcos/legatum/actions/runs/52650158698) (`20/20` shards × `60` games = `1,200` paired seeds `2241001..2242200`, `2,400` total games, `6p` `--random-all-factions`, `--difficulty hard`, Deals + Industry + Missions, `0` panics).
- **Temporary scratch swap SHAs (deleted remotely & locally):** Arm A (`e5eb8645e884acf797041ffc2d481dcdce4e6683`, 7 factions ON: Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta; 6 OFF) vs Arm B (`3bc30b784eb7f8a192a5b6e2a7cf976e25a3413c`, swapped).
- **Headline (`ci_lo > -1.50 pp/seat` gate: PASS):**
  - **ON:** `1,186/7,200` (`16.47%/seat`), elims `1,051` (`14.60%`), mean VP `6.270`
  - **OFF:** `1,214/7,200` (`16.86%/seat`), elims `1,021` (`14.18%`), mean VP `6.285`
  - **Paired seed-level delta:** **`-0.389 pp/seat`**, `SE = 0.514`, **95% CI `[-1.396, +0.618] pp/seat`** (strictly above `-1.50 pp/seat`)
  - **Seed pairs ON>OFF / ties / OFF>ON:** `164 / 858 / 178` (exact two-sided McNemar `p = 0.4821`)
- **Per-faction table (`3` positive, `1` tied, `9` negative, `0` significant regressions):**

| Faction | Observed Seats (ON/OFF) | OFF Wins (WR) | ON Wins (WR) | Delta (pp) |
|---|---:|---:|---:|---:|
| Athens | 560 | 106/560 (18.9%) | 101/560 (18.0%) | -0.9 |
| Aztecs | 544 | 57/544 (10.5%) | 52/544 (9.6%) | -0.9 |
| Byzantium | 550 | 81/550 (14.7%) | 79/550 (14.4%) | -0.4 |
| Celts | 572 | 90/572 (15.7%) | 80/572 (14.0%) | -1.7 |
| Egypt | 543 | 146/543 (26.9%) | 136/543 (25.0%) | -1.8 |
| Germany | 537 | 154/537 (28.7%) | 139/537 (25.9%) | -2.8 |
| Inca | 548 | 99/548 (18.1%) | 99/548 (18.1%) | +0.0 |
| India | 568 | 41/568 (7.2%) | 55/568 (9.7%) | +2.5 |
| Mongols | 570 | 75/570 (13.2%) | 72/570 (12.6%) | -0.5 |
| Rome | 554 | 95/554 (17.1%) | 93/554 (16.8%) | -0.4 |
| Russia | 555 | 110/555 (19.8%) | 118/555 (21.3%) | +1.4 |
| Sparta | 538 | 27/538 (5.0%) | 32/538 (5.9%) | +0.9 |
| Switzerland | 561 | 133/561 (23.7%) | 130/561 (23.2%) | -0.5 |

### 5. Public Human Gate (`tools/sim/human_bench.py run --mode all`)

Paired exact merge-base `e830596eb` vs candidate (`3/3` parts: `proxy`, `checkpoints`, `replay`; `Split: all`; `Smoke: no`): **`Gate: PASS`**

- **Proxy (`16/16`, seeds `1..16`, 6p `--random-all-factions`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win `0/16 -> 0/16`, Proxy survival `18.8% -> 31.2%`, median Hard win `T242 -> T247.5`, `0` panics / `0` stalls.
- **Checkpoints (`14/14`, `224` runs):** `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `defense 89.6% -> 89.6%`, `aztecs-hold-chalco-texcoco +2.5` score).
- **Replay (`4` games, `256` runs):** `0` regressions (`pooled all hybrid conquest 0.0 -> 0.0`, `hybrid counter 38.3 -> 38.3`, `storm conquest 62.1 -> 62.1`, `storm counter 31.6 -> 32.0 [+0.4]`, `race cities 4.0 -> 4.1 [+0.1]`; `held_out rome-3 storm counter 18.8 -> 20.3 [+1.6]`; `inca-1 race cities 1.9 -> 2.1 [+0.3]`).

### 6. Unit, Integration, Determinism & Pin Checks (rebased on `9c5b46bc6`)

- `cargo fmt --all --check`: **PASS**
- `cargo clippy -p legatum-ai --all-targets -- -D warnings`: **PASS** (`0` warnings)
- `cargo test --release -p legatum-ai`: **PASS** (`1,332` passed / `3` ignored unit tests including `rome_walled_opening_defers_to_launched_pact_refusal_across_offer_quote_and_reply`, `38/38` `tests/diplomacy.rs`, `29/29` `tests/limited_wars.rs` including `launched_pact_refuses_voluntary_limited_wars_settlement_on_missed_draw_and_keeps_forced_peace` and `launched_pact_uses_team_defenders_across_all_limited_wars_peace_paths`, `7/7` `tests/deals.rs`)
- `cargo test --release -p legatum-sim --test determinism` (`12/12` pass) and `cargo test --release -p legatum-sim --bin legatum-sim` (`144/144` pass): all 3 Easy/Normal `default_ai_tapes` and all 9 determinism fixture tapes unchanged; Hard-only `scripted_hard_city_fire_tape` refreshed on `9c5b46bc6` (`1493994880331772573 -> 8802626896107410353`, after matching `9849949141371501097` across `e830596eb` and `9040a53f4`).
- `python3 tools/gates/check.py HEAD --base origin/master --checks-only --skip art`: **PASS**.

