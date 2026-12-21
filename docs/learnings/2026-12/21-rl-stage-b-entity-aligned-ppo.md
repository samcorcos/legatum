# RL Stage B: Exact Masks, Hard AI Seat Modes, and Entity-Aligned Spatial Gather (#2309)

**Date:** 2026-12-21
**Scope:** Offline RL research only (`crates/rl`, `tools/rl/`). Shipped `crates/core`, WASM, and in-app Hard AI are unchanged.

## Context
The Stage A 500-game Behavior Cloning run on Google Colab L4 (`master` commit `502b71a34`, 151,684 transitions from 500 Hard AI games, seeds `7100001..7100500`, recorded in #2332) proved that `LegatumPolicyValueNet` (734,255 params, `0.76 MB` INT8 `.lqw`) predicts mid/late-game winners cleanly (`0.8165` mid+late / `0.8439` late ROC-AUC on decisive validation games) and steps `LegatumVecEnv` on 12 vCPUs + L4 at `~649 env-turns/s` with zero panics. However, `VectorEnv` lacked zero-copy legality masks, per-entity map coordinates, and mixed Hard AI opponent seats needed for Stage B PPO self-play and head-to-head Hard AI evaluation.

## What Changed & Why
1. **Zero-copy flat legality masks (`MASK_LEN = 526` `u8`s/seat):** `PlayerActionMasks::write_flat` writes Research (`50`), Cities (`16×8`), Diplomacy (`7×4`), and Units (`32×10`) contiguously into `VectorEnv::masks`, exposed via `legatum_vec_masks_ptr`. Exact per-turn masking prevents PPO from wasting probability mass on illegal city/diplomacy/unit slots.
2. **Per-seat controller modes (`SEAT_MODE_NEURAL = 0`, `SEAT_MODE_HARD_SCRIPTED = 1`, `SEAT_MODE_HARD_FULL = 2`):** `legatum_vec_set_seat_modes` lets any seat run `ScriptedBrain(Hard)` (fast league training) or `SearchBrain(ScriptedBrain(Hard), experimental_full())` (exact shipped Hard evaluation) directly inside Rayon's parallel `step()` loop, rebuilding per-env brains deterministically on reset and episode auto-reset.
   - **Encode skip for Hard seats:** Non-neural seats skip `encode_observation`, `compute_action_masks`, and `write_entity_tiles` inside `step()`, avoiding ~83% unnecessary encoding overhead in 1-vs-5 evaluation (so callers should only read observation/mask/tile slices for neural seats).
3. **Episode outcome telemetry & `eval_vs_hard.py`:** `last_winners`, `last_ranks` (`1..=6` VP rank, winner first), and `last_turns` let `tools/rl/eval_vs_hard.py` score 1 neural seat vs. 5 Hard AI seats while rotating the neural seat evenly across `0..5` to eliminate seat-order bias, reporting win rate (with 95% Wilson CI), top-2 rate, and mean rank.
4. **Entity-aligned spatial gather (`city_tiles [N, 6, 16]`, `unit_tiles [N, 6, 32]`):** Evaluating the Stage A globally-pooled BC model against 5 scripted Hard AIs (`SEAT_MODE_HARD_SCRIPTED`) went `0/60` (`mean_rank = 5.72`; stochastic `0/12`, `mean_rank = 5.33`), with near-uniform unit direction histograms. Because `avg_pool`/`max_pool` stripped all spatial coordinates before `economy_head` and `tactics_head`, units could not see their local hex neighborhood. Exporting exact flat tile indices (`y * 48 + x` in `CityId`/`UnitId` order) and gathering local `feat_map` embeddings per city/unit (`ModelConfig.entity_aligned = True`) gives every unit and city a `19×19` local receptive field (3×3 stem + 4 residual blocks × two 3×3 convs) centered on its own hex while sharing weights across all 32 units / 16 cities.

## Verification
- `cargo test -p legatum-rl --release` (6/6 tests, including byte-for-byte `masks_slice` vs. `compute_action_masks` parity and 1-neural-vs-5-Hard roundtrip).
- `python3 -m unittest discover -s tools/rl -v` (23 tests, including `test_entity_aligned_spatial_gather_forward_and_export`).
