# Hard Celts: kept-capital targeting, sack commitment, and `win_plan` parity (#2274)

**Date:** 2026-12-19  
**Branch / PR:** `gemini/ratchet-celts-2274` / PR #2277 (Closes #2274)  
**Scope:** Hard Celts only (`crates/ai/`, `crates/sim/tests/pins.json`). Zero `crates/core` edits; Easy/Normal and non-Celts lobbies unchanged.

## Diagnosis

After the Rules 165 Celts capital-raze rule change (`Celts raze every non-capital city they capture`, keeping original capitals instead of razing them), Hard Celts dropped to last place (`12.1%`, #13/13) in the 4,096-game 6-player Hard FFA census on `master` (`28ba3152b` / `691fdfbfd`). Three specific AI mismatches caused Celts to bleed games:

1. **`celt_sack_target` penalized kept original capitals (`conquest.rs`):** `celt_sack_target` applied a `+250` Walls penalty, `2×` defender weight (`6` vs `3`), and `1.5×` path weight (`18` vs `12`) to *every* target city — including enemy original capitals that Celts now *keep* for permanent `+1 VP` rather than sack (`!self.sacks_city(c)`).
2. **Legacy sack-raze overrides (`params.rs`):** `BUILTIN_FACTION_DECISIONS` still forced `sack_commit = 1` and `sack_loss_percent = 140` on Hard Celts, causing suicidal low-margin city assaults with zero unit preservation (`unit_preservation = 100`).
3. **Missing `win_plan.rs` parity:** Hard Celts was absent from multi-front `dogpile_peace` (`refine_diplomacy`) and era-current `use_fresh_mil` Gold buying (`refine_gold_spending`), leaving Celts stuck in losing multi-front wars and spending Gold on obsolete units.

## Changes

- `crates/ai/src/conquest.rs`: Exempt kept original capitals (`!self.sacks_city(c)`) from `celt_sack_target`'s wall/defender/path sack penalty on Hard (`self.difficulty != AiDifficulty::Hard || self.sacks_city(c)`), plus unit test `hard_celts_exempts_kept_original_capital_from_sack_wall_penalty`.
- `crates/ai/src/params.rs`: Add `(Faction::Celts, "sack_commit", 0)`, `(Faction::Celts, "sack_loss_percent", 120)`, and `(Faction::Celts, "unit_preservation", 130)` to `BUILTIN_HARD_FACTION_DECISIONS`.
- `crates/ai/src/search/win_plan.rs`: Add `Faction::Celts` to `dogpile_peace` and `use_fresh_mil`.
- `crates/sim/tests/pins.json`: Refresh Hard-only `scripted_hard_city_fire_tape` via `tools/sim/repin.sh`; all 12/12 `determinism` and Easy/Normal `default_ai_tapes_are_pinned` pins remain byte-identical.

## Verification

- **512-game 6-player Hard FFA screen** (`ai-bench.yml` run `50577395504`, `1609691b2` vs `691fdfbfd`, `include_faction=celts`, seeds `930001..930512`, `0/0` panics):
  - Celts: **`60/512 (11.7%) -> 71/512 (13.9%)` (`+2.1 pp`, flips `+44/-33`, `VP Share Δ +0.05 pp`)**.
- **Pre-declared untouched 2,048-game 6-player all-13-faction held-out** (`ai-bench.yml` runs `50578866009` [`970001..971024`: `113 -> 123/1,024`, `+1.0 pp`, `VP Share Δ +0.28 pp`] and `50578868508` [`971025..972048`: `101 -> 124/1,024`, `+2.2 pp`, `p = 0.069`, `VP Share Δ -0.11 pp`], `1609691b2` vs pinned `master 691fdfbfd`, `include_faction=celts`, `0/0` panics):
  - Celts pooled: **`214/2,048 (10.45%) -> 247/2,048 (12.06%)` (`+1.61 pp`, `+15.4%` rel, flips `+167/-134`, exact two-sided McNemar `p = 0.064`, mean `VP Share Δ +0.09 pp`)**.
- **Unified 3-part `tools/sim/human_bench.py`** (`691fdfbfd` vs `1609691b2`): **`Gate: PASS`**
  - `proxy`: `16/16 (100.0%) -> 16/16 (100.0%)`, proxy survival `25.0% -> 18.8%`, `0/0` panics.
  - `checkpoints`: `114/224 -> 113/224` (`held_out` `31/48 -> 31/48`, `p = 1.000`).
  - `replay`: pooled `hybrid counter` `29.7% -> 30.9%`, `race cities` `5.2 -> 5.3`, all `held_out` rows within CI.
