# Hard Inca AI: 0-Gold Upgrades, Mit'a Tech Valuation, and Core Infrastructure

**Date:** 2026-12-10
**Branch / PR:** `gemini/inca-ratchet-s1` / PR #1296 (Closes #1287, Refs #1160)
**Scope:** Hard Inca only (`crates/ai/` only; zero `crates/core` edits; Easy/Normal and non-Inca lobbies unchanged)

## Diagnosis

In post-Rules-130 6-player Hard FFA telemetry, Hard Inca trailed near the bottom (~10% WR vs 16.7% 6-player expectation) despite moneyless free upgrades (`no_gold_rules`) and `+25%` Mit'a city Production. Inspecting the search layer (`crates/ai/src/search/`) and city production (`crates/ai/src/production.rs`) alongside shard telemetry (`Bld = 46.0` vs `62–76` for top Hard factions) revealed four structural Hard-Inca bugs:

1. **`search/win_plan.rs::refine_gold_spending` skipped all 0-Gold Inca upgrades:** Part A gated the entire upgrade loop on `available_gold > upgrade_reserve` (80 Gold) and skipped any unit with `cost <= 0`. Because Inca always has 0 Gold and `upgrade_cost == Some(0)`, `win_plan` never upgraded idle Inca units.
2. **`search/joint_tactics.rs::choose` did not lock scripted `UpgradeUnit` / `UpgradeSiege` orders for Inca:** Only Rome preserved scripted upgrades in `fixed_units`, allowing tactical search to overwrite scripted free Inca upgrades with ordinary moves.
3. **`search/win_plan.rs::tech_intrinsic_value` mispriced Inca unlocks:** It valued Gold yields (worthless under `no_gold_rules`), ignored Inca's `+25%` Mit'a Production bonus (`INCA_MITA_PRODUCTION_PERCENT`) and Food-driven Imperial Granaries growth, and underweighted the tempo spike of free unit-upgrade techs (`110` vs `180` per upgradable unit).
4. **Missing `hard_core_infra` and multi-front `dogpile_peace`:** Because Inca cannot Gold-buy buildings, omitting Hard Inca from `production.rs::hard_core_infra` (`!threatened && t.army >= cities`) left Inca finishing with only ~46 buildings/game, and omitting Inca from `win_plan.rs::refine_diplomacy`'s `dogpile_peace` left it stuck in multi-front wars.

## Changes (`crates/ai/`, strict `#1160` net-zero budget)

- **`crates/ai/src/search/win_plan.rs`:**
  - `refine_gold_spending` Part A: allow `no_gold` (Inca) to enter when `available_gold == 0`, accept `cost == 0` (`cost.max(1)` denominator), and bypass the Gold reserve check when `no_gold && cost == 0`.
  - `tech_intrinsic_value`: under `no_gold_rules`, zero out Gold yield valuation, apply `+INCA_MITA_PRODUCTION_PERCENT` to Production, weight Food `1.0x` instead of `0.5x`, and raise per-upgradable-unit tech value from `110` to `180`.
  - `refine_diplomacy`: add `Faction::Inca` to `dogpile_peace` (`active_wars >= 2 && (army_gap < 0 || threatened_cities > 0)`).
- **`crates/ai/src/search/joint_tactics.rs`:** Preserve scripted `FoundCity` / `UpgradeUnit` / `UpgradeSiege` in `fixed_units` for `Faction::Inca` alongside `Faction::Rome` (keeping Rome's `own_cities <= 3` founder-march lock Rome-only).
- **`crates/ai/src/production.rs`:** Add Hard Inca to `hard_core_infra` (`+250` for `Granary | Mill | Supermarket | Workshop | Forge | Factory | Library | University | ResearchLab | Roadworks`, gated on `!threatened && t.army >= cities`).
- **Dead-code retirement (`#1160` net-zero line budget):** Retire always-off Class B gene `early_settler_escort` to `@retired` in `params.rs` (removing dead escort branches in `civilians.rs` and `hard_defense.rs`) and delete uncalled `ScriptedBrain::offline_review_copy` and `ScriptedBrain::alarm_diagnosis` in `scripted.rs`.

## Verification

- **Untouched 1,024-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, run `48637113311`, `689e29153` vs pinned `origin/master 222b92eab`, `players=6`, `include_faction=Inca`, seeds `6110001..6111024`, 0 panics):**
  - **Inca: `99/1,024 (9.7%) -> 119/1,024 (11.6%)` (`+2.0 pp` / `+20.2% rel`, flips `+84/-64`, McNemar `p = 0.118`, `VP Share Δ +0.63 pp`).**
- **Prior pre-cleanup `v28` 6-player Hard FFA (`c10f4a609` vs `5406b4208`, 0 panics):**
  - 512g screen (`5310001..5310512`, run `48626989092`): `63/512 (12.3%) -> 72/512 (14.1%, +1.8 pp, +41/-32, VP Share Δ +0.22 pp; Alive 70.3% -> 73.4%, EndC 5.15 -> 5.58, Bld 46.1 -> 51.0)`.
  - 1,024g untouched held-out (`5910001..5911024`, run `48630495402`): `103/1,024 (10.1%) -> 138/1,024 (13.5%, +3.4 pp / +34.0% rel, +83/-48, p = 0.003, VP Share Δ +0.64 pp)`.
- **Exact-head unified 3-part public human gate (`tools/sim/human_bench.py`, `origin/master 222b92eab` -> final PR head):** **`Gate: PASS`** (Proxy `16/16 -> 16/16`, Checkpoints `86/224 -> 86/224` `+0/-0`, Replays `+0.0` across 192 runs/mode).
- **Determinism & hygiene:** `12/12` `determinism` tests pass with zero tape-pin changes (Easy/Normal and Hard pins byte-identical), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `tools/gates/check.py` all PASS.
