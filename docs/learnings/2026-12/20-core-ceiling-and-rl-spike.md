# Core ceiling and zero-copy RL environment spike (#2309)

Date: 2026-12-20 (issue #2309, PR #2314)

## Context
Before investing in neural/RL self-play training, issue #2309 split feasibility into two spikes:
- **Spike 1 (Core ceiling):** measure raw `legatum-core` turn-resolution throughput without `PlayerView` or scripted AI overhead, and identify the hottest per-turn bottlenecks.
- **Spike 2 (Zero-copy fog-filtered tensor env, `crates/rl` + `tools/rl/`):** measure end-to-end Rust Rayon worker -> Python step throughput with strict Pillar 6 fog isolation.

## Measured Throughput (4 vCPUs, 6-player 48x32 maps)
Running `cargo build --release -p legatum-rl && python3 tools/rl/bench_vec_env.py`:
- **`num_envs=4, 60 turns` (`python_actions`, Python `ctypes` action buffer -> Rust Rayon -> zero-copy Python `memoryview`):** ~**1,725 env-turns/s** (**10,350 agent-turns/s**, **28.8 games/s** @ 60t).
- **`num_envs=4, 60 turns` (`rust_masked_random`, full legality mask computation + sampling + decode + step + 6x encode):** ~**678 env-turns/s** (**4,065 agent-turns/s**, **11.3 games/s** @ 60t).
- **`num_envs=8, 100 turns` (`python_actions`):** ~**1,683 env-turns/s** (**10,097 agent-turns/s**, **16.8 games/s** @ 100t).
- **`num_envs=8, 100 turns` (`rust_masked_random`):** ~**490 env-turns/s** (**2,937 agent-turns/s**, **4.9 games/s** @ 100t).

## Lessons Learned
1. **Direct `&GameState` fog encoders need differential `PlayerView` + mutation tests (Pillar 6):** skipping `PlayerView` removes allocation overhead, but any subtle live read (such as rival `alive`/cities/power for unmet teams, or live `road`/`wonder`/`landmark` on explored-but-fogged tiles) is a fog leak. Gating all rival summary slots on diplomatic contact (`met`), gating mutable tile fields (`road`, `wonder`/`landmark`) on current visibility (`visible_tiles`), and asserting byte-identical tensors under comprehensive fog mutations + differential `player_view_detail(..., ViewDetail::Full)` checks catches these bugs immediately.
2. **Fixed `[32, 48, 32]` grid strides prevent shape bugs on smaller maps:** indexing by `(y * MAX_WIDTH + x) * SPATIAL_CHANNELS + ch` with right/bottom zero-padding keeps the tensor layout exact for arbitrary map sizes up to `48x32`.
3. **Zero-copy C ABI safety requires explicit `memoryview.release()` and strict FFI guards:** releasing `memoryview`s before `legatum_vec_free`, returning owned `.copy()` snapshots for NumPy/PyTorch properties, wrapping all `extern "C"` exports in `catch_unwind`, capping `num_envs`, and returning `-1` on mismatched `actions_len` eliminates use-after-free and silent random fallbacks.
