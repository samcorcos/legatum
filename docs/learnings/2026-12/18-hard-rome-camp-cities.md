# Hard Rome: Camp-to-City Expansion (`#2228`, PR `#2231`)

**Date:** 2026-12-18  
**Baseline:** `5e36d5608161953540b2770e199646995ede7713` (Rules 163, post-#2216 Rome Camp-to-City & #2214 start biases)  
**Candidate (`v2`):** `1aff8b4cb2a0109bda9abb85c4f658d041919731` (Hard Rome only, gated behind `DecisionParams::rome_camp_cities = 1`)

## Root Cause
After Rules 162 (#2216) replaced Rome's special XP bonuses with **Camp-to-City** (any non-Scout Roman military unit clearing a legal barbarian camp turns it into a pop-1 Roman city without consuming the unit), Hard AI Rome still had three blind spots written for the old veteran-only rules:
1. `military.rs::rome_barbarian_xp_hunt` restricted camp hunting to `level == 0` melee units and shut off completely once `Colonia Victrix` was built.
2. `barbarians.rs::clear_barbarian_camps` allowed Roman `Scout`s to clear empty legal camps (trading a free city for 50 Gold).
3. Neither pass distinguished `known_legal_site` camps (free city) from illegal camps (50 Gold) or roaming barbarians; and in `v1`, checking only `win_chance >= 60` (1-hit kill) caused adjacent Spearmen to shuffle around full-HP camp guards instead of attacking on a favorable trade, while ranged units walked to range 1 instead of shooting.

## Fix (`v2`)
- Added `DecisionParams::rome_camp_cities` (default `0`, Hard Rome `1`; Easy/Normal and `human_bench.py --seat-arm off` untouched).
- `barbarians.rs`: added `rome_camp_cities_on()` and `rome_legal_camp_site(pos)`. In `clear_barbarian_camps`, legal camps get priority and `CAMP_RANGE + 4`, exclude `UnitKind::Scout`, allow `hp >= 40` on empty legal camps, and send the closest non-Scout combat unit.
- `military.rs::rome_barbarian_xp_hunt`: added Pass 0 (active even after `Colonia Victrix` while `own_cities < 8`) to claim empty legal camps with any non-Scout combat unit (`hp >= 40`), let ranged units `strike` guarded legal camps from range 2, and let adjacent melee/mounted units attack full-HP camp guards whenever `loss_chance <= 15`, `hp_after >= 25`, and `expected_damage_to_defender > expected_damage_to_attacker`.

## Verification
- **512g 6-player fixed-lobby screens (`820001..820512`, 0/0 panics):**
  - `v1` (`50405989658`): Rome `68/512 (13.3%) -> 75/512 (14.6%)` (`+1.4 pp`, `+38/-31`, `VP Share Δ +0.23 pp`)
  - `v2` (`50409074848`): Rome `68/512 (13.3%) -> 72/512 (14.1%)` (`+0.8 pp`, `+48/-44`, `VP Share Δ +0.86 pp`)
- **Pre-declared untouched 2,048-game 6-player all-13-faction held-out (`random_all_factions=true`, `830001..832048`, 0/0 panics):**
  - Run 1 (`50411296942`, `830001..831024`): Rome `68/507 (13.4%) -> 73/507 (14.4%)` (`+1.0 pp`, `+44/-39`, `VP Share Δ +0.52 pp`)
  - Run 2 (`50411303111`, `831025..832048`): Rome `57/465 (12.3%) -> 75/465 (16.1%)` (`+3.9 pp`, `+52/-34`, `p = 0.066`, `VP Share Δ +2.02 pp`)
  - **Pooled 2,048g (`972` Rome seats):** **`125/972 (12.86%) -> 148/972 (15.23%)`** (**`+2.37 pp` / `+18.4%` rel**, flips `+96/-73`, exact two-sided McNemar `p = 0.0903`, weighted **`VP Share Δ +1.24 pp`**).
- **Unified 3-part `tools/sim/human_bench.py`** (`--base-params {"rome_camp_cities": 0}` vs `--cand-params {"rome_camp_cities": 1}`): **`Gate: PASS`** — `proxy` `16/16 -> 16/16`, `checkpoints` `90/224 -> 90/224`, `replay` `rome-3` `held_out` `race cities` **`5.3 -> 5.8 (+0.6)`**, `rome-1` `5.5 -> 5.7 (+0.2)`, pooled `all race cities` `5.1 -> 5.2 (+0.1)`, zero regressions.
- **Determinism & tests:** `1,165/1,165` `legatum-ai` tests, `12/12` `determinism` tape pins, and `2/2` pinned runner tests pass with zero tape changes.
