# 2026-12-20 — Hard Celts R2: Score Celtic City Sacks in `joint_tactics::score_arena` (#2286 / PR #2287)

## Diagnosis
After Hard Celts R1 (#2277) merged, the fresh 2,048-game 6-player all-13-faction census on `master 558e0d349` showed Hard Celts at `12.9%` (`119/920`, #12/13):
- Survival was healthy (`82.6%` alive, lowest city losses in the game at `3.22`), yet Celts finished dead last in city captures (`1.32` vs `3.2–7.2` for all other factions).
- Auditing `crates/ai/src/search/joint_tactics.rs` revealed a root-cause tactical search bug: when Celts captures a non-capital city, it **sacks (razes)** it, removing the city from `end.cities`. While `rollout_arena` already recognized `owner.is_none()` as deciding an `Attack` theater, `score_arena` only checked `if !was_mine && now_mine`. Because `now_owner` is `None` after a sack, `now_mine` was `false`, and the sack fell through to `else if is_target`, receiving only chip damage (`hp_delta / 2 ≈ +50` points) with `d_enemy_cities` unchanged — causing tactical search to actively refuse finishing off enemy non-capital cities whenever taking them cost any unit HP.

## Fix
In `crates/ai/src/search/joint_tactics.rs::score_arena` and `crates/ai/src/params.rs` (Hard tactical search only, zero `crates/core` edits, net `-1` production line in `crates/ai/`):
- Added an independent ablatable decision parameter `celt_sack_score` (`0..1`, default `1`, separate from `celt_sack_target` so `celt_sack_target = 1, celt_sack_score = 0` reproduces the exact measured baseline).
- Added an explicit `!was_mine && now_owner.is_none() && w.celt_sack_score && start.player(me).faction == Faction::Celts` branch awarding `520`/`440 + 70 * pop + early_turns * 60` and decrementing `d_enemy_cities -= 1` (keeping kept original capitals valued higher via `+600 + 80 * pop + d_own_cities + d_capitals_pts`).
- Added unit test `score_arena_rewards_celtic_non_capital_sack_above_chip_damage` covering enabled scoring, kept-capital ordering, equal timing, non-capital preconditions, and `celt_sack_target = 1, celt_sack_score = 0` ablation.

## Verification
- **512-game 6p screen** (`ai-bench.yml` run `50601213299`, seeds `1120001..1120512`, `8a86e4137` vs `558e0d349`, `include_faction=celts`): Celts **`67/512 (13.1%) -> 73/512 (14.3%)` (`+1.2 pp`, `VP Share Δ +0.51 pp`, `0/0` panics)**.
- **Pre-declared untouched 2,048-game 6p held-out** (`ai-bench.yml` runs `50602734578` [`1140001..1141024`: `130 -> 159/1,024`, `+2.8 pp`, `p = 0.007`, `VP Share Δ +0.12 pp`] and `50602737062` [`1141025..1142048`: `127 -> 133/1,024`, `+0.6 pp`, `VP Share Δ +0.06 pp`], `8a86e4137` vs `558e0d349`, `include_faction=celts`, `0/0` panics):
  - **Pooled 2,048 games:** Celts **`257/2,048 (12.55%) -> 292/2,048 (14.26%)` (`+1.71 pp` [+13.6% rel], flips `+128/-93`, exact two-sided McNemar `p = 0.022`, mean `VP Share Δ +0.09 pp`)**.
- **Unified 3-part `tools/sim/human_bench.py`** (`558e0d349` vs `8a86e4137`): **`Gate: PASS`** (`proxy`: `16/16 -> 16/16` Hard stops, proxy survival `18.8% -> 12.5%`, median Hard win turn `T270 -> T267`; `checkpoints`: `113/224 -> 114/224` [`+1/-0`, Celts `war-hollow-swiss-t76` `+6.2 pp`, zero regressions]; `replay`: `+0.0` across all 35 rows).
- **Failed screen knobs (discarded before v4):** `v1` (war/siege knobs + `army_hard_extra=2`: `-0.6 pp`), `v2` (`settler_open_cities=8` + `escort_home_distance=0` + `surplus_purchase_percent=200`: `-1.0 pp`), `v3` (`settler_priority=1200` + `surplus_purchase_percent=100`: `-0.6 pp`).
