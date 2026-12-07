# Human-Playtest Checkpoint & Proxy-vs-Hard Benchmark Suite

Complements 6p Hard FFA benchmarks (`ai-bench.yml`) so Hard AI changes are validated against human-style play rather than only trading FFA win-rate points between AIs (#1104).

## Components

1. **Proxy-vs-Hard Benchmark** (`legatum-sim --proxy 0 --rotate-proxy --proxy-version 7 --difficulty hard --players 8`)
   - Measures **Hard stop rate** (games won by a Hard AI), **Proxy win rate** (with 95% Wilson CIs), **Proxy survival rate**, and **median win turns**.
   - In paired mode (`baseline` vs `candidate`), reports matched-seed deltas and exact two-sided McNemar p-values on discordant Hard-stop flips.
2. **Human-Playtest Checkpoint Suite** (`tools/sim/fixtures/human-checkpoints.json`)
   - 12 curated mid-game scenarios from real human playtests across three categories (`stop_leader`, `defense`, `timing_push`) spanning both `train` and `held_out` splits.
   - Runs each checkpoint via `legatum-sim scenario <file> --difficulty hard` and summarizes per-checkpoint, per-category, and pooled Hard hold/win rates (plus paired McNemar p-values when comparing two arms).

## Usage

### Fast local smoke check

```sh
cargo build --release -p legatum-sim --bin legatum-sim
python3 tools/sim/human_bench.py run --smoke --out /tmp/human-bench-smoke
```

### Paired baseline vs candidate comparison

```sh
python3 tools/sim/human_bench.py run \
  --base-bin /path/to/base/legatum-sim \
  --cand-bin /path/to/cand/legatum-sim \
  --baseline-label master \
  --candidate-label my-branch \
  --proxy-games 64 \
  --runs 16 \
  --out /tmp/human-bench-paired
```

You can also compare two parameter files against the same binary with `--base-params` / `--cand-params`, or run only one part with `--mode proxy` or `--mode checkpoints`.

### Offline reporting (e.g., from downloaded CI artifacts)

```sh
python3 tools/sim/human_bench.py report \
  --proxy-base /path/to/base-proxy.json \
  --proxy-cand /path/to/cand-proxy.json \
  --checkpoints-base /path/to/base-checkpoints/ \
  --checkpoints-cand /path/to/cand-checkpoints/ \
  --baseline-label master \
  --candidate-label cand \
  --md report.md \
  --json summary.json
```

## Updating checkpoints

Add new archived human-playtest scenarios via `tools/scenarios/cut.sh` (see `scenarios/README.md`) and register them in `tools/sim/fixtures/human-checkpoints.json`. Verify manifest integrity and report logic with:

```sh
python3 -m unittest tools/sim/test_human_bench.py
```
