# Hard Russia: Mass Conscription swarm, Zemstvo/core infra & Scorched Earth closer (#1885)

Date: 2026-12-15
PR: #1886 (`gemini/hard-russia-playbook`)
Baseline: `origin/master` `5950b9e7871c68baf3db9fd81b4e0211d67e3f7c`
Verified candidate: `dffdb31c17cff7f05dad486ce0183e29e861ef07` (followed by behavior-identical comment compaction to `-1` net line in `crates/ai/`)

## Diagnosis

In the post-#1974 1,600-game 6-player FFA all-13-faction census (`49564733187`), Hard Russia ranked **#13/13 (12.4% WR, 88/708)**. On `master`, Hard Russia had zero Hard-specific knob or decision overrides, still ran its stock `(75, 70, 65, 85, 55)` knobs after the `-10%` Mass Conscription combat-strength penalty (#1863), was omitted from `hard_core_infra` (`want_core` for Granary/Zemstvo, Workshop/Forge/Factory, Library/University/ResearchLab, and Market/Bank), only gave Scorched Earth tile improvements a `+65` push, and blocked Scorched Earth under city threat even when firing it immediately started a winning VP hold.

## Iterations (512-game 6-player FFA screen, `include_faction=russia`, seeds `9390001..9390512`)

- **v11 (`7292dbfc`, run `49617174297`):** `HARD_RUSSIA_BASE_KNOBS = (88, 68, 95, 100, 48)`, 6-city opening, `feudalism_bias = 180` (Zemstvo), `want_core` infra, `army_hard_extra = 3`, `army_war_extra = 2`, `surplus_purchase_percent = 180`, walled-target avoidance, Scorched Earth winning-hold closer -> **`+1.0 pp` (`60/512 -> 65/512`, `VP Share Δ +0.84 pp`)**.
- **v12 (`7d5753ee`, run `49621788548`):** Failed screen testing a defensive/pop-preserving bundle (`(90, 56, 95, 100, 32)`, `pop <= 3` conscription block, dropped `army_extra`/`surplus_purchase`, added `unit_preservation = 145` & `door_defense = 150`) -> **`-1.8 pp` (`60/512 -> 51/512`, `VP Share Δ -0.23 pp`)**. Because several settings changed together, this failed screen did not isolate a single cause, so we returned to the positive `v11` foundation.
- **v13 (`dffdb31c`, run `49625774373`):** Built on `v11`: `(88, 72, 95, 100, 52)`, `army_hard_extra = 5`, `army_war_extra = 4`, `surplus_purchase_percent = 240` (raising the surplus Gold purchase threshold from 2× to 2.4× the already 50%-discounted cost at `production.rs:6544`; the faction rule supplies the 50% discount), `chain_press = 1`, `open_followup = 1`, `walled_prize = 1`, dropped `production_building_percent = 115` so `want_core` handles buildings without starving the swarm, and raised Hard `russia_goal_push` to `160` from Turn 60+ -> **`+3.1 pp` (`60/512 -> 76/512`, `+49/-33`, `p = 0.097`, `VP Share Δ +1.21 pp`)**.

## Untouched 2,048-Game 6-Player FFA Held-Out Verification

4 × 512 paired games (`players=6`, `include_faction=russia`, fresh untouched seeds `9560001..9562048`, `5950b9e7871c68baf3db9fd81b4e0211d67e3f7c` vs `dffdb31c17cff7f05dad486ce0183e29e861ef07`, 0 panics):

| Block | Run ID | Seeds | Baseline | Candidate | Delta | Flips | VP Share Δ |
|---|---|---|---:|---:|---:|---:|---:|
| 1 | `49629877168` | `9560001..9560512` | 55/512 (10.7%) | 79/512 (15.4%) | +4.7 pp | +56/-32 | +0.96 pp |
| 2 | `49629882551` | `9560513..9561024` | 70/512 (13.7%) | 88/512 (17.2%) | +3.5 pp | +57/-39 | -0.32 pp |
| 3 | `49629890113` | `9561025..9561536` | 51/512 (10.0%) | 71/512 (13.9%) | +3.9 pp | +53/-33 | +0.87 pp |
| 4 | `49629896828` | `9561537..9562048` | 65/512 (12.7%) | 74/512 (14.5%) | +1.8 pp | +49/-40 | +0.57 pp |
| **Pooled** | — | **2,048 games** | **241/2048 (11.77%)** | **312/2048 (15.23%)** | **+3.47 pp** | **+215/-144 (`p = 0.000211`)** | **+0.52 pp** |

## Safety & Ship Gates

- **3-part `tools/sim/human_bench.py`:** `proxy` `16/16 -> 16/16` (`Gate: PASS`), `checkpoints` `Gate: PASS`, `replay` (`64` salts) `Gate: PASS` (zero regressions).
- **Determinism & pins:** `12/12` `determinism` tests PASS, `scripted_hard_city_fire_tape_is_pinned` PASS, `0` `crates/core` edits.
- **Line budget (#1160):** `+47 / -48` (`-1` net production & total lines in `crates/ai/`).
