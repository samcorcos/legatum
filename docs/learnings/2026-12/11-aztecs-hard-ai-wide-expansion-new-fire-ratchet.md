# Hard Aztecs Ratchet Round 2: Wide Expansion, Food Infrastructure, and New Fire Coordination (#1460)

## Context & Diagnosis

In the post-Sparta all-13-faction 6-player Hard FFA census (`c568be8b6`, run `48668055616`, 1,024 games), Hard Aztecs sat at **12.2% WR** (`58/476`, 11th of 13). Shard diagnostics (`48662039588` / `48665129337` / `48680942881`) exposed the structural bottleneck:

- **Small late-game empire & lowest population:** Aztecs averaged `4.05–5.32` end cities and `39.4–50.8` Pop despite normal early expansion (`c50 = 2.73`, `c100 = 4.48`), losing `3.52` cities/game.
- **New Fire's 30-population cost (`Action::Swarm`)** wiped out ~60–75% of the empire when fired at 4–5 cities without wide population buffers or same-turn Age-card closing coordination.

## Iterations Tested (`ai-bench.yml`, 6-player all-13-faction Hard FFA vs `c568be8b6`)

| Candidate | Changes | 512g Screen (Aztecs WR Δ, VP Share Δ) | 1,024g Held-Out | Verdict |
|---|---|---:|---:|---|
| `v1` (`6613fec40`, `48662039588`) | `unit_preservation 135/35`, `recover_hp 50`, `army_hard_extra = 2`, Food `hard_core_infra`, `win_plan` guards | `-0.2 pp`, `+0.66 pp` | — | Dropped timid combat knobs (`Cap 3.09 -> 2.73`). |
| `v2` (`29b42bf35`, `48665129337` / `48668170185`) | Dropped timid combat knobs; `late_percent 80 -> 95` | `+1.4 pp`, `+0.38 pp` | `+1.0 pp`, `-0.56 pp` | `late_percent = 95` left unbanked New Fire VP in losing games. |
| `v3` (`8a7ded100`, `48672234072` / `48674818533`) | `New Fire` + instant Age-card coordination, `late_percent = 88`, `aggression 20 -> 35` | `+1.8 pp`, `+0.27 pp` | `+0.4 pp`, `+0.00 pp` | Higher `aggression = 35` washed out gains. |
| `v4` (`2a3d4d720`, `48678572519`) | `+120` Flower Wars pop gain in `joint_tactics::score_delta` | `-3.9 pp` (`p = 0.031`) | — | Reverted; melee suicide-charged for Pop. |
| **`v5` (`1ad1fb279`, `48680942881` / `48683744464`)** | Wide expansion (`Knobs(95,58,95,100,25)`, `settler_open_cities = 6`, `settler_chain_priority = 1200`, `settler_min_site_score = 40`), `walls_near_enemy_bonus = 150`, `army_hard_extra = 2`, `production_building_percent = 115`, `research_science_percent = 115`, `research_economy_percent = 110`, Food `hard_core_infra`, `New Fire` + instant Age-card coordination at `late_percent = 85`, `win_plan` `dogpile_peace` + era floor + `fresh_value` | **`+1.2 pp` (`14.5% -> 15.6%`), `+0.35 pp`** | **`+3.6 pp` (`14.6% -> 18.2%`, `p = 0.008`), `+0.93 pp`** | **Shipped (PR #1461).** |

## Shipped Changes (`crates/ai/` only, `-4` net total / `-14` net production lines)

1. **Wide expansion & frontier survivability (`knobs.rs`, `params.rs`, `production.rs`):** Hard Aztecs base knobs `(75,55,90,100,20) -> (95,58,95,100,25)`, `army_hard_extra 1 -> 2`, `walls_near_enemy_bonus = 150`, `settler_open_cities = 6`, `settler_chain_priority = 1200`, `settler_min_site_score = 40`, `production_building_percent = 115`, `research_science_percent = 115`, `research_economy_percent = 110`, plus Food buildings (`Granary`/`Mill`/`Supermarket`) in `hard_core_infra`. Shard 0–3 telemetry (`48680942881`) confirmed `endC 5.32 -> 6.10` (`+0.78`), `pop 50.8 -> 58.6` (`+7.8`), `cities_lost 3.52 -> 3.03` (`-0.49`), and `techs 39.4 -> 40.4`.
2. **New Fire + instant Age-card closing coordination (`goal_actions.rs`):** `with_goal_actions_for_difficulty` passes `queued_instant_age_card_vp` to `swarm_now` for Hard Aztecs; `swarm_now` checks `projected_vp = vp + pending_vp < target && projected_vp + points >= target` so `New Fire` fires immediately only when needed alongside queued instant Age cards to start a Victory Hold (skipping the 30-pop sacrifice early when queued cards alone already reach `target`), while keeping the late-game `late_percent = 85` (T255) window open.
3. **`win_plan` guards (`search/win_plan.rs`):** Adds `Faction::Aztecs` to multi-front `dogpile_peace`, Part B era-current floor (`unit_era_tier + 1 >= era`), and `army::fresh_value` unit scoring.
4. **Net-zero `#1160` line budget:** Compacted redundant helpers in `goal_actions.rs` and `search/win_plan.rs` with zero behavior change (`-4` net total lines, `-14` net production lines in `crates/ai/`).

## Verification

- **Revised-candidate same-base 512-game 6-player all-13-faction Hard FFA (`ai-bench.yml`, run `48695535802`, `4c450ee35` vs pinned `origin/master ed4a46c74`, `players=6`, `include_faction=Aztecs`, seeds `7810001..7810512`, 0 panics):** Hard Aztecs **`74/512 (14.5%) -> 94/512 (18.4%)` (observed `+3.9 pp` [+27.0% rel], McNemar `+61/-41`, `p = 0.059`, `VP Share Δ +0.94 pp`)**.
- **Earlier pre-guard `v5` untouched 1,024-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, run `48683744464`, `1ad1fb279` vs `c568be8b6`, `players=6`, `include_faction=Aztecs`, seeds `6810001..6811024`, 0 panics):** Hard Aztecs **`149/1,024 (14.6%) -> 186/1,024 (18.2%)` (`+3.6 pp` [+24.8% rel], McNemar `+112/-75`, `p = 0.008`, `VP Share Δ +0.93 pp`)** (earlier 512g screen `48680942881`: `74/512 -> 80/512`, `+1.2 pp`, `VP Share Δ +0.35 pp`; pooled earlier 1,536g `223/1,536 -> 266/1,536`, `+2.8 pp`).
- **Exact-head unified 3-part `tools/sim/human_bench.py` gate (`ed4a46c74` -> final code head `4c450ee35`, posted on [PR #1461](https://github.com/samcorcos/legatum/pull/1461)):** **`Gate: PASS`**.
- **Hygiene:** Zero `crates/core` edits; `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib`, `12/12` `determinism` tape pins, and `tools/gates/check.py --checks-only` all PASS.
