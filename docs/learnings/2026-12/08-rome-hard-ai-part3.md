# Hard Rome AI Part 3 — Veteran Preservation, Capital Melee Stream, and 0-Gold Peace Siege (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-10pct-p3`
**Scope:** Hard Rome only (`crates/ai` — zero `crates/core` edits; Easy/Normal and non-Rome lobbies untouched).

## Summary

Building on Part 1 (`#1069`) and Part 2 (`#1145`), and guided by a Turn-71 human Rome playtest save (`legatum-turn-71.legatum.json`), this iteration lifts Hard Rome on current **Rules 122** (`origin/master` `5fa0bbe31` → `068d2b5d7`) from **24/480 (5.00%) → 37/480 (7.71%, +2.71 pp, flips +26/-13, avg VP share Δ +0.73 pp, 0 panics)** across **480 fresh held-out paired 6-player Hard FFA games** covering all 10 rival factions. Across all rulesets tested (Rules 120, 121, and 122), **8/8 independent 240-game cohorts (1,920 paired games)** were positive.

## Key Changes

1. **Tactical veteran preservation & `#1173` (Rules 122) alignment (`params.rs`, `rome_found_now.rs`, `civilians.rs`):**
   - Enabled Hard Rome overrides in `BUILTIN_HARD_FACTION_DECISIONS`: `unit_preservation = 135`, `veteran_value_percent = 50` (protecting Roman veterans that convert into cities), `war_siege = 120`, and `recover_hp = 50`.
   - Uses actual `u.hp == UNIT_HP` / `u.hp < UNIT_HP` with no duplicated pending-heal inference (aligned with Rules 122 `#1173`), covered by an order-generation + `resolve_turn` fixture.
2. **Human Rome playbook (`production.rs`, `rome_found_now.rs`):**
   - Added `rome_capital_melee_stream` so Hard Rome's capital keeps training its initial melee wave (`own_cities == 1`, `turn <= 30`, `tally.army < 5`) unless an at-war non-Barbarian unit is within 4 hexes; raised capital melee cap to `6–8` through `T50` while `< 5` cities.
   - Rotated newly promoted full-HP veterans out of the opening siege to found cities `#2–#6` once Rome fields 5+ unlocked melee units (unless the target is about to fall immediately).
   - Added a `+350` Market/Bank infrastructure pivot (`cities >= 3`, unthreatened, `GPT <= 2`) to stabilize mid-game upkeep.
3. **0-Gold Peace Siege & Siege-covered second wars (`scripted.rs`, `siege_buy.rs`, `rome_second_war.rs`, `research.rs`):**
   - Runs `plan_rome_peace_siege_buys` after `plan_settlers` in `scripted.rs` so viable Roman melee founders always claim their turn first, then pre-equips up to 3 remaining military units in own territory at Peace with 0-Gold `Order::UpgradeSiege` once `Mathematics` is known and Iron is spare.
   - Unified `rome_second_war` walled target selection, staging, and assault on `legatum_core::forecast::siege_cover(self.view(), u) >= walls_level.max(1)` (covering both built-in Industrial/Modern Siege and bought Siege consistently), requiring 2 covering units for selection/staging and restricting walled assaults to covering units (unless `0 HP`).
   - Boosted `Mathematics` (`+180`), `Engineering` (`+120`), and `Machinery` (`+150`) research priorities once `IronWorking` is known.

## Current-Rules Paired Verification (`ai-bench.yml`, Rules 122, plain shipped Hard, 0 panics)

Baseline: `5fa0bbe3172841924ece89c3ad7c379ae41700b9` (`origin/master`, Rules 122) vs. Candidate: `068d2b5d73414ca1acd3a59b89380367c122b0ba` (identical Rust code to PR head; follow-up commit updates docs only):

| Cohort (240g each, 6p rotated, fresh held-out) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Fresh Held-Out Roster A (`230001..230240`) | 10/240 (4.2%) | **15/240 (6.2%)** | +2.1 pp | +12/-7 | +0.14 pp | `48168439026` |
| Fresh Held-Out Roster B (`250001..250240`) | 14/240 (5.8%) | **22/240 (9.2%)** | +3.3 pp | +14/-6 | +1.31 pp | `48168444402` |
| **Pooled Fresh Held-Out (480 games, all 10 rivals)** | **24/480 (5.00%)** | **37/480 (7.71%)** | **+2.71 pp** | **+26/-13** | **+0.73 pp** | — |

- Paired human-play checkpoints (`tools/sim/human_bench.py --mode checkpoints --runs 16`, 12 checkpoints / 192 paired runs vs `6fd25c58b`): `64/192 (33.3%) → 64/192 (33.3%), +0.0 pp, +0/-0` (0 regressions).

## Prior Rules 121 & Rules 120 Runs (0 panics)

- **Rules 121 fresh held-out (`68b2f8674` vs `6f8e55aba`, 480g):** Roster A (`190001..190240`, run `48160019370`) `8/240 (3.3%) → 11/240 (4.6%, +1.2 pp, +8/-5, VP Δ -0.01 pp)`, Roster B (`210001..210240`, run `48160027700`) `18/240 (7.5%) → 24/240 (10.0%, +2.5 pp, +16/-10, VP Δ +0.18 pp)`; pooled `26/480 (5.42%) → 35/480 (7.29%, +1.88 pp, +24/-15)`.
- **Rules 120 dev & held-out (`322a66db` vs `7099fb2e`, 960g, 4/4 cohorts positive):** Dev A (`48126202753`) `17/240 (7.1%) → 20/240 (8.3%)`, Dev B (`48126208510`) `15/240 (6.2%) → 22/240 (9.2%)`, Held-Out A (`48141289286`) `11/240 (4.6%) → 13/240 (5.4%)`, Held-Out B (`48141297139`) `21/240 (8.8%) → 23/240 (9.6%)`; pooled `64/960 (6.67%) → 78/960 (8.12%, +1.46 pp, +52/-38; Roster B pooled 36/480 [7.50%] → 45/480 [9.38%])`.

## What Did Not Generalize (Dropped)

- `v57` (direct `rome_barbarian_approach` walking lone recruits into `ring(1)` of guarded camps): `-0.8 pp` on Roster A — walking into Barbarian first-strike range weakened recruits.
- `v60` (`unit_preservation = 160`, `veteran_value_percent = 80`, `storm_forecast = 2`): `-0.6 pp` pooled — over-preservation made Rome too timid in melee.
- `v61` (`production_building_percent = 115`, `surplus_purchase_percent = 150`): lifted Roster A to `9.2%` but weakened Roster B defense (`6.2%`).
- `v66` (mandatory frontier Castrum on every new colony T35–T110): slowed Markets/Libraries on Roster B (`9.2% → 8.3%`).
- `v67` (loosening Siege `rome_second_war` to `fit >= 3` / `2` defenders): lowered Roster B (`9.2% → 7.9%`).

## Next Steps (`#1049` stays open, target raised to ≥15%)

Part 4+ will target the deeper structural gaps identified in Roster A diagnostics: T10–T35 paired Barbarian XP farming (cutting first-foundation delay from T51 toward T24), early survival Walls when rushed, continuous post-T50 founding, and synchronized stage-then-strike waves to push Hard Rome toward `#1049`'s **≥15%** goal.
