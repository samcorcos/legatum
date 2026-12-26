# Hard AI Step 1a + 1b — Anti-Thrash Campaign Commitment & `OperationKind::Strike` Assault Fix (2026-12-26)

## Problem Diagnosed

Live Hard diagnostic replays (Sam T74 Delhi, `game_07` T81 Abydos, Sam T46 Heliopolis) showed two coupled defects blocking offensive execution even when a force could take its target:

1. **`OperationKind::Strike` execution stalls (`crates/ai/src/operation.rs`, `crates/ai/src/military.rs`):**
   - **Detour orbiting:** `campaign_staging_spot(..., 3)` / `campaign_approach` required zero enemy exposure (`exposure_at == 0`), causing units during `Strike`/`Storm` to detour backward (`d=5 -> d=9`) around enemy field units instead of marching onto ring 3.
   - **Ranged and dual-role Keshig paralysis:** `execute_operation` consumed roster units and routed them to `strike()`, which treats charging dual-attack units (`Cataphract`/Keshigs) as melee-only and emitted `SkipUnit` against walled cities instead of bow-sieging.
   - **Ring-2 / ring-4 melee deadlock:** Melee units at `d=2` with `reaches_this_turn` skipped `operation_close_spot`, failed solo `too_risky`, and deadlocked in `SkipUnit` instead of closing to ring 1 to join `operation_group_melee_strike` or clearing a field blocker.
   - **Spurious barbarian home-defense overrides:** Ordinary barbarian raiders harassing healthy/garrisoned home cities pulled Strike roster units off the front (`16` overrides at Abydos).
2. **Plan-layer target thrashing & premature Peace (`crates/ai/src/plan.rs`):**
   - **Same-war target switching:** `campaign_commitment` only penalized abandoning unwalled targets in wars we declared, letting single-turn forecast noise bounce between walled cities of the same wartime enemy.
   - **Single-turn wobble:** One-turn forecast jitter could flip an active wartime campaign before `review_turn`.
   - **Transient `CampaignEnded` drops:** `reconcile_campaign` counts `campaign_force` only within 4 hexes; when reinforcements were marching at distance 5–8, `CampaignEnd::InsufficientArmy` or `WallsBeforeArrival` aborted a still-positive wartime plan and populated `campaign_withdraw`.
   - **Post-capture `Peace (Captured)` flip:** `held_capture` blocked following up against remaining cities of the same wartime enemy even when the newly captured city was safe and a healthy field wing outside own city garrisons outweighed the next city's defence.

## Changes

- **`crates/ai/src/operation.rs` & `crates/ai/src/military.rs`:**
  - `operation_approach`: strictly require closing distance (`to.distance(pos) < cur_d`); preserve safe staging routes during `Assemble` (`pressing == false`, holding in place if none exist and never falling back to the city tile itself), and use direct ring-3/4 closing only while `pressing == true` (`Strike`/`Storm`).
  - `operation_ranged_siege`: fire or position shooters and dual-role units (vs. walled cities) onto survivable `ring(1..=u.range)` tiles; step critically wounded units out of living city fire via `out_of_city_range`.
  - `operation_close_spot` & `operation_clear_blocker`: close ring-2/ring-4 melee units to ring 1 when solo `too_risky` blocks a direct strike, and clear hostile field blockers strictly within `e.pos.distance(pos) <= u_dist` so siege units never pull backward off the ring.
  - Home-defense release: ignore ordinary barbarian raiders near healthy, walled, or garrisoned cities, but when a barbarian melee unit within 2 tiles threatens an ungarrisoned low-HP unwalled/breached city (`hp == 0 || (walls_hp == 0 && hp <= 80)`, vulnerable to `rules::barbarians::burn_city` / `loot_city`), release only the nearest 1–2 roster defenders needed to save it.
- **`crates/ai/src/plan.rs` & `crates/ai/src/params.rs`:**
  - `campaign_commitment`: add a same-war repositioning penalty (`weight` while damaged/active, `weight / 2` while staging) unless switching to an unwalled softer city or breaking a rival `victory_hold`; updated `campaign_commit` parameter description.
  - `holds_campaign_wobble`: absorb a single-turn challenger swing (`plan.misses == 0`) before `review_turn` for same-war switches or premature Peace, yielding immediately when `endangered()`, any `PlanKind::Hold` candidate is present, runway is below floor, or switching to an unwalled/victory-hold target.
  - `keeps_marching_campaign`: keep a still-positive wartime Campaign plan when `reconcile_campaign` ends transiently on `InsufficientArmy` / `WallsBeforeArrival` with at least 3 healthy converging units including melee, and clear `campaign_withdraw` when the plan stands so units do not retreat home.
  - `can_press_capture_followup` & `capture_hold_allows` (`crates/ai/src/plan.rs`, `crates/ai/src/campaign.rs`): store the previous owner (`Campaign::target_owner` -> `CampaignMemory::captured_from`, `#[serde(default)]` for legacy save compatibility) when `CampaignEnd::Captured` records `held_capture`, and use one shared `capture_hold_allows` predicate (preserving `sparta_chain_target`) across `campaign_outlook_uncached`, candidate nomination, audit gating, and `start_planned_campaign` so only a healthy field wing (≥3 healthy units outside all own city tiles, matching `campaign_force`) pressing the **same opponent team** can bypass the capture hold; if `captured_from` is `None` (unknown / legacy save) or another wartime team is considered, the hold stays active.

## Evidence & Honest Assessment

- **Targeted `OperationKind::Strike` diagnostics (real verified evidence):**
  - **Sam T74 Delhi (8 seeds):** `AtkStrike vs Hard` improved from `0/8` captures (`2.0` city hits) to **`8/8` captures / `8/8` retained**; `AtkStrike vs DefPin` improved from `0/8` to **`8/8`**.
  - **`game_07` T81 Abydos (8 seeds):** `AtkStrike vs Hard` home-defense overrides dropped from **`16` to `1`** (only the single genuine low-HP threat at T89, releasing 1 defender instead of pulling the whole roster), zero ring-2/ring-4 deadlocks, Abydos zeroed by T89 (`hits = 6.0`, `attacks = 14`).
  - **Sam T46 Heliopolis (8 seeds):** eliminated premature `Peace (Captured)` flips on follow-up captures.
- **Fresh post-review benchmarks on `6a1829333` (after Opus 5.6 behavior fixes; subsequent `captured_from` hold-binding patch moved 0 pinned tapes or `hard_vs_human` assertions):**
  - **2,048-game paired `ai-bench.yml` (`51920069863`, `master 0b37b7a8` vs `6a1829333`, 6p Hard `k=0,jt,vf,wp`, `--random-all-factions`, 0 panics):**
    - Win rate: `328/2048 (16.02%) -> 343/2048 (16.75%)` (`+0.73 pp`, `+4.6% rel`, flips `+182 / -167`, exact two-sided McNemar **`p = 0.4537`**); VP share **`+0.13 pp`**; avg turn latency `1.5ms -> 1.5ms`.
    - **Interpretation:** **statistically neutral** (`+0.73 pp, p = 0.45`), NOT a proven lobby win-rate gain — expected because live Hard rarely triggers `OperationKind::Strike` directly (only `runaway_coalition` second-front strikes) until Phase 1c wires `Strike` into live war execution.
  - **Paired `tools/sim/human_bench.py --mode all` (`master-0b37b7a85` vs `pr3278-6a1829333`):** **`Gate: PASS`** (0 panics; `Proxy-vs-Hard 16/16 -> 16/16`, Proxy survival `25.0% -> 6.2%`, VP holds broken `8.3% -> 17.4%`; `Checkpoints 127/224 -> 126/224`, `held_out 32/48 -> 32/48`, `p = 1.000`; `Replays`: pooled `hybrid conquest 0.0 -> 0.0`, `hybrid counter 41.4 -> 41.4`, `storm conquest 57.8 -> 57.8`, `storm counter 37.5 -> 36.7`).
- **Pre-review baseline benchmarks on `880a078b` (retained for historical comparison before the `6a1829333` review fixes):**
  - **2,048-game paired `ai-bench.yml` (`51905541444`, seeds `60001..62048`, 0 panics):** `326/2048 (15.92%) -> 341/2048 (16.65%)` (`+0.73 pp`, flips `+193 / -178`, McNemar `p = 0.4674`, VP share `16.85% -> 16.76%`, eliminations `407 -> 427`, latency `1.5ms -> 1.4ms`).
  - **Paired `human_bench.py --mode all` (`880a078b`):** `Gate: PASS` (VP holds broken `2/24 -> 10/27`, checkpoints and replays clean).
- **Unit tests & pins:** All `legatum-ai` unit tests (including dedicated regressions for barbarian `burn_city` partial release, `Assemble` safe-route hold, `operation_clear_blocker` radius cap, `holds_campaign_wobble` `endangered()`/`Hold` yield, `can_press_capture_followup` own-city garrison exclusion + 2-front opponent-team binding + `captured_from == None` hold retention + legacy save deserialization, and `keeps_marching_campaign` `campaign_withdraw` clearing), `legatum-sim` pinned/determinism tests, and `hard_vs_human` benchmark assertions pass (**0 pins moved** by the `captured_from` bind).
