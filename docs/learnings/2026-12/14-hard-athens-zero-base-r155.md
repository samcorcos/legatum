# Hard Athens Zero-Base Replacement Table (Rules 155, Refs #1866, #1160)

## Context & Diagnosis

During the all-13-faction zero-base audit (`#1866`), Hard Athens carried **47 legacy pre-upkeep `BUILTIN_FACTION_DECISIONS` overrides** layered underneath 18 Hard-only entries (5 of which existed solely to undo legacy overrides back to `DecisionParams::default()`, while 30+ legacy evolutionary noise genes like `troop_runway = 26`, `surplus_purchase_percent = 259`, `switch_margin = 117`, and `capture_economy_percent = 118` leaked directly into Hard Athens).

## Change

- Added `BUILTIN_HARD_ATHENS_DECISIONS` (18 non-default, rules-grounded genes) in `crates/ai/src/params.rs` for Hard Athens only, bypassing the 47 legacy `BUILTIN_FACTION_DECISIONS` overrides while leaving Easy and Normal Athens bit-identical on `BUILTIN_FACTION_DECISIONS`.
- Removed the 18 `(Faction::Athens, ...)` entries from `BUILTIN_HARD_FACTION_DECISIONS` and compacted the replacement-table dispatch in `with_builtin_faction_difficulty`.
- Updated `hard_athens_defaults_preserve_easy_normal_and_respect_explicit_overrides` to assert `hd.troop_runway == DecisionParams::default().troop_runway` (instead of the dropped legacy `26`).
- Follow-up screens testing legacy war/settler genes (`campaign_commit=550`, `peace_credibility=450`, `keep_settler=80`: `-2.0 pp` on `49338096445`) and extra building/preservation shifts (`production_building_percent=115`, `unit_preservation=135`, `storm_forecast=2`: `-0.4 pp` on `49346542296`) both underperformed v1 and were rejected.

## Verification

- **512-game 6-player FFA screen** (`ai-bench.yml` run `49334600553`, `7eca26855` vs `c3c74dbf4`, `players=6`, `include_faction=Athens`, seeds `3800001..3800512`, 0 panics):
  - Athens: `98/512 (19.1%) -> 103/512 (20.1%)` (observed `+1.0 pp`, flips `+74/-69`, `p = 0.738`, `VP Share Δ -0.80 pp`).
- **Untouched 1,024-game 6-player FFA held-out** (`ai-bench.yml` run `49341839164`, `7eca26855` vs `c3c74dbf4`, `players=6`, `include_faction=Athens`, seeds `4500001..4501024`, 0 panics):
  - Athens: `193/1,024 (18.8%) -> 190/1,024 (18.6%)` (observed `-0.3 pp`, flips `+116/-119`, `p = 0.896`, `VP Share Δ -0.49 pp`).
  - Pooled 1,536 games: `291/1,536 (18.95%) -> 293/1,536 (19.08%)` (observed `+0.13 pp`, flips `+190/-188`, 0 panics).
- **Unified 3-part `tools/sim/human_bench.py` gate** (`c3c74dbf4` vs candidate):
  - `proxy`: **`Gate: PASS`** (Hard stop rate `16/16 -> 16/16`, `0` panics).
  - `checkpoints`: **`Gate: PASS`** (`hold-athens` `37.5% -> 100.0%`, `+62.5 pp`).
  - `replay`: **`Gate: PASS`** (`rome-3` held-out race cities `3.0 -> 3.3`, pooled rows neutral).
