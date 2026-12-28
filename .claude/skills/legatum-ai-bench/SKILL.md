---
name: legatum-ai-bench
description: Run large paired legatum-sim AI benchmarks (held-out tests and six-player full-roster censuses) on GitHub Actions parallel 4-vCPU ubuntu-24.04-arm runners via .github/workflows/ai-bench.yml instead of waiting hours on a 2-core agent VM. Use whenever you need paired win-rate, McNemar p-value, VP-share, or all-factions confirmation for AI or balance work.
---

# Running Parallel AI Benchmarks on GitHub Actions (`ai-bench.yml`)

Instead of running hundreds of `legatum-sim` games sequentially on a 2-core agent VM (~2 hours for `N = 300`), dispatch [`.github/workflows/ai-bench.yml`](../../../.github/workflows/ai-bench.yml) to fan paired benchmarks across up to **20 parallel 4-vCPU `ubuntu-24.04-arm` runners** (free on this public repository, 4 physical Cobalt 100 / Neoverse N2 cores each, bit-exact with x86_64).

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

### 2. Full-roster six-player census

Use seeded random six-player lobbies from all 13 factions for the ratchet census. Each game draws a lineup without replacement. Shards replay the same lineup for a seed in both arms, and each faction’s total seat count is measured from the results. Use disjoint seed ranges for independent censuses.

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=<baseline-sha> \
  -f seed_start=80001 \
  -f games_per_shard=100 \
  -f shards=16 \
  -f players=6 \
  -f difficulty=hard \
  -f random_all_factions=true
```

Both refs must support `--random-all-factions`. Leave `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset. This example runs one descriptive batch of 1,600 games. Pool additional disjoint batches, then manually verify provenance and the 1,536 observed seats per faction needed for target selection. The census helper marks pooled results descriptive until that provenance is checked. **Post every census on its ticket (user, 2026-12-16).** When a census or any benchmark that measures a change to AI strength finishes, post its result as a comment on the PR that made the change, and on its issue: the Actions run link, both commits, seeds and games, and the per-faction table (seats, wins, win rate, change). Do not commit census records to the repo. The PR comment is the record, and it sits next to the diff that caused the change, which is what a later retrospective needs. Post soon: artifacts expire in 7 to 14 days, but the "Summarize paired results" job log (which prints the whole table) lasts 90 days. Keep the balanced eight-player `--all-factions` mode (`players=8`, `all_factions=true`, `games_per_shard=104` with 13 factions) for reproducing earlier benchmarks on compatible refs.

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

### 4. Default headless Fast Hard vs Hard (custom fixed `--factions` roster)

Under the Asymmetric Compute Budget (RFC #3236), `legatum-sim` defaults Hard seats to **Fast Hard** (`SearchConfig::fast_hard()` / `experimental_full()`, `jtd=0`, `jta=false`) when `baseline_search` / `candidate_search` are `""` — NOT Live Hard (`SearchConfig::live_hard()`, `jtd=3,jta`, which is the default in human-facing browser WASM / online `Host` / native app sessions). Use leading preset shorthands `--search fast` (explicit Fast Hard, `jtd=0`) and `--search live` (Live Hard, `jtd=3,jta`, optionally with overrides such as `live,opr`) whenever benchmarking or comparing Live Hard in `legatum-sim` or `ai-bench.yml`. For local paired `--search-rotation` runs against Live Hard rivals (or all-Live-Hard censuses / Proxy-vs-Live-Hard runs), pass `--rival-search <spec>` (e.g. `--rival-search live`; omitted keeps `fast_hard()` bit-identically, and `--rival-search` requires at least one eligible non-focal, non-legacy scripted Hard seat). For scenario evaluations, `legatum-sim scenario` runs plain `ScriptedBrain` (no search) on the evaluated seat and `fast_hard()` on Hard rivals by default; pass `--search <spec>` (requires `--difficulty hard`, e.g. `--search live`) and optionally `--rival-search <spec>` to evaluate true `SearchBrain`-parity Hard play on the scenario seat or rivals. Reserve explicit `--factions` + `--rotate-factions` for targeted matchup reproductions (e.g. a specific 2p/6p counter-matchup), not general single-faction win-rate reporting:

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

To compare default headless Fast Hard (`jtd=0`, `jta=false`) against a search candidate, pass `-f candidate_search="live"` or `-f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp"` (keeping `baseline_search=""`); `summarize_matrix.py` matches the rotated search seat across both arms and verifies identical rosters. For deeper Layer 2 tactical search sweeps, pass `jtd=1` (3-turn horizon, 3 theaters, 10 units/theater, 320 default budget, 3 foe policies), `jtd=2` (4-turn horizon, 3 theaters, 12 units/theater, 600 default budget), or `jtd=3` (`LiveTactical v2`: 4-turn horizon, 3 theaters, 14 units/theater, 960 default budget, up to 4 deduplicated adversarial foe policies with risk-aware minimax scoring, spillover v2 continuation, top-2 basin beam descent, and pair-swap polish) alongside `jt`, and optionally add `jta` (Tactical v3 air-aware `joint_tactics::Arena`; requires `jt` and `jtd>=1`) — the `live` preset expands to `k=0,jt,jtd=3,jta,vf,wp` (NOT `k=0,jt,jtd=3,vf,wp`, which leaves `jta=false` and is a distinct `SearchConfig` profile). Use `-f candidate_search="live"` (human-facing Live Hard `jtd=3,jta`) or `-f candidate_search="k=0,jt,jtd=3,vf,wp"` (non-air `jtd=3` ablation); `jtd=0,jta=false` is the headless `fast` default, `jtd>=1` without `jt` or `jta` without `jt` + `jtd>=1` is a parse error, and combining `jtd`/`jtb`/`jta` labels as `-jtd<N>[-jtb<B>][-jta]`. For plain-vs-plain full-lobby runs, the single-seat headline win rate is omitted and the per-faction breakdown counts every seat appearance across all games.

### 5. Head-to-head for one AI gene

A paired run changes the gene in every seat at once, so it shows balance, not strength. To test strength, some seats of each game play the gene and the others don't.

**On Actions (the result to quote).** `ai-bench.yml` takes no params files, so set the gene by people on a scratch branch, in `DecisionParams::builtin_for_difficulty` (`crates/ai/src/params.rs`), Hard only. One commit has it on for half the peoples and off for the rest; the next commit swaps the halves. Run the census command above with the first as `baseline_ref` and the second as `candidate_ref`. From the per-people table, wins with the gene are the first half's baseline wins plus the second half's candidate wins; the rest are wins without it. Halves of 7 and 6 peoples even out over the two arms. Never merge the branch.

**With params files (a quick local check).** Seat `s` of game `i` plays the opponent file when `s + i` is odd, so use an even number of games:

```sh
echo '{"schema":1,"name":"on","decisions":{"<gene>":1}}' > on.json
echo '{"schema":1,"name":"off","decisions":{"<gene>":0}}' > off.json
cargo run --release -p legatum-sim -- --players 6 --random-all-factions --difficulty hard \
  --games 2 --seed <first-seed> --ai-params on.json --opponent-params off.json --out-dir <dir>
```

Each seat's `brain` in the output JSON says which file it played (`scripted@on`, `scripted@off`). Since #2969 these seats play the shipped Hard, search included; head-to-heads from before that used the plain scripted Hard for any seat with a file.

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
- **Shard cap:** `shards` is bounded to `1..20` (up to 80 free vCPUs on public GitHub Actions) and `games_per_shard` to `1..160` (each shard has a 30-minute timeout on 4 vCPUs). Balanced eight-player `--all-factions` runs need a whole number of roster cycles per shard (8 x the faction count, 104 games with 13 factions).
- **Determinism:** Every shard uses disjoint seeds `seed_start + shard * games_per_shard`, so baseline and candidate play the exact same seeds and rosters.
- **Binary & baseline caching:** The `build` job runs twice at once, on its own `ubuntu-24.04-arm` runner for the baseline and for the candidate, builds `--bin legatum-sim` with ThinLTO (`lto = "thin"`) and `-C target-cpu=neoverse-n2`, and looks up each compiled binary (`actions/cache`, `ai-bench-bin-v4`) keyed on `(profile, runner.os, runner.arch, sim_hash)`, where `sim_hash` hashes the full crate trees in `legatum-sim`'s transitive workspace graph (`crates/{core,ai,sim,wasm,archive,analysis,rl,client}`, including any `build.rs`) plus `.cargo`, `Cargo.toml`, `Cargo.lock`, and `rust-toolchain.toml`. Each shard also looks up its baseline JSON (`ai-bench-base-v2`) keyed on `(baseline_sim_hash, base_config_hash, seed, games_per_shard)` where `base_config_hash` hashes `players`, `difficulty`, `all_factions`, `random_all_factions`, `factions`, `rotate_factions`, `include_faction`, and `baseline_search`. The base role can always save its binary. Candidate binaries and baseline shards are saved only when the corresponding commit is on `master`, including pinned SHAs in its history. If the history lookup fails, those writes are skipped. All refs can read matching entries. Repeated candidate sweeps against a baseline on `master` with unchanged sim dependency trees reuse both the compiled binary and cached baseline shards across non-sim commits (reused binaries retain their originally-built `LEGATUM_ENGINE_COMMIT` in raw shard metadata while the summary labels both arms with their resolved `HEAD` SHAs). Pass `-f skip_baseline_cache=true` to force a cold baseline shard rerun.
- **Speed profile:** Both simulators compile with a speed profile (PGO), which makes games about 10% faster and never changes a result. `.github/workflows/ai-bench-profile.yml` trains one for every simulator commit on `master` (about 5 minutes on a free runner). Each build uses the profile of the `master` commit its ref branched from. If that doesn't exist, it uses the newest one from the same toolchain (which can be older or newer than the ref), else none. The binary's cache key says which: the profile's own key, `fallback` or `plain`. A `plain` binary is replaced on the next run after any usable profile exists. A `fallback` binary is reused as it was compiled, even if the log shows a newer profile being restored, until the branch point's own profile exists; then the next run replaces it. The profile fades quickly as code changes, so branch from recent `master`.
- **Comparing the speed of two engines:** pass both `-f use_profile=false` and `-f skip_baseline_cache=true`. The profile fits `master`'s code better than the candidate's, and a cached baseline keeps the timings of an earlier run, whatever it was compiled with.
