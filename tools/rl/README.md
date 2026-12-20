# Legatum RL Toolkit (Spikes 2 & 3, #2309)

Lightweight Rust C-ABI vectorized environment (Spike 2) + PyTorch Behavior Cloning & Value Net pipeline (Spike 3).

## Locked Observation & Action Schema

| Tensor / Head | Shape | Dtype | Notes |
| --- | --- | --- | --- |
| `spatial` | `[B, 48, 32, 32]` | `float32` | NHWC (`H=48, W=32, C=32`); permuted to `[B, 32, 48, 32]` for `Conv2d` |
| `global_obs` | `[B, 192]` | `float32` | Empire summary, techs, strategic supply, 7 rival summaries |
| `research` | `[B, 50]` | `float32` logits | 50 `TechId` actions (masked) |
| `economy` | `[B, 80]` | `float32` logits | Configurable macro build/buy actions (masked) |
| `diplomacy` | `[B, 7, 5]` | `float32` logits | 7 rivals × `{noop, war, peace, alliance, accept}` (masked) |
| `tactics` | `[B, 16]` or `[B, 1536]` | `float32` logits | Macro stances (`--tactics-mode macro`) or `48×32` spatial pointer (`spatial`) |
| `value` | `[B]` | `float32` | Scalar win probability (`sigmoid`, or `[-1, 1]` via `--value-activation tanh`) |

Default `LegatumPolicyValueNet` has **~666K parameters** (4 residual Conv2d blocks + Global MLP fusion), exporting to **~0.7 MB** in INT8 `.lqw` format.

## Files

- `model.py`: `LegatumPolicyValueNet`, `ModelConfig`, `masked_cross_entropy`, `masked_top1_accuracy`, `export_quantized_weights`.
- `train_bc.py`: CLI BC + Value trainer, `.lbc` (zlib + LE binary) and `.npz` shard loader/writer, `--smoke-test` mode, AMP (`bf16`/`fp16`), cosine LR, Brier & ROC-AUC metrics.
- `Legatum_BC_Colab.ipynb`: Turnkey Google Colab notebook (GPU check → Rust build → `bench_vec_env.py` → shard prep → `train_bc.py` → 6-player masked eval).
- `test_bc_pipeline.py`: Stdlib `unittest` suite (runs with or without `torch`/`numpy`).
- `legatum_env.py` / `bench_vec_env.py` *(Spike 2)*: Python `ctypes` wrapper and throughput benchmark for `liblegatum_rl.so`.

## Local Quickstart

```sh
# 1. Run unit tests (stdlib-only; PyTorch tests run automatically when torch is installed)
python3 -m unittest discover -s tools/rl -p "test_*.py" -v

# 2. Fast synthetic convergence smoke test (<10s on CPU or GPU; requires torch + numpy)
python3 tools/rl/train_bc.py --smoke-test --epochs 6 --out-dir /tmp/bc_smoke --export-int8

# 3. Train on exported .lbc or .npz shards
python3 tools/rl/train_bc.py --data-dir /path/to/shards --out-dir runs/bc_v1 --epochs 20 --amp auto --export-int8

# 4. Build Spike 2 C-ABI library and benchmark vectorized stepping (once crates/rl is present)
cargo build --release -p legatum-rl
python3 tools/rl/bench_vec_env.py
```

## Google Colab Quickstart

1. Open `tools/rl/Legatum_BC_Colab.ipynb` in Google Colab and select a **GPU** runtime (T4 / L4 / A100).
2. Run cells 1–6 in order. Cell 2 installs Rust (if needed) and builds `target/release/liblegatum_rl.so`.
3. Point `SHARD_DIR` in Cell 4 to your `.lbc`/`.npz` shards (or keep `USE_SYNTHETIC_SHARD = True` to verify the full pipeline end-to-end).
4. Training writes `best.pt`, `last.pt`, `metrics.json`, and `policy_value_int8.lqw` to `RUN_DIR`.
