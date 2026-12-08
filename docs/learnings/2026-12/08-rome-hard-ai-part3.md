# Hard Rome AI Part 3 — Veteran Preservation, Capital Melee Stream, and 0-Gold Peace Siege (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-10pct-p3`
**Scope:** Hard Rome only (`crates/ai` — zero `crates/core` edits; Easy/Normal and non-Rome lobbies untouched).

## Summary

Building on Part 1 (`#1069`) and Part 2 (`#1145`), and guided by a Turn-71 human Rome playtest save (`legatum-turn-71.legatum.json`), this iteration lifts Hard Rome on current **Rules 121** (`origin/master` `68b2f8674` → `6f8e55aba`) from **26/480 (5.42%) → 35/480 (7.29%, +1.88 pp, flips +24/-15, avg VP share Δ +0.09 pp, 0 panics)** across **480 fresh held-out paired 6-player Hard FFA games** covering all 10 rival factions (**Roster B reaching 24/240 = 10.0%**). Earlier Rules 120 screening/held-out runs (`v65`, `7099fb2e` vs `322a66db`, 960 games) likewise won 4/4 cohorts (`64/960 [6.67%] → 78/960 [8.12%, +1.46 pp]`).

## Key Changes

1. **Tactical veteran preservation & war discipline (`params.rs`, `rome_found_now.rs`):**
   - Enabled Hard Rome overrides in `BUILTIN_HARD_FACTION_DECISIONS`: `unit_preservation = 135`, `veteran_value_percent = 50` (protecting Roman veterans that convert into cities), `war_siege = 120`, and `recover_hp = 50`.
   - Kept wounded-veteran founding/rest strictly on actual `u.hp == UNIT_HP` (no duplicated pending-heal inference, aligning cleanly with Rules 122 `#1173`), covered by an order-generation + `resolve_turn` fixture.
2. **Human Rome playbook (`production.rs`, `rome_found_now.rs`):**
   - Added `rome_capital_melee_stream` so Hard Rome's capital keeps training its initial melee wave (`own_cities == 1`, `turn <= 30`, `tally.army < 5`) unless an at-war non-Barbarian unit is within 4 hexes; raised capital melee cap to `6–8` through `T50` while `< 5` cities.
   - Rotated newly promoted veterans out of the opening siege to found cities `#2–#6` once Rome fields 5+ unlocked melee units (unless the target is about to fall immediately).
   - Added a `+350` Market/Bank infrastructure pivot (`cities >= 3`, unthreatened, `GPT <= 2`) to stabilize mid-game upkeep.
3. **0-Gold Peace Siege & Siege-covered second wars (`scripted.rs`, `siege_buy.rs`, `rome_second_war.rs`, `research.rs`):**
   - Runs `plan_rome_peace_siege_buys` after `plan_settlers` in `scripted.rs` so viable Roman melee founders always claim their turn first, then pre-equips up to 3 remaining military units in own territory at Peace with 0-Gold `Order::UpgradeSiege` once `Mathematics` is known and Iron is spare.
   - Allowed `rome_second_war` to target walled cities when Hard Rome fields 2+ fit Siege-equipped melee units whose `siege_tier` covers `city.walls_level`, requiring 2 staged Siege melee before declaring and restricting walled assaults to Siege-equipped units (unless the city is at `0 HP`).
   - Boosted `Mathematics` (`+180`), `Engineering` (`+120`), and `Machinery` (`+150`) research priorities once `IronWorking` is known.

## Current-Rules Paired Verification (`ai-bench.yml`, Rules 121, plain shipped Hard, 0 panics)

Baseline: `68b2f86748e6e061be6dba39ee98080140688dcb` (`origin/master`) vs. Candidate: `6f8e55abaf177560dcaba957cce9f89a662b5382` (identical Rust code to PR head; follow-up commit updates docs only):

| Cohort (240g each, 6p rotated, fresh held-out) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Fresh Held-Out Roster A (`190001..190240`) | 8/240 (3.3%) | **11/240 (4.6%)** | +1.2 pp | +8/-5 | -0.01 pp | `48160019370` |
| Fresh Held-Out Roster B (`210001..210240`) | 18/240 (7.5%) | **24/240 (10.0%)** | +2.5 pp | +16/-10 | +0.18 pp | `48160027700` |
| **Pooled Fresh Held-Out (480 games, all 10 rivals)** | **26/480 (5.42%)** | **35/480 (7.29%)** | **+1.88 pp** | **+24/-15** | **+0.09 pp** | — |

- Paired human-play checkpoints (`tools/sim/human_bench.py --mode checkpoints --runs 16`, 12 checkpoints / 192 paired runs vs `6fd25c58b`): `64/192 (33.3%) → 64/192 (33.3%), +0.0 pp, +0/-0` (0 regressions).

## Historical Rules 120 Development & Held-Out Runs (`7099fb2e` vs `322a66db`, 0 panics)

| Cohort (240g each, 6p rotated) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Dev Roster A (`50001..50240`) | 17/240 (7.1%) | **20/240 (8.3%)** | +1.2 pp | +13/-10 | +0.59 pp | `48126202753` |
| Dev Roster B (`70001..70240`) | 15/240 (6.2%) | **22/240 (9.2%)** | +2.9 pp | +14/-7 | +0.88 pp | `48126208510` |
| Fresh Held-Out Roster A (`150001..150240`) | 11/240 (4.6%) | **13/240 (5.4%)** | +0.8 pp | +10/-8 | -0.42 pp | `48141289286` |
| Fresh Held-Out Roster B (`170001..170240`) | 21/240 (8.8%) | **23/240 (9.6%)** | +0.8 pp | +15/-13 | -0.17 pp | `48141297139` |
| **Pooled (960 games, all 10 rivals)** | **64/960 (6.67%)** | **78/960 (8.12%)** | **+1.46 pp** | **+52/-38** | **+0.22 pp** | — |

- Rules 120 Roster B pooled (480g): `36/480 (7.50%) → 45/480 (9.38%, +1.88 pp, +29/-20)`.
- Rules 120 Roster A pooled (480g): `28/480 (5.83%) → 33/480 (6.88%, +1.04 pp, +23/-18)`.

## What Did Not Generalize (Dropped)

- `v57` (direct `rome_barbarian_approach` walking lone recruits into `ring(1)` of guarded camps): `-0.8 pp` on Roster A — walking into Barbarian first-strike range weakened recruits.
- `v60` (`unit_preservation = 160`, `veteran_value_percent = 80`, `storm_forecast = 2`): `-0.6 pp` pooled — over-preservation made Rome too timid in melee.
- `v61` (`production_building_percent = 115`, `surplus_purchase_percent = 150`): lifted Roster A to `9.2%` but weakened Roster B defense (`6.2%`).
- `v66` (mandatory frontier Castrum on every new colony T35–T110): slowed Markets/Libraries on Roster B (`9.2% → 8.3%`).
- `v67` (loosening Siege `rome_second_war` to `fit >= 3` / `2` defenders): lowered Roster B (`9.2% → 7.9%`).

## Next Steps (`#1049` stays open, target raised to ≥15%)

Roster B reached **10.0%** on Rules 121 while Roster A remains at **4.6%** against India/Germany/Athens/Aztecs. Part 4+ will target systematic paired Barbarian XP farming, synchronized stage-then-strike waves, Settler sniping, and mid-game city/science conversion to push Hard Rome toward `#1049`'s **≥15%** goal.
