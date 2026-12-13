# Hard Byzantium Ratchet Round 4: Constantinople Fortress Priority & 1-City/Barbarian Defense (#1087)

## Context & Diagnosis

In the post-Sparta all-13-faction 6-player Hard FFA census (`c568be8b6`, run `48668055616`, 1,024 games), Hard Byzantium sat at **12.4% WR** (`60/484`, 10th of 13). Forensic shard diagnostics (`48671857491` / `48681823024`, 128 games) uncovered two distinct elimination leaks driving a **36.7% death rate** (`47/128` eliminations, where losing Constantinople ends the entire empire):

1. **Late-game Air/Siege snipes (`T181+`, 31/47 = 66% of deaths):** Constantinople lacked proactive `AirDefence` when rivals reached the `Flight` era and lacked proactive `UpgradeWalls`/`StarFort` upgrades.
2. **Early Barbarian 1-city deaths (`<= T29`, 9/128 = 7.0% — highest of all 13 factions):** All 9 died with `74–157` Gold unspent in the bank because `buy_byz_capital_defense` and `byz_capital_defender_upgrade` both gated on `byz_capital_riders(c) > 0` (`own_cities.len() - 1 > 0`, false on 1 city!) and ignored Barbarian units.

## Iterations Tested (`ai-bench.yml`, 6-player all-13-faction Hard FFA vs `c568be8b6`)

| Candidate | Changes | 512g Screen (Byzantium WR Δ, VP Share Δ) | 1,024g Held-Out | Verdict |
|---|---|---:|---:|---|
| `v1`/`v2` (`c8d5c12f8`, `48671857491`) | `hard_core_infra` + `dogpile_peace` (note: `BUILTIN_HARD_FACTION_DECISIONS` is ignored for Hard Byzantium because `params.rs` returns early on `BUILTIN_HARD_BYZANTIUM_DECISIONS`) | `-0.4 pp`, `+0.30 pp` | — | Moved overrides to `BUILTIN_HARD_BYZANTIUM_DECISIONS`. |
| `v3` (`99d46a414`, `48677062004`) | `army_hard_extra 1->2`, `byz_capital_guard = 200`, `buy_city_bank_turns 12->18`, `surplus_purchase_percent 320->150`, `bld/sci/econ` | `+0.2 pp`, `+0.20 pp` | — | Lowering `surplus_purchase_percent` cut survival (`63.3% -> 56.2%`). |
| `v4` (`af5b2025d`, `48679510927`) | Restored `surplus_purchase_percent = 320`; guarded `win_plan` Part A `upgrade_reserve` with `byz_city_buy_reserve` | `-0.6 pp`, `+0.07 pp` | — | Delaying upgrades hurt; reverted `upgrade_reserve` guard. |
| `v5` (`eb56eff49`, `48681823024`) | Reverted `v4` guard; added proactive Constantinople fortress priority (`AirDefence +1800` at rival `Flight`, `Walls +600` at `T15+`, `UpgradeWalls/StarFort +500`) | `+1.0 pp` (`15.4% -> 16.4%`), `+0.43 pp` | — | Strongest jump so far; shards revealed the 9/128 `<= T29` 1-city Barbarian leak. |
| **`v6` (`8e366912a`, `48685285082` / `48687772566`)** | `v5` + fixed `buy_byz_capital_defense` & `byz_capital_defender_upgrade` to cover 1-city Constantinople (`c.is_capital`) and Barbarians (`<= 4` hexes) | **`+1.2 pp` (`15.4% -> 16.6%`), `+0.40 pp`** | **observed `+1.9 pp` (`15.1% -> 17.0%`, `p = 0.217`), `+0.63 pp`** | **Shipped (PR #1464).** |

## Shipped Changes (`crates/ai/` only, `-6` net total and production lines)

1. **Constantinople fortress priority & 1-city/Barbarian defense (`byzantium.rs`, `production.rs`):** Adds `byz_capital_fortress_bonus` (`+1800` for `AirDefence` once any living non-ally rival reaches `Flight`, `+600` for `Walls` at `turn >= 15`, `+500` for `UpgradeWalls`/`StarFort`) and removes the `byz_capital_riders > 0` 1-city exclusion + adds Barbarians (`<= 4` hexes) in `buy_byz_capital_defense` / `byz_capital_defender_upgrade`.
2. **Hard Byzantium economy & war resilience (`params.rs`, `production.rs`, `search/win_plan.rs`):** Updates `BUILTIN_HARD_BYZANTIUM_DECISIONS` (`army_hard_extra 1 -> 2`, `buy_city_bank_turns 12 -> 16`, `byz_capital_guard = 200`, `production_building_percent = 120`, `research_economy_percent = 115`, `research_science_percent = 120`), adds Hard Byzantium to `hard_core_infra`, and adds `Faction::Byzantium` to multi-front `dogpile_peace`.
3. **Net-zero `#1160` line budget:** Retired duplicate `forge_planning()` and unreachable `else` branch in `goal_forge_heir.rs` (`-6` net total and production lines in `crates/ai/`, zero behavior change).

## Verification

- **Untouched 1,024-game 6-player all-13-faction Hard FFA held-out (`ai-bench.yml`, run `48687772566`, `8e366912a` vs `c568be8b6`, `players=6`, `include_faction=Byzantium`, seeds `6910001..6911024`, 0 panics):** Hard Byzantium **`155/1,024 (15.1%) -> 174/1,024 (17.0%)` (observed `+1.9 pp` [+12.3% rel], McNemar `+116/-97`, `p = 0.217`, `VP Share Δ +0.63 pp`)**.
- **Pooled 1,536-game 6-player FFA (`48685285082` + `48687772566`):** `234/1,536 (15.2%) -> 259/1,536 (16.9%)` (observed `+1.6 pp`, `+168/-143`, mean `VP Share Δ +0.55 pp`).
- **Exact-head unified 3-part `tools/sim/human_bench.py` gate (`origin/master` -> final PR head, posted on [PR #1464](https://github.com/samcorcos/legatum/pull/1464)):** **`Gate: PASS`**.
- **Hygiene:** Zero `crates/core` edits; `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib`, `12/12` `determinism` tape pins, `legatum-sim` runner pins, and `tools/gates/check.py --checks-only` all PASS.
