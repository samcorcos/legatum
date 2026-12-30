# Round 2 Lane 3b: Outgoing Open Borders Rejection-Spam Slow-Retry Throttle

- **Date:** 2026-12-30
- **Tracking:** [#3937](https://github.com/samcorcos/legatum/issues/3937)
- **Mode A Design Review:** [#3937#issuecomment-8204130099](https://github.com/samcorcos/legatum/issues/3937#issuecomment-8204130099)
- **Scope:** AI-only (`crates/ai/src/{deals,diplomacy}.rs`), zero `crates/core` edits, zero `RULES_VERSION` bump, zero pinned-tape drift.

## Problem

When `DiplomacyView::deals` is enabled, `plan_diplomacy` repeatedly emitted outgoing 0-Gold `TreatyKind::OpenBorders` offers every `DEAL_OFFER_COOLDOWN_TURNS` (5 turns) to peaceful neighbours whose cities lay between the proposer and a war or diplomatic target — even when the proposer itself triggered the recipient's public `borders_threat_veto(Threat::Open)` checks (strict public VP leader, stronger neighbour within `NEIGHBOUR_HEXES = 10`, or a non-Scout military unit within 5 hexes of a known city of the recipient). In 24 paired Fast Hard games (`2270001..2270024`), this produced `1,904` Open Borders rejections (`79.33/game`) for `101` accepted deals (`4.98%` clear rate), wasting single-offer-per-turn diplomatic slots and spamming the diplomatic log.

At the same time, Mode A review showed that a permanent hard ban on likely-refused Open Borders offers would drop valid deals (`3/16` in the discovery sample) where recipient fog differs (the recipient does not yet know our city or unit) or units move before the recipient answers.

## Change

1. **Public-plausibility likely-refusal check (`crates/ai/src/deals.rs::open_borders_likely_refused`):**
   Reads strictly from the proposer's own `PlayerView` and returns `true` when any of the three public/visible `borders_threat_veto(Threat::Open)` branches apply from `other`'s point of view:
   - We are the strict public VP leader (`v.standings` + living `v.players`, mirroring `other.strict_leader(0) == Some(v.team)` — note `Planner::strict_leader(0)` excludes `v.team` itself, so we check strict lead directly against all other living teams).
   - We are a stronger neighbour (`nearest_known(v, other).is_some_and(|d| d <= NEIGHBOUR_HEXES)` and `strength(v, v.team) > strength(v, other)`).
   - Any of our team's non-Scout military units stands within 5 hexes of a known city of `other`.
2. **Slow retry throttle with mission exemption (`crates/ai/src/deals.rs::open_borders_offer_throttled`, wired in `crates/ai/src/diplomacy.rs::plan_diplomacy`):**
   - Strictly scoped to outgoing 0-Gold AI `OpenBorders` offers in `plan_diplomacy`. Incoming `OpenBorders` answers (`open_borders_score_with_veto`, `deal_response_with_veto`) and deal quotes (`suggest_deal_gold*`) are completely untouched.
   - **Mission exemption:** active unfinished `Deed::Friends` and `Deed::Abroad` missions (`self.wants_friends()`, i.e., `mission_need(|d| matches!(d, Deed::Friends(_) | Deed::Abroad { .. })) > 0`) are never throttled.
   - **Slow retry cadence:** when `open_borders_likely_refused(other)` is true and `!self.wants_friends()`, the AI only sends on `v.turn % OPEN_BORDERS_SLOW_RETRY_TURNS == (other.0 as u32 % OPEN_BORDERS_SLOW_RETRY_TURNS)` with `OPEN_BORDERS_SLOW_RETRY_TURNS = 29` (prime and `> 7`, so it never permanently collides with `offer_slot_open`'s `1..=7` human-slot modulus while staggering retries across targets). Likely-accepted offers keep the normal cadence.

## Pillar 5 (Zero Fog/Private-Info Leaks) Audit

- `open_borders_likely_refused` reads only `PlayerView` public standings, public army strengths, and the proposer's own known cities and units.
- Neither `open_borders_likely_refused` nor `open_borders_offer_throttled` is called by `open_borders_score_with_veto`, `deal_response_with_veto`, or `suggest_deal_gold*`, so incoming responses and human deal quotes are bit-identical.

## Verification

### 1. Paired 24-Seed (`2270001..2270024`) & 6-Chronicle (`2200201..2200206`) Audit

Apples-to-apples Fast Hard (`6p`, `--random-all-factions`, `--difficulty hard`, Deals + Industry + Missions) on exact `origin/master` (`972eb05fc`, bit-identical sim behavior to `9040a53f4` and `2ae95b839`) vs candidate (`e83ea133f` / rebased `6297e52fe`):

| Metric | 24-Seed Base | 24-Seed Cand | 24-Seed Delta | 6-Chronicle Base | 6-Chronicle Cand | 6-Chronicle Delta |
|---|---:|---:|---:|---:|---:|---:|
| Panics / Hash mismatches | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| Avg game length (turns) | 270.7 | 260.5 | -10.2 | 273.7 | 285.2 | +11.5 |
| Open Borders created | 2,030 (84.58/g) | 1,033 (43.04/g) | **-49.1%** | 552 (92.00/g) | 302 (50.33/g) | **-45.3%** |
| Open Borders rejected | 1,904 (79.33/g) | 912 (38.00/g) | **-52.1%** | 524 (87.33/g) | 276 (46.00/g) | **-47.3%** |
| Open Borders accepted (`BordersOpened`) | 101 (4.208/g) | **113 (4.708/g)** | **+12 (+0.500/g)** | 25 (4.167/g) | 23 (3.833/g) | -2 (-0.333/g) |
| Open Borders clear rate | 4.98% | **10.94%** | **+5.96 pp (2.20×)** | 4.53% | **7.62%** | **+3.09 pp (1.68×)** |
| Open Borders invalidated | 25 | 8 | -17 | 3 | 3 | 0 |
| Accepted Alliances | 135 | 143 | +8 | 46 | 48 | +2 |
| Accepted Trades | 230 | 276 | +46 | 106 | 99 | -7 |
| Accepted Peaces | 670 | 663 | -7 | 192 | 215 | +23 |

- **Accepted Open Borders stop rule (PASS):** Across the 24 paired seeds, accepted Open Borders **increased** from `101` (`4.208/g`) to `113` (`4.708/g`, `+11.9%`), and pooled across all 30 paired games (`24 + 6`) rose from `126` (`4.200/g`) to `136` (`4.533/g`, `+7.9%`). Freeing the single outgoing diplomatic offer slot also allowed more productive Alliances (`+8` in 24g) and Trades (`+46` in 24g) to go out.
- **Why the rejection cut is ~52% (24g) / ~47% (6g) rather than 65–75%:** Breakdown of remaining rejections in the 6 chronicles shows three deliberate sources preserved by Mode A's safety constraints: (1) active `Deed::Friends` / `Deed::Abroad` missions (`wants_friends()`) are exempt so mission completion is never slowed when an AI asks a weaker neighbour (~40% of remaining rejections); (2) the 29-turn slow retry intentionally probes likely-refused pairs (~23% of remaining rejections); and (3) non-threat asymmetric `borders_useful` refusals (~37% of remaining rejections), where the proposer is not a threat under `borders_threat_veto` but the recipient has no active war/target making passage through the proposer useful.

### 2. Fresh 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H (`ai-bench.yml`)

- **Actions Run:** [`52664454532`](https://github.com/samcorcos/legatum/actions/runs/52664454532) (`20` shards × `60` games = `1,200` paired seeds `2271001..2272200`, `2,400` total games, `6p`, `--random-all-factions`, `--difficulty hard`, Deals + Industry + Missions, `0` panics).
- **Temporary scratch swap SHAs (deleted remotely and locally after download):** Arm A (`47d20f2dc`: 7 factions ON — Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta; 6 OFF) vs Arm B (`3d21c6c04`: swapped).
- **Headline (strength gate `ci_lo > -1.50 pp/seat`: PASS):**
  - **ON:** `1,194/2,400` games (`49.75%`), `16.58%/seat` (`7,200` seats)
  - **OFF:** `1,206/2,400` games (`50.25%`), `16.75%/seat` (`7,200` seats)
  - **Paired seed-level delta:** **`-0.167 pp/seat`** (`SE = 0.441`, **95% CI: `[-1.031, +0.698] pp/seat`**, strictly above `-1.50 pp/seat`)
  - **Seed outcomes:** `123` ON > OFF, `129` OFF > ON, `948` tied (exact two-sided McNemar `p = 0.7529`)
  - **Secondary metrics:** eliminations `OFF 914/7,200 (12.69%) -> ON 949/7,200 (13.18%)` (`+35`), mean final VP `OFF 6.318 -> ON 6.308` (`-0.009`).

| Faction | Observed Seats (each) | OFF Wins (WR) | ON Wins (WR) | Delta (pp) |
|---|---:|---:|---:|---:|
| Athens | 540 | 86/540 (15.9%) | 91/540 (16.9%) | +0.9 |
| Aztecs | 548 | 53/548 (9.7%) | 52/548 (9.5%) | -0.2 |
| Byzantium | 563 | 76/563 (13.5%) | 72/563 (12.8%) | -0.7 |
| Celts | 534 | 74/534 (13.9%) | 72/534 (13.5%) | -0.4 |
| Egypt | 556 | 139/556 (25.0%) | 140/556 (25.2%) | +0.2 |
| Germany | 566 | 147/566 (26.0%) | 150/566 (26.5%) | +0.5 |
| Inca | 569 | 111/569 (19.5%) | 105/569 (18.5%) | -1.1 |
| India | 554 | 41/554 (7.4%) | 39/554 (7.0%) | -0.4 |
| Mongols | 575 | 91/575 (15.8%) | 93/575 (16.2%) | +0.3 |
| Rome | 559 | 96/559 (17.2%) | 104/559 (18.6%) | +1.4 |
| Russia | 559 | 132/559 (23.6%) | 119/559 (21.3%) | -2.3 |
| Sparta | 555 | 40/555 (7.2%) | 28/555 (5.0%) | -2.2 |
| Switzerland | 522 | 120/522 (23.0%) | 129/522 (24.7%) | +1.7 |

### 3. Public Human Gate (`tools/sim/human_bench.py run --mode all`)

Paired `master-972eb05fc` vs `r2l3b-ob-throttle` (`3/3` parts: `proxy`, `checkpoints`, `replay`; `Split: all`; `Smoke: no`): **`Gate: PASS`**

- **Proxy (`16/16`, 6p random full roster, seeds `1..16`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival `5/16 (31.2%) -> 5/16 (31.2%)`, median Hard win `T243 -> T242.5`, `0` panics / `0` stalls.
- **Checkpoints (`14/14`, `224` runs):** pooled WR `118/224 (52.7%) -> 118/224 (52.7%)` (`+0.0 pp`, `+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `defense 89.6% -> 89.6%`).
- **Replay (`4` games, `256` runs):** `0` regressions (`pooled all hybrid conquest 0.0 -> 0.0`, `hybrid counter 38.3 -> 38.3`, `race cities 4.0 -> 4.0`, `storm conquest 62.1 -> 62.1`, `storm counter 31.6 -> 31.2 [-0.4]`, `held_out rome-3 +0.0` across all 5 metrics).

### 4. Unit, Pin & Gate Verification

- `cargo fmt --all --check`: **PASS**
- `cargo test -p legatum-ai`: **PASS** (including 3 new Open Borders throttle tests covering strict VP leader, stronger neighbour, non-Scout unit within 5 hexes, slow retry turn, `Deed::Friends` / `Deed::Abroad` exemptions, and bit-identical incoming answers & `suggest_deal_gold` quotes)
- `cargo test --release -p legatum-sim --bin legatum-sim` and `--test determinism`: **PASS** (`default_ai_tapes`, `scripted_hard_city_fire_tape`, and all 9 fixture tapes unchanged)
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (`0` warnings)
- `python3 tools/gates/check.py --base origin/master HEAD`: **PASS**
