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

### 2. All-factions 8-player sweep (`--all-factions --players 8`)

`legatum-sim --all-factions` requires each invocation's `--games` to be a multiple of one full cycle, 8 x the faction count. With 13 factions that is 104, above the 100-games-per-shard cap below, so `ai-bench.yml` cannot run a full census until that cap is raised (#1280); run it locally with `--threads` instead (1,040 games took about 100 minutes on 4 cores, `docs/sim-results/2026-12-10-census-thirteen-factions-rules130.md`), or use `all_factions=false` for a paired nine-faction draw. The command below is the shape for when one cycle fits a shard (it was 88 with 11 factions):

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=master \
  -f baseline_search="k=0,jt,vf,wp" \
  -f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp" \
  -f seed_start=80001 \
  -f games_per_shard=88 \
  -f shards=2 \
  -f players=8 \
  -f difficulty=hard \
  -f all_factions=true
```

### 3. Single-faction 6-player benchmark (`--include-faction`, standard method)

To measure or tune a single faction in standard 6-player FFA, pin it with `-f include_faction=<faction>` rather than constructing ad-hoc fixed `--factions` roster splits. Every game seats the pinned faction in `seed % players` (shard-invariant and balanced over any multiple-of-6 seed range) and draws the remaining 5 opponents uniformly without replacement from all other factions in `Faction::ALL` (including Egypt, Rome, and Inca). Both `baseline_ref` and `candidate_ref` must support `--include-faction`.

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=master \
  -f seed_start=60001 \
  -f games_per_shard=60 \
  -f shards=8 \
  -f players=6 \
  -f difficulty=hard \
  -f include_faction=rome
```

### 4. Plain shipped Hard vs Hard (custom fixed `--factions` roster)

`baseline_search` and `candidate_search` default to `""` (shipped Hard, no search). Reserve explicit `--factions` + `--rotate-factions` for targeted matchup reproductions (e.g. a specific 2p/6p counter-matchup), not general single-faction win-rate reporting:

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f seed_start=60001 \
  -f games_per_shard=30 \
  -f shards=6 \
  -f players=6 \
  -f factions="Rome,Sparta,Egypt,Athens,Mongols,Celts" \
  -f rotate_factions=true
```

To compare plain shipped Hard against a search candidate, pass `-f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp"` (keeping `baseline_search=""`); `summarize_matrix.py` matches the rotated search seat across both arms and verifies identical rosters. For plain-vs-plain full-lobby runs, the single-seat headline win rate is omitted and the per-faction breakdown counts every seat appearance across all games.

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

The summary (`tools/sim/summarize_matrix.py`) validates complete shard/seed coverage, matching rosters, and panic records, and reports paired win rate, relative WR lift, exact two-sided McNemar `p`-value, VP share, average rank, eliminations, turn-time latency (`avg / p50 / p95 / p99 / max`), and per-faction breakdown.

## Notes & Limits

- **Scope:** Pair the hosted matrix with the public human gate (`tools/sim/human_bench.py`, `docs/sim-results/human-bench/README.md`): recorded human games replayed against the candidate from turn 1, plus the checkpoint suite. A Hard default change needs its `Gate: PASS`. Do not require private out-of-Git tapes.
- **Security:** `workflow_dispatch` only, `permissions: contents: read`, zero secrets, SHA-pinned actions.
- **Shard cap:** `shards` is bounded to `1..16` and `games_per_shard` to `1..100` (each shard has a 30-minute timeout on 4 vCPUs; `--all-factions` requires `games_per_shard` to be a multiple of 8 x the faction count, 104 with 13 factions).
- **Determinism:** Every shard uses disjoint seeds `seed_start + shard * games_per_shard`, so baseline and candidate play the exact same seeds and rosters.
