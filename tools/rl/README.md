# Legatum RL Toolkit (Spikes 2 & 3, #2309)

Lightweight Rust C-ABI vectorized environment (Spike 2, #2314) + PyTorch Behavior Cloning & Value Net pipeline (Spike 3, #2311).

## Versioned Observation & Action Contract (`SCHEMA_VERSION = 3`)

Refrigeration adds one research action and one entry to each technology mask. Rebuild the native library and regenerate training shards before training. Schema 2 checkpoints and shards have incompatible dimensions.

The tensors match `crates/rl/src/encoder.rs` and `crates/rl/src/action.rs` byte-for-byte.

| Tensor / Head | Shape | Dtype | Notes |
| --- | --- | --- | --- |
| `spatial` | `[B, 32, 48, 32]` | `float32` | Row-major NHWC (`MAP_HEIGHT=32, MAP_WIDTH=48, C=32`, tile index `y * 48 + x`); permuted to `[B, 32, 32, 48]` for `Conv2d` |
| `global_obs` | `[B, 194]` | `float32` | Empire summary (`[14]` = turn/200, `[84..135]` = researchable tech mask), 7 rival summaries |
| `research` | `[B, 51]` | `float32` logits | 51 `TechId` actions (`-1` when no tech is legal) |
| `economy` | `[B, 16, 8]` | `float32` logits | 16 city slots × `{noop, melee_mounted, ranged, settler, scout, building, project, gold_buy}` |
| `diplomacy` | `[B, 7, 4]` | `float32` logits | 7 rival slots × `{noop, declare_war, propose_peace, accept_proposal}` |
| `tactics` | `[B, 32, 10]` | `float32` logits | 32 unit slots × `{skip, dir_0..5, ranged_attack, found_city, sleep}` |
| `value` | `[B]` | `float32` | Scalar win probability (`sigmoid`, or `[-1, 1]` via `--value-activation tanh`) |
| Flat C-ABI action | `[B, 56]` | `int32` | `[research (1), cities (16), diplomacy (7), units (32)]` passed to `LegatumVecEnv.step` |

Default `LegatumPolicyValueNet` has **~734K parameters** (4 residual Conv2d blocks + Global MLP fusion), exporting to **~0.75 MB** in INT8 `LQW2` format.

## Files

- `model.py`: `SCHEMA_VERSION = 3` contract constants, `LegatumPolicyValueNet`, `ModelConfig`, `pack_flat_actions`, `select_masked_flat_actions`, `masked_cross_entropy`, `masked_top1_accuracy`, `export_quantized_weights`.
- `train_bc.py`: CLI BC + Value trainer, `.lbc` v2 (`LBC2` zlib + LE binary with `uint64 game_id`) and `.npz` shard loader/writer, leak-free `game_id`-grouped train/val split (rejects `< 2` games), `--smoke-test` mode, AMP (`bf16`/`fp16`), cosine LR, Brier & ROC-AUC metrics.
- `Legatum_BC_Colab.ipynb`: Turnkey Google Colab notebook (GPU check → Rust build → `bench_vec_env.py` → shard prep → `train_bc.py` → live `LegatumVecEnv` reset/infer/pack/step rollout verification).
- `test_bc_pipeline.py`: Stdlib `unittest` suite (runs with or without `torch`/`numpy`).
- `legatum_env.py` / `bench_vec_env.py` *(Spike 2)*: Python `ctypes` wrapper and throughput benchmark for `liblegatum_rl.so`.

## Local Quickstart

```sh
# 1. Run unit tests (stdlib-only; PyTorch tests run automatically when torch is installed)
python3 -m unittest discover -s tools/rl -p "test_*.py" -v

# 2. Fast synthetic convergence smoke test (<10s on CPU or GPU; requires torch + numpy)
python3 tools/rl/train_bc.py --smoke-test --epochs 6 --out-dir /tmp/bc_smoke --export-int8

# 3. Export Normal AI self-play games to .lbc v2 shards (~196 KB uncompressed/sample; streams in bounded --shard-size 2048 batches, ~400 MB uncompressed/shard)
cargo run --release -p legatum-sim --example export_bc_shards -- --games 200 --seed 7000001 --max-turns 300 --shard-size 2048 --out /path/to/shards/hard_bc.lbc

# 4. Train on exported .lbc v2 or .npz shards (split strictly by game_id)
python3 tools/rl/train_bc.py --data-dir /path/to/shards --out-dir runs/bc_v2 --epochs 20 --amp auto --export-int8

# 5. Build Spike 2 C-ABI library and benchmark vectorized stepping (once crates/rl is merged)
cargo build --release -p legatum-rl
python3 tools/rl/bench_vec_env.py
```

## Google Colab Quickstart

1. Open `tools/rl/Legatum_BC_Colab.ipynb` in Google Colab and select a **GPU** runtime (T4 / L4 / A100). Colab is for GPU jobs only: Cell 1 stops with an error if there is no CUDA GPU, and training and inference in the notebook require CUDA. CPU training stays available on a local host (`train_bc.py --device cpu`).
2. Run cells 1–6 in order. Cell 2 installs Rust (if needed) and builds `target/release/liblegatum_rl.so`.
3. Point `SHARD_DIR` in Cell 4 to your `.lbc`/`.npz` shards (or keep `USE_SYNTHETIC_SHARD = True` to verify the full pipeline end-to-end).
4. Cell 6 loads `best.pt`, resets `LegatumVecEnv`, infers masked `[N, 6, 56]` `int32` actions, steps the environment, and asserts turns advance cleanly.
