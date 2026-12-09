# Hard Switzerland: protecting the 5,000-Gold Reserve in `win_plan::refine_gold_spending` (2026-12-09)

## Diagnosis

In the Rules 124 1,056-game all-faction census (`e8341f6f`, seeds `1910001..1911056`), Hard Switzerland won `80/768 (10.42%)` despite `77.0%` survival (`WR|Alive` `13.5%`), ending with `>= 5,000` Gold in only `15/768` games (`43/768` peak). Replaying rich losing seed `1410180` (`T264..T298`) exposed a direct bypass in shipped Hard (`SearchBrain` with `SearchConfig::experimental_full()`, `win_plan: true`):

- `crates/ai/src/search/win_plan.rs::refine_gold_spending` runs after `ScriptedBrain` with hardcoded `upgrade_reserve = 80`, `mil_buy_reserve = 160`, and `econ_buy_reserve = 220` and **zero awareness of `SWISS_HOARD_GOLD` (`5,000`)**.
- Every turn, `refine_gold_spending` drained held 5,000-Gold Reserves back below 5,000 (breaking the +2 VP National Reserve goal), bought pure-Science `ResearchLab`s even after all technologies were researched, and bought Era-1 `Spearman`s in late eras (`power * 1000 / cost`) only to spend more Gold upgrading them.

## Fix & Net-Negative Code Budget

- Updated `crates/ai/src/search/win_plan.rs::refine_gold_spending` for `Faction::Switzerland` only:
  - Enforces a `SWISS_HOARD_GOLD + (-net_gpt).max(0)` floor on `upgrade_reserve`, `mil_buy_reserve`, and `econ_buy_reserve` whenever the National Reserve goal is held (`faction_goal.done`) or within 35 turns of 5,000 Gold while the +2 VP would reach `s.target` (`swiss_saving_wins`).
  - Protects peaceful economic buys (`econ_buy_reserve` only, leaving mid-game peacetime upgrades active) when `gold >= 2,500 && gold + net_gpt * 25 >= 5,000` at peace with no threatened cities.
  - Skips obsolete unit buys (`unit_era_tier(unit) + 1 < view.era_of(me)`) and post-tech-tree pure-Science buildings (`techs_done && stats.yields.production <= 0`) for Switzerland.
- Retired permanently-off Nov-2026 bit flags `runaway_coalition` bit 8 (hollow runaway strike in `crates/ai/src/runaway.rs`) and `india_playbook` bit 4 (strict VP leader peace veto in `crates/ai/src/diplomacy.rs`) while keeping gene ranges intact, yielding `-2` net lines in `crates/ai/` (`122 insertions, 124 deletions`) in compliance with `#1160`.
- Added unit test `swiss_gold_spending_protects_reserve_and_skips_obsolete_and_post_tech_buys` in `crates/ai/src/search/win_plan.rs`.

## Verification

- **Screening (`ai-bench.yml`, run `48238933164`, seeds `1410001..1410528`, 528 games, 384 Swiss seats, 0 panics):** Switzerland `45/384 (11.72%) -> 61/384 (15.89%, +4.17 pp, flips +32/-16, exact McNemar p = 0.029, VP Share Δ +0.86 pp, end5k 11 -> 28, 0/144 non-Swiss diffs)`.
- **Untouched 1,056-game held-out (`ai-bench.yml`, run `48246899023`, candidate `dfec12ca` vs pinned `master e8341f6f`, seeds `1910001..1911056`, 768 seats/faction, 0 panics):**
  - Switzerland: **`80/768 (10.42%) -> 91/768 (11.85%)`**, **`+1.43 pp`**, flips **`+44/-33`**, VP Share Δ **`+0.54 pp`**, `end5k 15 -> 34 (+127%)`, `peak5k 43 -> 53`, Avg VP `4.07 -> 4.26`, Avg Gold `512.8 -> 850.0`.
  - Pooled across all 1,584 paired games (`1,152` Swiss seats): **`125/1152 (10.85%) -> 152/1152 (13.19%, +2.34 pp, flips +76/-49, McNemar p = 0.0195)`**.
  - Surgical isolation: **`0/288` diffs** in non-Swiss lobbies (excluding wall-clock timing).
- **Public 3-part human-play gate (`tools/sim/human_bench.py`, `dfec12ca` vs `e8341f6f`):**
  - Proxy v7 (`16` paired games): Hard stop `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, +0/-0, p = 1.0000)`, Proxy survival `3/16 -> 3/16`, median win turn `T283.5 -> T283.5`, `0` panics.
  - Checkpoints (`12` scenarios / `192` paired runs): `64/192 (33.3%) -> 64/192 (33.3%, +0.0 pp, +0/-0, Δ Score +0.0)`.
  - Recorded human games (`3` games / `192` salts per mode): `+0.0` diff across all metrics (`hybrid`, `storm`, `race`).
  - Overall verdict: **`Gate: PASS`**.
- **Determinism & Easy/Normal pins:** `cargo test --release -p legatum-sim --test determinism` (`12/12` passed, Easy/Normal `default_ai_tapes` byte-identical).

## Lesson

Because shipped Hard runs `SearchConfig::experimental_full()` (`win_plan: true`), any faction-specific treasury reserve enforced only inside `ScriptedBrain` is silently drained by `win_plan::refine_gold_spending`. Post-passes that spend Gold must honor live faction treasury goals (`SWISS_HOARD_GOLD`) and skip obsolete units and post-tech-tree Science buildings.
