---
name: legatum-ai-bench
description: Run large paired legatum-sim AI benchmarks (N = 300+ held-out proofs, --all-factions --players 8 sweeps) in ~6–8 minutes on GitHub Actions parallel 4-vCPU ubuntu-latest runners via .github/workflows/ai-bench.yml instead of waiting hours on a 2-core agent VM. Use whenever you need paired win-rate, McNemar p-value, VP-share, or all-factions confirmation for AI or balance work.
---

# Running Parallel AI Benchmarks on GitHub Actions (`ai-bench.yml`)

Instead of running hundreds of `legatum-sim` games sequentially on a 2-core agent VM (~2 hours for `N = 300`), dispatch [`.github/workflows/ai-bench.yml`](../../../.github/workflows/ai-bench.yml) to fan paired benchmarks across up to **16 parallel 4-vCPU `ubuntu-latest` runners** (free on this public repository, ~6–8 minutes total for `N = 300` paired games = 600 games).

## Prerequisites

1. Push your candidate branch (or commit) to `origin` so GitHub Actions can check it out.
2. `ai-bench.yml` must be on `master` (GitHub only dispatches `workflow_dispatch` workflows from the default branch).

## Common Commands

### 1. Held-out `N = 300` paired confirmation (6-player `--search-rotation`)

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=master \
  -f baseline_search="k=0,jt,vf,wp" \
  -f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp" \
  -f seed_start=60001 \
  -f games_per_shard=30 \
  -f shards=10 \
  -f players=6 \
  -f difficulty=hard
```

### 2. All-11-factions 8-player sweep (`--all-factions --players 8`, 88 games)

Pass `all_factions=true` with `shards=11` and `games_per_shard=8` (88 games total = multiple of 88, covering all 11 factions cleanly):

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=master \
  -f baseline_search="k=0,jt,vf,wp" \
  -f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp" \
  -f seed_start=80001 \
  -f games_per_shard=8 \
  -f shards=11 \
  -f players=8 \
  -f difficulty=hard \
  -f all_factions=true
```

### 3. Comparing against plain shipped Hard (no search)

Pass an empty string for `baseline_search` (and/or `candidate_search`):

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_search="" \
  -f candidate_search="" \
  -f seed_start=60001 \
  -f games_per_shard=30 \
  -f shards=10
```

## Reading Results

```sh
# Find the latest run ID
RUN_ID=$(gh run list --workflow ai-bench.yml --limit 1 --json databaseId --jq '.[0].databaseId')

# Watch until completion
gh run watch "$RUN_ID"

# Download the Markdown summary artifact (also rendered in the Actions Job Summary)
gh run download "$RUN_ID" -n ai-bench-summary -D /tmp/ai-bench-summary
cat /tmp/ai-bench-summary/summary.md
```

The summary (`tools/sim/summarize_matrix.py`) reports paired win rate, relative WR lift, exact two-sided McNemar `p`-value, VP share, average rank, eliminations, turn-time latency (`avg / p50 / p95 / max`), and per-faction breakdown.

## Notes & Limits

- **Security:** `workflow_dispatch` only, `permissions: contents: read`, zero secrets, SHA-pinned actions.
- **Shard cap:** `shards` is bounded to `1..16` and `games_per_shard` to `1..100` (each shard has a 30-minute timeout on 4 vCPUs).
- **Determinism:** Every shard uses disjoint seeds `seed_start + shard * games_per_shard`, so baseline and candidate play the exact same seeds and seat rotations.
