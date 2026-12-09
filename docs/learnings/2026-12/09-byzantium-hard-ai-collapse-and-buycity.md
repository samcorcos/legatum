# Hard Byzantium: collapse-aware diplomacy, Constantinople era-floor buy priority, and `win_plan` `BuyCity` guard (2026-12-09)

## Diagnosis

In the Rules 124 all-faction censuses (`e8341f6f` and `c4406d2d`), Hard Byzantium trailed near the bottom (`7.4%`–`8.9%` WR) with a `33.9%` late-game (`>= T160`) elimination rate and `43.3%` collapse rate despite building the Walls of Constantinople in `>91%` of games. Replaying losing seeds `1410004` (Constantinople fell T208 to Egypt/India) and `1410068` (Constantinople fell T203) alongside two human Byzantium wins (`284t` and `198t`) exposed three concrete bugs in shipped Hard (`SearchBrain` with `win_plan: true`):

1. **Collapse-blind diplomacy & retaliation pricing:** Standard `plan.rs::retaliation_permille` only priced losing one city (`<= 1000` permille) and ignored Byzantium's asymmetric capital-collapse rule (losing Constantinople flips/loses all outer cities). Hard Byzantium declared wars on stronger nearby neighbors and bomber-capable `Flight+` empires without `AirDefence`, and `diplomacy.rs::collapsing()` waited for city HP `<= 50%` even after Constantinople's 10× Walls were battered down to `<= 60%` HP under active siege. Meanwhile `search/win_plan.rs::refine_diplomacy` did not veto reckless non-VP-threat declarations or accept incoming free/favorable Peace when Constantinople was threatened.
2. **Obsolete-unit Gold burn before `buy_byz_capital_defense`:** In `production.rs::plan_cities`, `buy_emergency_defender` and `plan_door_defense` ran *before* `buy_byz_capital_defense`, and neither had an era floor. In seeds `1410004` and `1410068`, Constantinople spent its siege Gold buying Ancient `Archer`/`Phalangite` and Medieval `Pikeman` in the Modern Era instead of repairing Walls (`<75%`), buying `AirDefence` against bombers in range, or buying era-current defenders. `search/win_plan.rs::refine_gold_spending` Case 1 also ranked military buys by raw `strength/cost`, favoring obsolete cheap units.
3. **`win_plan` draining `BuyCity` savings:** Shipped Hard Byzantium has `buy_city_value = 300`, `buy_city_bank_turns = 12`, but `search/win_plan.rs::refine_gold_spending` Case 2 had hardcoded `econ_buy_reserve = 220` with zero awareness of buyable cities (`view.city_purchases`), draining Byzantium's peacetime Gold before it could execute `Order::BuyCity`.

## Fix & Code Budget

- **Collapse-aware diplomacy (`plan.rs`, `diplomacy.rs`, `search/win_plan.rs`):**
  - Added `byz_collapse_retaliation_loss` in `crates/ai/src/plan.rs` (Hard Byzantium only, gated on `!rule_off(ByzantiumCollapse)` and skipped when `rival_hold_of(v, team).is_some()` so VP holds are always contested): prices both close capital threat (`<= 6` hexes) and strategic stronger-neighbor risk (`their_army * 10 > our_army * 9` with a city `<= 14` hexes from Constantinople, plus `+250` permille for `Flight+` bomber range without `AirDefence`). Shared across `Campaign`, `Contain`, `Snipe`, `peace_would_be_broken`, and `diplomacy.rs` via `push_retaliation_term`.
  - Updated `diplomacy.rs::collapsing()` to trigger for Hard Byzantium when Constantinople's Walls HP `<= 60%` with at-war enemies within 3 hexes.
  - Updated `search/win_plan.rs::refine_diplomacy` to veto non-VP-threat new `DeclareWar` orders (without same-turn attacks) and accept incoming free/favorable Peace when Constantinople is threatened.
- **Constantinople buy priority & era floor (`byzantium.rs`, `production.rs`, `door.rs`, `search/win_plan.rs`):**
  - Moved `buy_byz_capital_defense` ahead of `buy_emergency_defender` and `plan_door_defense` in `production.rs::plan_cities`, tightened its Walls repair threshold to `<75%`, added exact bomber-range `war_air_in_range` for `AirDefence`, and skipped obsolete units (`unit_era_tier + 1 < my_era`) across `buy_byz_capital_defense`, `buy_emergency_defender` (both melee unless `hp <= 1/3` and ranged relief), `door.rs`, and `search/win_plan.rs` Case 1 (which also scores Byzantium military buys by `legatum_core::army::fresh_value`).
- **`BuyCity` savings guard (`search/win_plan.rs` Case 2):**
  - At Peace with zero threatened cities (`active_wars == 0 && threatened_cities == 0`), guards `econ_buy_reserve` for buyable cities where `b.buyer == me && b.short_of_gold > 0`, `worth * 3 >= b.price`, and `need <= net_gpt * 10`, matching stock `buy_city_value = 300`, `buy_city_bank_turns = 12`.
- **Strict `#1160` net-zero `crates/ai/` line budget:**
  - Retired permanently-off `science_containment` (`threat::science_pressure`, `civilians::science_land_contest_value`, `plan::science_containment_target`, and dead tests in `plan_tests.rs`; previously tested flat on 600 games at Rules 77, `docs/learnings/2026-12/01-science-containment-paired.md`, zero references outside `crates/ai/` or in open PRs) into `@retired` in `crates/ai/src/params.rs`.
  - Added positive + control unit tests in `crates/ai/src/byzantium_tests.rs`.
  - Net `crates/ai/` diff vs `origin/master` (`c4406d2d`): **production `-1` line (`+276/-277`)**, **total `-275` lines (`+365/-640`)**.

## Verification

- **Untouched 1,280-game held-out paired 8-player Hard FFA (`ai-bench.yml`, run `48343970095`, candidate `7e457adb` vs pinned `origin/master` `c4406d2d`, seeds `2110001..2111280`, 16 × 80 shards, 9 default factions, 0 panics):**
  - **Byzantium:** **`84/1136 (7.39%) -> 112/1136 (9.86%)`**, **`+2.46 pp` (`+33.3%` relative)**, flips **`+88/-60`**, exact two-sided McNemar **`p = 0.026`**, **VP Share Δ `+1.10 pp`** (Avg VP `4.45 -> 4.88`).
  - **Mechanistic metrics (all 16 shards, 1,136 Byzantium seats):** `BuyCity` purchases **`1,185 -> 1,536 (+29.6%, 1.04 -> 1.35/g; games with >=1 purchase 65.5% -> 71.0%)`**, End Cities `3.83 -> 4.19`, Buildings Completed `46.2 -> 51.1`, Survival `65.8% -> 66.9%`, Collapse games `43.3% -> 42.0%`, Walls of Constantinople `91.4% -> 92.2%`.
  - **Surgical isolation:** **`0/144` non-Byzantium lobby diffs** (excluding `wall_ms`).
- **Pre-rebase 528-game all-11-factions screening (`ai-bench.yml`, run `48332949005`, `6ac27eb8` vs `e448f105`, seeds `1410001..1410528`, 384 Byzantium seats, 0 panics):**
  - Byzantium `37/384 (9.6%) -> 46/384 (12.0%, +2.3 pp, +31/-22, p = 0.272, VP Share Δ +1.41 pp)`; shards 0–1 (`n=128`): survival `68.8% -> 75.8% (+7.0 pp)`, `>=T160` deaths `27.3% -> 20.3%`, `BuyCity 131 -> 171 (+30.5%)`, `cities_lost_to_collapse 98 -> 71 (-27.6%)`, `1410004` survived.
- **Unified 3-part public human-play gate (`tools/sim/human_bench.py`, `7e457adb` vs `c4406d2d`, 0 panics):** **`Gate: PASS`**
  - **Proxy v7 (`16` paired games, seeds `1..16`):** Hard stop `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, +0/-0, p = 1.0000)`, Proxy win `0/16 -> 0/16`, Proxy survival `3/16 (18.8%) -> 4/16 (25.0%)`, 0 stalls/draws.
  - **Checkpoints (`14` scenarios / `224` paired runs):** `86/224 (38.4%) -> 86/224 (38.4%, +0.0 pp, +0/-0, p = 1.0000; train 70/176 -> 70/176, held_out 16/48 -> 16/48; war-break-the-hold-t168 Δ Score +10.6, war-sparta-next-door-t101 +5.0)`.
  - **Recorded human games (`3` games / `192` salts per mode across `rome-1/2/3`):** `pooled all storm counter 8.9% -> 9.4% (+0.5 pp; rome-2 storm counter 7.8% -> 9.4% [+1.6 pp])`, `+0.0` diff across all other metrics.
- **Determinism & tape pins:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, all 1,074 `legatum-ai` release unit tests, all 12 `legatum-sim --test determinism` tests, and `default_ai_tapes_are_pinned` passed with Easy/Normal byte-identical; only the Hard-only `scripted_hard_city_fire_tape` pin in `crates/sim/tests/pins.json` moved (`6475193620992133540 -> 5123911400464051289`).

## Lesson

When a faction has an asymmetric capital-collapse rule (`ByzantiumCollapse`) and a signature peacetime Gold sink (`BuyCity`), three subtle interactions silently undercut Hard play: (1) generic 1-city retaliation pricing severely underprices stronger neighbors and `Flight+` bomber threats; (2) generic emergency-buy passes running before faction capital defense burn siege Gold on obsolete Ancient/Medieval units; and (3) `win_plan::refine_gold_spending` drains `BuyCity` savings unless explicitly guarded at Peace. Fixing all three without touching stock knobs/params lifted Byzantium by `+2.46 pp` (`p = 0.026`) and `+29.6%` `BuyCity` completions with `0/144` non-Byzantium lobby diffs.
