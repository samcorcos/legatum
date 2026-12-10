# Hard Sparta AI: Peacetime Guard (`army_hard_extra = 2`), Core Infrastructure, and Multi-Front Peace

**Date:** 2026-12-10
**Branch / PR:** `gemini/sparta-ratchet-s2` / PR #1456 (Closes #1050, Refs #1160)
**Scope:** Hard Sparta only (`crates/ai/` only; zero `crates/core` edits; Easy/Normal and non-Sparta lobbies unchanged)

## Diagnosis

In post-Rules-130 6-player Hard FFA telemetry, Hard Sparta led all 13 factions in captures (`5.44–5.76/game`) and net captures with low city losses (`3.01/game`) and `6.31` ending cities, yet trailed near the bottom (`12.9–14.8%` WR vs `16.7%` 6-player expectation) with the lowest Gold peak (`447`) and second-lowest building count (`44.8–47.9` vs `60–93` for top Hard factions).

Three levers addressed Sparta's `+50%` civilian-building cost drawback and mid-game conversion:
1. **Peacetime guard & conquest tempo (`army_hard_extra`: `0 -> 2`, `second_front_temperament`: `0 -> 25`):** Hard Sparta's prior retune had set `army_hard_extra = 0` (leaving peacetime empires under-guarded relative to the shared Hard default `2`) and clamped `second_front_temperament` to `0`. Restoring `army_hard_extra = 2` (matching shared Hard default) and stock `second_front_temperament = 25` keeps Sparta's capture tempo while maintaining a solid peacetime army floor.
2. **Core infrastructure (`hard_core_infra` + building/science weights):** Unthreatened Spartan cities with `t.army >= cities` lacked the `+250` core Food/Production/Science/Gold building boost, and adding `production_building_percent = 120`, `research_science_percent = 115`, `research_economy_percent = 110` helps conquered cities convert into VP despite the `+50%` civilian building cost.
3. **Multi-front `dogpile_peace`:** Adding `Faction::Sparta` to `win_plan::refine_diplomacy`'s `dogpile_peace` (`active_wars >= 2 && (army_gap < 0 || threatened_cities > 0)`) prevents 2-front collapses without throttling 1v1 conquest.

### Iterations
- **`v1` (`af9c25029`, 512g 6p screen `48640414007`):** Added `hard_core_infra` (without Food) + `dogpile_peace` + `second_front_temperament = -50`. Raised `Alive` (`71.1% -> 75.8%`) and `VP Share Δ` (`+1.00 pp`), but `second_front_temperament = -50` throttled conquest (`Cap 5.44 -> 4.55`, `EndC 6.31 -> 5.71`, WR `+0.2 pp`).
- **`v2` (`a6daaef0f`, 512g 6p screen `48644418335`):** Restored stock `second_front_temperament = 25`, raised `army_hard_extra` from `0 -> 2`, set `production_building_percent = 120` / `research_science_percent = 115` / `research_economy_percent = 110`, and added `Granary | Mill | Supermarket` to Sparta's `hard_core_infra`. Improved to `75/512 (14.6%) -> 81/512 (15.8%, +1.2 pp, VP Share Δ +1.08 pp)` with `EndC 6.31 -> 6.52`, `Bld 44.8 -> 47.9`, and `GoldPeak 447 -> 519`.
- **`v3` (`4b0cb4a27`, 512g 6p screen `48647878837`):** Lowering `army_hard_extra` to `1` cut peacetime security too thin (`+0.2 pp`, `VP Share Δ +0.56 pp`), confirming `v2` (`army_hard_extra = 2`) as the right balance.

## Changes (`crates/ai/`, `#1160` net-zero budget)

- **`crates/ai/src/params.rs` (`BUILTIN_HARD_FACTION_DECISIONS`):** Hard Sparta sets `army_hard_extra = 2` (up from `0` to match the shared Hard default), restores stock `second_front_temperament = 25` (removing the `0` override), and sets `production_building_percent = 120`, `research_science_percent = 115`, `research_economy_percent = 110` (Easy/Normal keep `BUILTIN_FACTION_DECISIONS`).
- **`crates/ai/src/production.rs` (`item_base_value`):** Adds Hard Sparta to `hard_core_infra` (`+250` for `Granary | Mill | Supermarket | Workshop | Forge | Factory | Library | University | ResearchLab | Market | Bank`, gated on `!threatened && t.army >= cities`) and compacts the shared `hard_core_infra` / Rome-guard block (`-16` net lines in `crates/ai/`).
- **`crates/ai/src/search/win_plan.rs` (`refine_diplomacy`):** Adds `Faction::Sparta` to multi-front `dogpile_peace` (`active_wars >= 2 && (army_gap < 0 || threatened_cities > 0)`).

## Verification

- **Untouched 1,024-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, run `48655369708`, `a6daaef0f` vs pinned `master 222b92eab`, `players=6`, `include_faction=Sparta`, seeds `6310001..6311024`, 0 panics):**
  - **Sparta: `132/1,024 (12.9%) -> 151/1,024 (14.7%)` (observed `+1.9 pp` / `+14.4% rel`, flips `+99/-80`, McNemar `p = 0.178`, `VP Share Δ +1.18 pp`).**
- **512-game 6-player screen (`ai-bench.yml`, run `48644418335`, `a6daaef0f` vs `222b92eab`, seeds `5410001..5410512`, 0 panics):**
  - **Sparta: `75/512 (14.6%) -> 81/512 (15.8%)` (observed `+1.2 pp`, flips `+50/-44`, `VP Share Δ +1.08 pp`).**
- **Pooled 1,536-game 6-player Hard FFA (`222b92eab` -> `a6daaef0f`, 0 panics):**
  - **Sparta: `207/1,536 (13.5%) -> 232/1,536 (15.1%)` (observed `+1.6 pp` / `+12.1% rel`, flips `+149/-124`, mean `VP Share Δ +1.15 pp`).**
- **Exact-head unified 3-part public human gate (`tools/sim/human_bench.py`, `origin/master 08233b0ca` -> final PR head, posted on PR #1456):** **`Gate: PASS`**.
- **Determinism & hygiene:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib`, `12/12` `determinism` tape pins (zero changes), and `tools/gates/check.py` all PASS.
