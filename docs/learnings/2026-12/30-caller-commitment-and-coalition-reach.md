# Caller Non-Abandonment & Reachable Late Coalition Pledges / Offensive Calls (D3 + D4)

Date: 2026-12-30  
Issue: [#3937](https://github.com/samcorcos/legatum/issues/3937)  
Mode A Design Review: Astra Mode A amended review summarized on [#3937](https://github.com/samcorcos/legatum/issues/3937) (Phase 1 exact replays and 2×2 ablations run on `ff30d0c3bb`; Phase 2 `human_bench`, 60-game `diplomacy_metrics.py`, and 1,200-seed Actions H2H were run on `dd1039c1da` vs `4cbecb0c58` before the `settle_pull` survival-escape fix and `#4187`; branch rebased cleanly onto `c19aaa3b1d` including `#4261`, `#4248`, and `#4187`)

## Root Causes

1. **Same-boundary caller abandonment (`2200303` T150–151, Russia–Sparta vs Germany):** On planning turn 150, Russia accepted Sparta's Alliance (`ProposalId(132)`, which raised `CallToArms` `133` vs Germany on T151) and in the same `plan_diplomacy()` turn emitted `ProposeTreaty { to: Germany, kind: Peace }` (`ProposalId(136)`). On T151, `resolve_boundary` resolved Call `133` before Peace `136`, pulling Sparta into war with Germany on the exact turn Russia exited. Separately, once a direct ally joined our war, an older war (`war_age >= 5`) had no fresh-war commitment window preventing the caller from immediately peacing out and stranding the ally.
2. **Unreachable post-launch coalition joins (`2200304` T228–229 Mongols, `2200302` T229–230 India) and unreachable offensive Calls to Arms:** `runaway.rs::coalition_pledge` allowed an AI across the map with zero land or air strike reach to pledge into an already-launched coalition pact (or a Victory Hold pact that already had a standing member), immediately starting a zero-damage phony war without adding any launch capacity. Similarly, `plan_diplomacy`'s `v.diplomacy.calls` loop could accept offensive Calls to Arms against enemies the AI could not reach with ground combat units or strike aircraft.

## Mechanism (100% AI-Only; Hard Only; Zero `crates/core` Edits)

All changes live in `crates/ai/src/{diplomacy,runaway,search/win_plan}.rs` (plus tests in `crates/ai/tests/diplomacy.rs` and the Hard-only `scripted_hard_city_fire_tape` hash in `crates/sim/tests/pins.json`). Easy and Normal `default_ai_tapes` and all 9 determinism fixtures are unchanged.

1. **D3a — Outgoing AI Trap-Alliance Guard (`crates/ai/src/diplomacy.rs::trap_alliance_offer`):**
   - Runs ONLY when emitting outgoing AI Alliance proposals in `plan_diplomacy` (never touches incoming human Alliance replies or `suggest_deal_gold*` quotes).
   - Inspects both `action.new_wars` and `action.calls` filtered to `w.team == to`, skipping the outgoing Alliance offer if any non-Victory-Holder, non-`pact.target` enemy is already in `peace_now`, has an open outgoing Peace proposal, or satisfies `!recently_refused(v, enemy, TreatyKind::Peace) && wants_peace(enemy) && treaty_score(enemy, TreatyKind::Peace) >= 0`.
   - Checking `!recently_refused(v, enemy, Peace)` prevents false-positive suppression when the enemy already refused our Peace offer and we legitimately need a defensive ally (verified against `germany_185_builds_a_fighter_before_owning_a_bomber`).

2. **D3b — Same-Boundary Pending Call / Accepted-Alliance Guard & Non-Stacking `war_id`-Matched Caller Commitment (`crates/ai/src/{diplomacy,search/win_plan}.rs`):**
   - `accepted_alliance_call_enemies` in `plan_diplomacy`: blocks same-turn outgoing `ProposeTreaty(Peace)` against any enemy that an Alliance we accepted this turn will pull or call our new ally into (outside `caller_commitment_exempt`).
   - `pending_outgoing_call_in(v, against)`: reconstructs open outgoing `CallToArms` windows strictly from public `PlayerView` `relations` (a living direct ally whose Alliance took effect after our war within `CALL_WINDOW_TURNS`, or our war declared while allied within `CALL_WINDOW_TURNS`) plus open outgoing Alliance proposals in `v.diplomacy.proposals` that would pull/call that partner into our war. Wired into `wants_peace_why` on Hard (`(false, "pending ally call")`, outside `caller_commitment_exempt`).
   - `ally_recently_joined_age_in(v, against)`: finds the **earliest** `ally_war.effective_turn` across living direct allies fighting `against` with matching nonempty `ally_war.war_id == own_war.war_id && ally_war.war_id.is_some()` and `ally_war.effective_turn >= own_war.effective_turn`. Returns `Some(join_age)` while `join_age < FRESH_WAR_TURNS (5)` — capping caller commitment to a single 4-turn grace window on that `war_id` so successive allies joining later cannot renew it indefinitely.
   - `caller_commitment_active(v, against)` (`pending_outgoing_call_in || ally_recently_joined_age_in.is_some()`) feeds:
     - `fresh_war_peace_penalty`: non-stacking `own_pen.min(caller_pen)` (`-25` at `<= 2`, `-15` at `3`, `-10` at `4`, `0` at `>= 5`), exempting `caller_commitment_exempt` (`disengage_coalition`, `endangered_by`, `severe_war_reversal`, `collapsing`, `city_falling_to`, `own_hold`, `rome_walled_peace`, `rome_walled_no_siege_peace`).
     - `settle_pull`: suppresses `settle_for_runaway` when `(chose_fresh_war(enemy) && !collapsing()) || (caller_commitment_active(v, enemy) && !caller_commitment_exempt(enemy, coalition_disengage(v, enemy)))`, so an endangered empire keeps `settle_pull` when a direct ally just joined.
     - `win_plan::refine_diplomacy` (`dogpile_peace` guard): preserves `byz_cap_threatened`, `ctx.my_hold`, and `own_cap_collapsing` escapes.

3. **D4a — Strike-Reach Predicate (`crates/ai/src/diplomacy.rs::can_strike_war_target`):**
   - Requires `#4157`-safe contact (`v.diplomacy.met.contains(&enemy)` or a visible enemy city/unit), AND either:
     - a non-Scout military unit with a valid `movement_path` to a known enemy city under projected War borders, OR
     - an own-team strike aircraft in `v.aircraft` matching `crates/core/src/rules/air.rs:406` parity (`stats.ranged > 0`, owned base city, `dist >= 1 && (has_unlimited_air_range || dist <= stats.range)`, targeting a visible enemy city or visible enemy military unit).

4. **D4b — Reachable Late Coalition Pledges (`crates/ai/src/runaway.rs::coalition_pledge`):**
   - Hard-only, placed after the Limited Wars `conquest && neighbour` branch.
   - Suppresses unreachable new joiners (`!v.teams_at_war(v.team, pact.target) && !self.can_strike_war_target(pact.target)`) ONLY when `pact.launched.is_some()` OR (`rival_hold_of(v, pact.target).is_some() && has_standing_member`), where `has_standing_member` checks `pact.parts.iter().any(|p| p.counted)` (falling back to `!pact.members.is_empty()` when `parts` is empty).
   - Preserves pre-launch pledges (which count toward launching the pact), already-warring members, and a 0-standing-member Victory Hold.

5. **D4c — Reachable Offensive Calls to Arms (`crates/ai/src/diplomacy.rs::plan_diplomacy`):**
   - At `plan_diplomacy`'s `v.diplomacy.calls` loop ONLY (NOT `join_war_value`, so Alliance scoring is unaffected), requires `self.can_strike_war_target(call.target)` on Hard to accept an offensive Call to Arms.

## Pillar 5 (Fog of War & Deal Quote Integrity) Audit

- All new guards read strictly `PlayerView` public facts (`diplomacy.relations`, `diplomacy.proposals`, `diplomacy.met`, `diplomacy.pact`, `standings[].victory_hold`, own `aircraft`, visible enemy cities/units, and explored passable paths).
- Outgoing `trap_alliance_offer` runs exclusively in `plan_diplomacy` for outgoing AI Alliance offers and never runs on incoming human Alliance replies or `suggest_deal_gold*` quotes (verified directly by `outgoing_trap_alliance_guard_covers_new_wars_and_calls_while_pillar5_keeps_incoming_quotes_untouched`).
- `can_strike_war_target` checks `v.diplomacy.met` or visible enemy cities/units first (`#4157` fog safety) and checks `v.aircraft` targets strictly against visible enemy cities and visible enemy military units (`air.rs` parity).

## Verification & Benchmarks

> **Benchmark scope note:** The paired 60-game `diplomacy_metrics.py` + behavior run, 1,200-seed (`2,400`-game) Actions half-roster swap H2H (`52731693795`), and `human_bench.py run --mode all` were measured on `dd1039c1da` vs `4cbecb0c58` before the narrow `settle_pull` `caller_commitment_exempt` survival-escape fix and before `#4187` (`c19aaa3b1d`) merged. Full Rust unit/integration/determinism/pin suites and mutation checks were verified on the final rebased head (`c19aaa3b1d`).

### 1. Exact Saved-State Replay Check (all three replays matched)

Verified directly on the three saved discovery states (`ff30d0c3bb`):
- **`2200303` T150 P3 (Russia):** `D3=0` accepted Sparta Alliance (`ProposalId(132)`) AND emitted `ProposeTreaty { to: TeamId(0), kind: Peace }` in the same turn; `D3=1` accepted Sparta Alliance ONLY (no Peace offer to Germany).
- **`2200304` T228 P2 (Mongols):** `D4=0` emitted `[Coalition { against: TeamId(0), join: true }]`; `D4=1` emitted `[]`.
- **`2200302` T229 P4 (India):** `D4=0` emitted `[Coalition { against: TeamId(2), join: true }]`; `D4=1` emitted `[]`.

### 2. Phase 1 — 2×2 Ablation (`00`, `D3`, `D4`, `D3+D4`)

Measured on `ff30d0c3bb` (6p Hard `--random-all-factions`, Standard+Industry+Missions+Deals, `0` panics across all runs):

**6 discovery seeds (`2200301..2200306`):**

| Arm | Launches (S/H/A) | Pre/Post Joins | Coal 0-dmg (Post 0-dmg) | Call Join/Dec | Call 0-dmg | Caller Aband `0t/<=4t` | Early Aband | Joint Helped | Blink `<=4t` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `00` | 11 (5/2/4) | 32/29 | 9/27 (5) | 21/19 | 10/21 | 1/7 | 4 | 71/89 (79.8%) | 13 |
| `10_D3` | 15 (10/4/1) | 36/35 | 10/23 (4) | 14/24 | 2/14 | 0/9 | 6 | 76/88 (86.4%) | 17 |
| `01_D4` | 10 (5/1/4) | 25/24 | 4/22 (1) | 21/20 | 10/21 | 1/7 | 3 | 69/86 (80.2%) | 12 |
| `11_D3D4` | 14 (10/3/1) | 31/33 | 8/20 (2) | 14/23 | 2/14 | 0/9 | 5 | 74/84 (88.1%) | 17 |

**24 fresh seeds (`2320001..2320024`; `games_with_launch = 24/24` across all 4 arms):**

| Arm | Launches (S/H/A) | Pre/Post Joins | Coal 0-dmg (Post 0-dmg) | Call Join/Dec | Call 0-dmg | Caller Aband `0t/<=4t` | Early Aband | Joint Helped | Blink `<=4t` | Dead Mean / Decided / Fav / 2nd-Enemy Lag |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `00` | 53 (24/14/15) | 142/72 | 30/81 (13) | 43/88 | 12/43 | 0/29 | 33 | 185/249 (74.3%) | 62 | `14.5 / T240 / 33% / 20t (never 4%)` |
| `10_D3` | 50 (30/8/12) | 121/91 | 33/108 (20) | 48/102 | 22/48 | 0/22 | 29 | 195/270 (72.2%) | 38 | `13.6 / T258 / 30% / 25t (never 0%)` |
| `01_D4` | 53 (24/14/15) | 142/68 | 26/76 (9) | 43/89 | 12/43 | 0/28 | 33 | 184/247 (74.5%) | 61 | `15.6 / T240 / 38% / 20t (never 4%)` |
| `11_D3D4` | 47 (28/8/11) | 117/90 | 29/103 (15) | 47/106 | 22/47 | 0/21 | 29 | 190/265 (71.7%) | 38 | `14.5 / T251 / 30% / 25t (never 0%)` |

On the 24-seed discovery split, `01_D4` preserved coalition launches (`53 -> 53`) while cutting zero-damage coalition wars (`30 -> 26`, post-launch `13 -> 9`), and `10_D3` cut caller abandonments `<= 4t` (`29 -> 22`) and `<= 4t` blinks (`62 -> 38`) while raising Strength launches (`24 -> 30`) and dropping `never` facing 2 enemies (`4% -> 0%`). Combined `11_D3D4` preserved the D3 caller-abandonment drop (`29 -> 21`) and D4 post-launch 0-damage reduction relative to `10_D3` (`20 -> 15`), while `joint_wars_secondary_helped` dipped on the 24-seed split (`74.3% -> 71.7%` with D3+D4; it rose `76.6% -> 80.9%` on the full 60-game run below).

### 3. Paired 60-Game Behavior & `diplomacy_metrics.py` Run (`2320001..2320060`)

Measured on exact rebased pair `dd1039c1da` (base) vs `4cbecb0c58` (cand), `60` paired 6p Hard `--random-all-factions` games (`0` panics), with both arms evaluated in a single `python3 tools/sim/diplomacy_metrics.py` invocation:

| Metric (`60` paired games, `2320001..2320060`) | Base (`dd1039c1da`) | Candidate (`4cbecb0c58`) | Delta |
|---|---:|---:|---:|
| Panics | 0 | 0 | 0 |
| Avg turns / median length | `266.8` / `266` | `265.0` / `266` | `-1.8` / `0t` |
| Launches `(Strength / Hold / Attacked)` | `128 (63/32/33)` | `120 (64/26/30)` | `-8` (`Strength +1`) |
| Pre-launch / post-launch coalition joins | `335 / 197` | `336 / 196` | `+1 / -1` |
| **Coalition 0-dmg wars (post-launch 0-dmg)** | `78/226 (34.5%)` (`43`) | **`58/209 (27.8%)` (`34`)** | **`-25.6%` (`-20.9%` post)** |
| Call to Arms Join / Decline | `125 / 240` | `114 / 253` | `-11 / +13` |
| Call 0-dmg wars | `42/125 (33.6%)` | `43/114 (37.7%)` | `+1` (`+4.1 pp`) |
| **Caller abandonments `0t / <=4t`** | `0 / 65` | **`0 / 47`** | **`-18` (`-27.7%`)** |
| **Early abandonments** | `73` | **`61`** | **`-12` (`-16.4%`)** |
| **`joint_wars_secondary_helped`** | `468/611 (76.6%)` | **`486/601 (80.9%)`** | **`+4.3 pp`** |
| Blink Peaces `<= 4t` | `139` | `139` | `0` |

**Combined `diplomacy_metrics.py` (`60` paired games, one invocation):**
- **Game length:** median `266 -> 266`
- **Dead turns:** median `0 -> 0`, mean `17.4 -> 17.9` (`+0.5t`; `30+: 20% -> 25%`; paired `16` fewer / `21` more)
- **Decided turn:** median `250 -> 251` (`by T100: 2% -> 0%`, `by T150: 5% -> 7%`)
- **Favourite converts:** `49% -> 47%` (favourite from median `T100 -> T90`)
- **Second-enemy lag:** **`28t -> 25t`** (`within 20: 46% -> 48%`, `never: 2% -> 2%`)
- **War scale:** facing 2 enemies `lose a city 33% -> 25%` (`n=171 -> 173`, `cities x1.00`); facing 3+ **`lose a city 37% -> 40%`** (`n=100 -> 100`, `cities x1.00`); eliminated `< T100`: `0.22 -> 0.20/g`; factions winning: **`12 -> 13`** (all 13 factions won).
- **Tradeoffs on the 60-game run:** zero-damage Call to Arms wars rose slightly (`42/125 [33.6%] -> 43/114 [37.7%]`) despite D4c filtering unreachable calls (total accepted calls fell `125 -> 114`), total coalition launches shifted `128 -> 120` (with Strength launches `63 -> 64`), and facing-2-enemy city loss fell `33% -> 25%`.

### 4. Fresh 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H on GitHub Actions (`ai-bench.yml`)

- **Actions Run:** [`52731693795`](https://github.com/samcorcos/legatum/actions/runs/52731693795) (`20/20` shards × `60` games = `1,200` paired seeds `2321001..2322200`, `2,400` total games, `6p` `--random-all-factions`, `--difficulty hard`, Deals + Industry + Missions, `0` panics).
- **Temporary scratch swap SHAs (deleted remotely & locally):** Arm A (`1d91cf2d89a815496843efbd9f330af8d8ce0d0d`, 7 ON: Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta; 6 OFF) vs Arm B (`7581d80ebf9798774acdd74f884bd7a12d7d643e`, swapped), branched directly from `dd1039c1da` vs `4cbecb0c58`.
- **Headline (`ci_lo > -1.50 pp/seat` gate: PASS):**
  - **ON:** `1,198/7,200` (`16.64%/seat`), elims `698` (`9.69%`), mean VP `6.529`
  - **OFF:** `1,202/7,200` (`16.69%/seat`), elims `681` (`9.46%`), mean VP `6.540`
  - **Paired seed-level delta:** **`-0.056 pp/seat`**, `SE = 0.499`, **95% CI `[-1.033, +0.922] pp/seat`** (strictly above `-1.50 pp/seat`)
  - **Seed pairs ON>OFF / ties / OFF>ON:** `160 / 878 / 162` (exact two-sided McNemar `p = 0.9556`)
- **Per-faction table (`7` positive, `1` tied, `5` negative):**

| Faction | Observed Seats (ON/OFF) | OFF Wins (WR) | ON Wins (WR) | Delta (pp) |
|---|---:|---:|---:|---:|
| Athens | 542 | 89/542 (16.4%) | 118/542 (21.8%) | +5.4 |
| Aztecs | 570 | 36/570 (6.3%) | 39/570 (6.8%) | +0.5 |
| Byzantium | 577 | 85/577 (14.7%) | 89/577 (15.4%) | +0.7 |
| Celts | 563 | 95/563 (16.9%) | 96/563 (17.1%) | +0.2 |
| Egypt | 531 | 130/531 (24.5%) | 130/531 (24.5%) | +0.0 |
| Germany | 568 | 155/568 (27.3%) | 152/568 (26.8%) | -0.5 |
| Inca | 541 | 89/541 (16.5%) | 94/541 (17.4%) | +0.9 |
| India | 573 | 48/573 (8.4%) | 49/573 (8.6%) | +0.2 |
| Mongols | 517 | 75/517 (14.5%) | 65/517 (12.6%) | -1.9 |
| Rome | 542 | 90/542 (16.6%) | 77/542 (14.2%) | -2.4 |
| Russia | 559 | 138/559 (24.7%) | 112/559 (20.0%) | -4.7 |
| Sparta | 567 | 26/567 (4.6%) | 20/567 (3.5%) | -1.1 |
| Switzerland | 550 | 146/550 (26.5%) | 157/550 (28.5%) | +2.0 |

### 5. Public Human Gate (`tools/sim/human_bench.py run --mode all`, Verbatim `report.md`)

```markdown
# Human-Playtest & Proxy-vs-Hard Benchmark Report

- **Baseline:** `base-dd1039c1d`
- **Candidate:** `cand-4cbecb0c5`

## 1. Proxy-vs-Hard Benchmark

**Protocol:** `6 players, random full roster (--random-all-factions)`.

> **Calibration note:** Six-player random-roster Proxy runs use a different lobby size and full-roster draw from the historical eight-player baseline; never compare rates across protocols.

**Gate status: OK** (all paired games completed without panics).

Valid paired games: `16` / `16` total (seeds `1..16`, panics: base `0`, cand `0`). Paired counts and deltas below use only the identical non-panic pair set; higher **Hard stop rate** and lower **Proxy win rate** favor Hard AI.

| Metric (paired valid set) | Baseline | Candidate | Delta |
|---|---:|---:|---:|
| **Hard stop rate** | 16/16 (100.0% (80.6–100.0%)) | 16/16 (100.0% (80.6–100.0%)) | **+0.0 pp** |
| **Proxy win rate** | 0/16 (0.0% (0.0–19.4%)) | 0/16 (0.0% (0.0–19.4%)) | +0.0 pp |
| **Hard stop flips (McNemar)** | — | +0 / -0 | `p = 1.0000` |
| **Proxy survival rate** | 5/16 (31.2%) | 5/16 (31.2%) | +0.0 pp |
| **Median win turn (Proxy / Hard)** | — / T255.5 | — / T254 | — |
| **Stalls / Draws** | 0 / 0 | 0 / 0 | — |

## 2. Human-Playtest Checkpoint Suite

Paired checkpoints: `14` (`224` paired runs). Run-weighted pooled hold/win rate: **118/224 (52.7%) → 118/224 (52.7%)** (**+0.0 pp**, flips `+0 / -0`, McNemar `p = 1.0000`).

_Descriptive equal-weighted checkpoint average: 52.7% → 52.7% (+0.0 pp)._

| Split | Checkpoints | Runs | Pooled Base WR | Pooled Cand WR | Delta | Flips (McNemar) |
|---|---:|---:|---:|---:|---:|---:|
| `held_out` | 3 | 48 | 32/48 (66.7%) | 32/48 (66.7%) | +0.0 pp | +0/-0 (`p=1.000`) |
| `train` | 11 | 176 | 86/176 (48.9%) | 86/176 (48.9%) | +0.0 pp | +0/-0 (`p=1.000`) |

| Category | Checkpoints | Runs | Pooled Base WR | Pooled Cand WR | Delta | Flips (McNemar) |
|---|---:|---:|---:|---:|---:|---:|
| `defense` | 6 | 96 | 89.6% | 89.6% | +0.0 pp | +0/-0 (`p=1.000`) |
| `stop_leader` | 4 | 64 | 50.0% | 50.0% | +0.0 pp | +0/-0 (`p=1.000`) |
| `timing_push` | 4 | 64 | 0.0% | 0.0% | +0.0 pp | +0/-0 (`p=1.000`) |

| Checkpoint | Category | Split | Runs | Base WR | Cand WR | Δ WR | Δ Score |
|---|---|---|---:|---:|---:|---:|---:|
| `war-break-the-hold-t168` | `stop_leader` | `train` | 16 | 0.0% | 0.0% | +0.0 pp | -5.6 |
| `athens-take-german-city` | `stop_leader` | `train` | 16 | 0.0% | 0.0% | +0.0 pp | +0.0 |
| `war-sparta-next-door-t101` | `stop_leader` | `train` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `war-swiss-tepid-t220` | `stop_leader` | `held_out` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `hold-athens` | `defense` | `train` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `aztecs-hold-chalco-texcoco` | `defense` | `train` | 16 | 37.5% | 37.5% | +0.0 pp | +0.0 |
| `germany-defend-essen` | `defense` | `held_out` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `swiss-hold-biel` | `defense` | `train` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `war-german-air-early` | `defense` | `train` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `war-india-sparta-t142` | `defense` | `train` | 16 | 100.0% | 100.0% | +0.0 pp | +0.0 |
| `war-mongol-rush` | `timing_push` | `train` | 16 | 0.0% | 0.0% | +0.0 pp | +0.0 |
| `war-hollow-swiss-t76` | `timing_push` | `train` | 16 | 0.0% | 0.0% | +0.0 pp | -5.0 |
| `sparta-before-the-walls` | `timing_push` | `train` | 16 | 0.0% | 0.0% | +0.0 pp | +0.0 |
| `mongols-turn-on-the-banker` | `timing_push` | `held_out` | 16 | 0.0% | 0.0% | +0.0 pp | +0.0 |

## Recorded human games (replay)

conquest: the human seat takes a city by the recorded first capture + 10 turns (lower is better for the AI). counter: the human seat loses a city by turn 60 (higher is better). cities: Hard in the human seat, cities at turn 100 (higher is better). Rates in %.

| game | split | mode | metric | runs | base-dd1039c1d | cand-4cbecb0c5 | diff (±2.5 SE) |
|---|---|---|---|---:|---:|---:|---|
| rome-1 | train | hybrid | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| rome-1 | train | hybrid | counter | 64 | 73.4 | 73.4 | +0.0 (+0.0 to +0.0) |
| rome-1 | train | storm | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| rome-1 | train | storm | counter | 64 | 28.1 | 28.1 | +0.0 (+0.0 to +0.0) |
| rome-1 | train | race | cities | 64 | 5.3 | 5.3 | -0.0 (-0.1 to +0.1) |
| rome-2 | train | hybrid | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| rome-2 | train | hybrid | counter | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| rome-2 | train | storm | conquest | 64 | 51.6 | 51.6 | +0.0 (+0.0 to +0.0) |
| rome-2 | train | storm | counter | 64 | 56.2 | 56.2 | +0.0 (+0.0 to +0.0) |
| rome-2 | train | race | cities | 64 | 3.7 | 3.6 | -0.1 (-0.3 to +0.2) |
| rome-3 | held_out | hybrid | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| rome-3 | held_out | hybrid | counter | 64 | 4.7 | 4.7 | +0.0 (+0.0 to +0.0) |
| rome-3 | held_out | storm | conquest | 64 | 96.9 | 96.9 | +0.0 (+0.0 to +0.0) |
| rome-3 | held_out | storm | counter | 64 | 20.3 | 20.3 | +0.0 (+0.0 to +0.0) |
| rome-3 | held_out | race | cities | 64 | 5.1 | 5.0 | -0.0 (-0.4 to +0.3) |
| inca-1 | train | hybrid | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| inca-1 | train | hybrid | counter | 64 | 75.0 | 75.0 | +0.0 (+0.0 to +0.0) |
| inca-1 | train | storm | conquest | 64 | 100.0 | 100.0 | +0.0 (+0.0 to +0.0) |
| inca-1 | train | storm | counter | 64 | 21.9 | 20.3 | -1.6 (-8.4 to +5.2) |
| inca-1 | train | race | cities | 64 | 2.2 | 1.9 | -0.3 (-0.7 to +0.1) |
| pooled | all | hybrid | conquest | 256 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| pooled | all | hybrid | counter | 256 | 38.3 | 38.3 | +0.0 (+0.0 to +0.0) |
| pooled | all | race | cities | 256 | 4.1 | 4.0 | -0.1 (-0.2 to +0.0) |
| pooled | all | storm | conquest | 256 | 62.1 | 62.1 | +0.0 (+0.0 to +0.0) |
| pooled | all | storm | counter | 256 | 31.6 | 31.2 | -0.4 (-2.1 to +1.3) |
| pooled | held_out | hybrid | conquest | 64 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| pooled | held_out | hybrid | counter | 64 | 4.7 | 4.7 | +0.0 (+0.0 to +0.0) |
| pooled | held_out | race | cities | 64 | 5.1 | 5.0 | -0.0 (-0.4 to +0.3) |
| pooled | held_out | storm | conquest | 64 | 96.9 | 96.9 | +0.0 (+0.0 to +0.0) |
| pooled | held_out | storm | counter | 64 | 20.3 | 20.3 | +0.0 (+0.0 to +0.0) |
| pooled | train | hybrid | conquest | 192 | 0.0 | 0.0 | +0.0 (+0.0 to +0.0) |
| pooled | train | hybrid | counter | 192 | 49.5 | 49.5 | +0.0 (+0.0 to +0.0) |
| pooled | train | race | cities | 192 | 3.7 | 3.6 | -0.1 (-0.3 to +0.0) |
| pooled | train | storm | conquest | 192 | 50.5 | 50.5 | +0.0 (+0.0 to +0.0) |
| pooled | train | storm | counter | 192 | 35.4 | 34.9 | -0.5 (-2.8 to +1.7) |


## Coverage

- **Parts run:** `replay`, `checkpoints`, `proxy` (3/3 parts)
- **Split:** `all` (`held_out`, `train`) | **Smoke:** `no`
- **Recorded games (replay):** 4 game(s) (splits: `held_out`, `train`), 64 runs/game-mode
- **Checkpoints:** 14 checkpoint(s) (splits: `held_out`, `train`), 224 run(s)
- **Proxy:** 16/16 game(s) (seeds `1..16`), protocol: `6 players, random full roster (--random-all-factions)`

Gate: PASS
```

### 6. Unit, Integration, Determinism & Pin Checks (Rebased onto `c19aaa3b1d`, `#4187`)

- `cargo fmt --all --check`: PASS.
- `cargo clippy -p legatum-ai -p legatum-sim --all-targets -- -D warnings`: PASS (0 warnings).
- `cargo test --release -p legatum-ai`: PASS (`1,354` `--lib` unit tests [`3` ignored], `41/41` `--test diplomacy` integration tests, plus all other `legatum-ai` integration tests including `ui_rules` — covering all 7 required test groups and the endangered `settle_pull` Peace-score escape; mutation suite verified 9/9 D3 mutations killed on top of Opus 5.6's 23/23 check).
- `cargo test --release -p legatum-sim --test determinism`: PASS (`12/12`, 0 fixture drift).
- `cargo test --profile ci-test -p legatum-sim --bin legatum-sim`: PASS (`144/144` [`1` ignored]; Easy/Normal `default_ai_tapes` unchanged from `origin/master` `c19aaa3b1d`; Hard-only `scripted_hard_city_fire_tape` updated `1708699093727179171 -> 13045618234828171691` for `--profile ci-test`, verified identical on x86 and arm64). Under `--release`, all other 143 `--bin legatum-sim` tests (including `default_ai_tapes_are_pinned`) pass, while `scripted_hard_city_fire_tape_is_pinned` hashes to `17771585859011607593` on x86 due to the pre-existing `--release` vs `--profile ci-test` divergence on `c19aaa3b1d` ([#4317](https://github.com/samcorcos/legatum/issues/4317)).
