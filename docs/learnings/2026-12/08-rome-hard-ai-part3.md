# Hard Rome AI Part 3 — Veteran Preservation, Capital Melee Stream, and 0-Gold Peace Siege (Refs #1049)

**Date:** 2026-12-08
**Branch:** `gemini/rome-ai-10pct-p3`
**Scope:** Hard Rome only (`crates/ai` — zero `crates/core` edits; Easy/Normal and non-Rome lobbies untouched).

## Summary

Building on Part 1 (`#1069`) and Part 2 (`#1145`), and guided by a Turn-71 human Rome playtest save (`legatum-turn-71.legatum.json`), this iteration (`v57`–`v67`) lifts Hard Rome on Rules 120 from **6.67% → 8.12% (+1.46 pp, flips +52/-38)** across **960 paired 6-player Hard FFA games** (4/4 independent 240-game cohorts positive, **0 panics**), with **Roster B reaching 9.38% (45/480)**.

## Key Changes

1. **Tactical veteran preservation & war discipline (`params.rs`, `rome_found_now.rs`):**
   - Enabled Hard Rome overrides in `BUILTIN_HARD_FACTION_DECISIONS`: `unit_preservation = 135`, `veteran_value_percent = 50` (protecting Roman veterans that convert into cities), `war_siege = 120`, and `recover_hp = 50` (post-rebase after `master` retired `war_garrison`).
   - Recognized pending Phase-1 `Order::PromoteUnit` (`+20 HP` heal) in `rome_found_now::rome_veteran` so newly promoted 80–99 HP veterans found on the same turn instead of wasting a turn resting.
2. **Human Rome playbook (`production.rs`, `rome_found_now.rs`):**
   - Added `rome_capital_melee_stream` so Hard Rome's capital keeps training its initial melee wave (`own_cities == 1`, `turn <= 30`, `tally.army < 5`) instead of diverting 12+ turns into peacetime Archer + Walls unless an at-war non-Barbarian unit is within 4 hexes; raised capital melee cap to `6–8` through `T50` while `< 5` cities.
   - Rotated newly promoted veterans out of the opening siege to found cities `#2–#6` once Rome fields 5+ unlocked melee units (unless the target is about to fall immediately).
   - Added a `+350` Market/Bank infrastructure pivot (`cities >= 3`, unthreatened, `GPT <= 2`) to stabilize mid-game upkeep.
3. **0-Gold Peace Siege & Siege-covered second wars (`siege_buy.rs`, `rome_second_war.rs`, `research.rs`):**
   - Pre-equips up to 3 military units in own territory at Peace with 0-Gold `Order::UpgradeSiege` once `Mathematics` is known and Iron is spare (`plan_rome_peace_siege_buys`), so Roman armies march out already ignoring Walls.
   - Allowed `rome_second_war` to target walled cities when Hard Rome fields 2+ fit Siege-equipped melee units whose `siege_tier` covers `city.walls_level`, requiring 2 staged Siege melee before declaring and restricting walled assaults to Siege-equipped units (unless the city is at `0 HP`).
   - Boosted `Mathematics` (`+180`), `Engineering` (`+120`), and `Machinery` (`+150`) research priorities once `IronWorking` is known.

## Paired Verification (`ai-bench.yml`, Rules 120, plain shipped Hard, 0 panics)

Baseline: `322a66db` (`master` post-`#1145`) vs. Candidate: `7099fb2e` (`v65`):

| Cohort (240g each, 6p rotated) | Baseline | Candidate | Δ WR | Flips | VP Share Δ | Run |
|---|---:|---:|---:|---:|---:|---|
| Dev Roster A (`50001..50240`) | 17/240 (7.1%) | **20/240 (8.3%)** | +1.2 pp | +13/-10 | +0.59 pp | `48126202753` |
| Dev Roster B (`70001..70240`) | 15/240 (6.2%) | **22/240 (9.2%)** | +2.9 pp | +14/-7 | +0.88 pp | `48126208510` |
| Fresh Held-Out Roster A (`150001..150240`) | 11/240 (4.6%) | **13/240 (5.4%)** | +0.8 pp | +10/-8 | -0.42 pp | `48141289286` |
| Fresh Held-Out Roster B (`170001..170240`) | 21/240 (8.8%) | **23/240 (9.6%)** | +0.8 pp | +15/-13 | -0.17 pp | `48141297139` |
| **Pooled (960 games, all 10 rivals)** | **64/960 (6.67%)** | **78/960 (8.12%)** | **+1.46 pp** | **+52/-38** | **+0.22 pp** | — |

- Roster B pooled (480g): `36/480 (7.50%) → 45/480 (9.38%, +1.88 pp, +29/-20)`.
- Roster A pooled (480g): `28/480 (5.83%) → 33/480 (6.88%, +1.04 pp, +23/-18)`.
- Paired human-play checkpoints (`tools/sim/human_bench.py --mode checkpoints --runs 16`, 12 checkpoints / 192 paired runs vs `origin/master`): verified on exact PR head (0 regressions).

## What Did Not Generalize (Dropped)

- `v57` (direct `rome_barbarian_approach` walking lone recruits into `ring(1)` of guarded camps): `-0.8 pp` on Roster A — walking into Barbarian first-strike range weakened recruits.
- `v60` (`unit_preservation = 160`, `veteran_value_percent = 80`, `storm_forecast = 2`): `-0.6 pp` pooled — over-preservation made Rome too timid in melee.
- `v61` (`production_building_percent = 115`, `surplus_purchase_percent = 150`): lifted Roster A to `9.2%` but weakened Roster B defense (`6.2%`).
- `v66` (mandatory frontier Castrum on every new colony T35–T110): slowed Markets/Libraries on Roster B (`9.2% → 8.3%`).
- `v67` (loosening Siege `rome_second_war` to `fit >= 3` / `2` defenders): lowered Roster B (`9.2% → 7.9%`).

## Next Steps (`#1049` stays open)

Roster B is at **9.38%** and pooled WR is **8.12%**. Part 4 will target the remaining Roster A gap (`6.88% → 10%+`) against high-science late-game leaders (Athens, Germany, India).
