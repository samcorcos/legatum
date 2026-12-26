# LiveTactical v2 (`jtd=3`): 4-Mode Minimax Tactical Search, Spillover Continuation & Top-2 Beam

**Date:** 2026-12-26  
**Refs:** #3236, PR #3317

## Problem
On post-#3278 `master`, `jtd=2` (`PR #3276`) gained `+3.12 pp` (`+19.9% rel`, `p = 0.0020`) over shipped Fast Hard (`jtd=0`) across 2,048 paired 6p games while using only ~5% of the 2.0 s whole-lobby WASM Gate G4 p95 budget (`14 ms` single-seat native p95), whereas legacy macro rollouts (`k=3,h=8,rc=full`) regressed (`-1.37 pp`, `p95 454 ms`). Deeper local tactical `Arena` search is the winning Live-compute lever, but `jtd=2` still had five structural blind spots:
1. **No aggressive `CityRush` or distinct `DefensiveHold` opponent model:** None of `jtd=2`'s 3 foe modes ran coordinated walled-city bombardment+storms against our defending cities, and plain-mean search could select brittle lines that later collapsed in Stage 3 confirmation.
2. **Overkill & missing city-supporter moves:** Turn 2..H continuations lacked spillover HP accounting (multiple shooters overkilled one low-HP unit), and `unit_portfolio` excluded occupied own cities even though Legatum's `rules::movement::reserves` lets `attacks_in_melee` units step into an already-garrisoned assaulted city as supporters.
3. **Single-basin coordinate descent:** Refining only the single top Stage-1 restart trapped search in local optima when an alternative squad basin (e.g. `combined_siege` or `siege_killer`) only needed 1–2 unit fixes to dominate.
4. **Built-in Siege detection & hostile-city ranged absorption:** Checking `siege_city_bonus > 0 || u.siege` missed built-in Industrial+ land siege units (Artillery, Howitzers — `data::has_siege(kind, siege)` is canonical), and `pick_foe` had to skip foes standing on hostile `hp > 0` city tiles because core routes ranged shots on `hp > 0` cities to the city itself (`rules::battle::target_at`).
5. **Mode deduplication & teammate filtering:** Identical `(Turn-1 orders, continuation mode)` foe responses must be collapsed before scoring and Stage 3 gating so one opponent response never double-counts in `mean` or `regressing <= 1`, and `sortie` (mode 1) must use `state.at_war` filtering in 3-seat team arenas.

## Design (`jtd=3`, strictly opt-in behind `profile.v2`)
- **Zero drift on `jtd=0|1|2`:** Every new path is strictly gated on `profile.v2` (`depth >= 3`); `crates/core` and `RULES_VERSION` are untouched.
- **Profile (`jtd=3`):** `horizon = 4`, `max_theaters = 3`, `max_theater_units = 14`, `arena_window = 6`, `default_budget = 960` (`min_theater_budget = 96`), up to `4` deduplicated adversarial foe modes.
- **4 distinct foe archetypes + deduplication:** `hard` (`Standard`), `sortie` (`Standard`, `at_war`-filtered), `counter_focus` (`AntiSiege`), and `siege_rush` (`CityRush` in `Defend`, `DefensiveHold` in `Attack`/`Field`). Identical `(foe_t1, foe_cont)` pairs collapse per theater before search and confirmation.
- **Risk-aware minimax objective + catastrophe-save gate:** Stage 1/2 scores candidates with `(3 * mean + worst) / 4`; Stage 3 (`confirm_adoption_v2`) requires `mean_d >= MIN_GAIN` and strict risk-score improvement, adopting standard multi-mode gains (`regressing <= usize::from(m >= 3)`, worst drop `>= -min(mean_d, 60)`) or catastrophe saves (`worst_gain >= 250` with per-mode cost `<= 35`).
- **Spillover v2 continuation, supporter portfolio, new restarts, top-2 beam & round-robin pair-swap polish:** `fast_tactical_orders_state_v2` tracks `rem_hp`, uses `data::has_siege` + `battle::siege_cover` + `combat::wall_damage_percent`, respects `attacks_in_melee` for city supporters, and pairs `combined_siege` / `siege_killer` restarts with top-2 basin beam descent and bounded round-robin 2-unit pair-swap polish (excluding empty-tile collisions).

## Verification
- Unit tests cover `jtd=3` parsing/labeling, `jtd=0/1/2` profile invariance, Artillery built-in Siege + partial Siege wall damage, hostile `hp > 0` city ranged absorption, 3-turn siege capture + determinism, `confirm_adoption_v2` catastrophe saves / brittle spikes / 3-mode `[+300, +300, -10]`, `attacks_in_melee`-only city supporter portfolio, distinct Attack/Field modes + deduplication, 3-seat teammate filtering across all 4 foe modes, and fog safety.
- `pinned` (2/2), `determinism` (12/12), `clippy -D warnings`, `live_latency_bench` (6p & 8p G4 projected PASS with >10x headroom), and `war_suite` verified on remote 20-core Linux runner (`t3-hetzner`); 2,048-game paired `ai-bench.yml` sweeps (`jtd=3` vs Fast Hard and `jtd=3` vs `jtd=2`) dispatched on GitHub Actions.
