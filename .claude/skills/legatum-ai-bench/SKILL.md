---
name: legatum-ai-bench
description: Run large paired legatum-sim AI benchmarks (six-player random all-civilizations screens, held-out confirmations, regressions, faction studies, and whole-table censuses) on GitHub Actions parallel 4-vCPU ubuntu-24.04-arm runners via .github/workflows/ai-bench.yml instead of waiting hours on a 2-core agent VM. Use whenever you need paired win-rate, McNemar p-value, VP-share, or full-roster confirmation for AI or balance work.
---

# Running Parallel AI Benchmarks on GitHub Actions (`ai-bench.yml`)

Instead of running hundreds of `legatum-sim` games sequentially on a 2-core agent VM (~2 hours for `N = 300`), dispatch [`.github/workflows/ai-bench.yml`](../../../.github/workflows/ai-bench.yml) to fan paired benchmarks across up to **20 parallel 4-vCPU `ubuntu-24.04-arm` runners** (free on this public repository, 4 physical Cobalt 100 / Neoverse N2 cores each, bit-exact with x86_64).

**Industry (#3930).** The simulator now enables Industry by default. Keep both revisions on the same side of this change for unflagged comparisons. Verify matching Industry and mission settings in both reports’ `meta.first_setup` before interpreting results.

## Standard Benchmark Rule (2026-12-29, #3919)

Every AI benchmark going forward — screening, held-out verification, regression checks, single-faction studies, search/policy comparisons, and whole-table censuses — uses **six-player games with all civilizations eligible, sampled randomly without replacement** (`-f players=6 -f random_all_factions=true` on `ai-bench.yml`, or `--players 6 --random-all-factions` locally):

- **Six players, Normal AI.** The [shared loop rule](../../../docs/ops/loops/README.md#shared-measurement-and-anti-waste-rules) applies to discovery and saved-position experiments too. Verify every AI ran on Normal. Use `difficulty=hard` in Actions and `--difficulty normal` in the current simulator.
- **Full random roster without replacement:** All six seats are drawn uniformly at random without replacement from all civilizations in `Faction::ALL`. Leave `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset. Never pin, force, fix, exclude, or reroll seeds for a specific civilization.
- **Paired & verified:** Keep baseline and candidate paired on the exact same seeds and random lineups, verify `players=6`, `--random-all-factions`, resolved commit SHAs, complete seed/shard coverage, matching rosters, and zero panics from run artifacts, and report observed seat appearances alongside statistical uncertainty (paired flips, exact two-sided McNemar `p`-value, and VP share delta from `tools/sim/summarize_matrix.py`; for per-arm 95% Wilson intervals, use `tools/sim/ratchet_census.py summarize` on plain full-lobby runs, or compute Wilson directly from only the searched-seat `wins/games` counts in `summarize_matrix.py`’s summary tables on rotated-search runs).
- **Single-faction analysis:** Evaluate any target civilization from its observed appearances and uncertainty inside the full six-player random sample (sizing total games or pooling disjoint seed ranges when more observed seats are needed, rather than pinning it).
- **Preserved outside AI benchmarks:** Recorded human games (`tools/sim/fixtures/human-games/`), curated checkpoints (`tools/sim/fixtures/human-checkpoints.json`), deterministic unit/pin tests, playable game modes (2p–8p lobbies, Industry), historical benchmark records, and existing statistical/merge gates remain unchanged. Because the simulated Proxy part of `tools/sim/human_bench.py` plays new games, new Proxy runs also follow the six-player random all-civilizations rule (`--players 6 --random-all-factions`, Proxy seat rotated modulo 6 without swapping civilizations; #3943). Do not run eight-player Proxy benchmarks or compare six-player Proxy results against historical eight-player baselines.

## Prerequisites

1. Push your candidate branch (or commit) to `origin` so GitHub Actions can check it out.
2. `ai-bench.yml` must be on `master` (GitHub only dispatches `workflow_dispatch` workflows from the default branch).
3. Both `baseline_ref` and `candidate_ref` must support `--random-all-factions`. Prefer exact 40-character SHAs for reproducible baseline and held-out runs.

## Common Commands

**The level in these commands.** `-f difficulty=hard` runs the Normal level: `hard` is its old name, and the workflow accepts only `easy`, `normal` and `hard`. Keep `hard` here. A build from before 2026-12-31 reads `normal` as today's Easy, so `difficulty=normal` can compare two different levels when one ref is older. `legatum-sim` built from current code takes `--difficulty normal`, `easy` and `very-easy`.

### 1. Held-out `N = 300` paired confirmation (6-player random roster, `--search-rotation`)

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=<baseline-sha> \
  -f baseline_search="k=0,jt,vf,wp" \
  -f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp" \
  -f seed_start=60001 \
  -f games_per_shard=30 \
  -f shards=10 \
  -f players=6 \
  -f difficulty=hard \
  -f random_all_factions=true
```

### 2. Full-roster six-player census

Use seeded random six-player lobbies from all civilizations for every whole-table census. Each game draws a six-seat lineup without replacement from `Faction::ALL`. Shards replay the exact same lineup for each seed in both arms, and each civilization’s total seat count and uncertainty are measured from the observed results. Use disjoint seed ranges for independent censuses.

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

Both refs must support `--random-all-factions`. Leave `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset. This example runs one descriptive batch of 1,600 games. Pool additional disjoint batches, then manually verify provenance (`players=6`, `--random-all-factions`, refs, seed coverage, zero panics) and the 1,536 observed seats per faction needed for target selection. The census helper (`tools/sim/ratchet_census.py`) marks pooled results descriptive until that provenance is checked. **Post every census on its ticket (user, 2026-12-16).** When a census or any benchmark that measures a change to AI strength finishes, post its result as a comment on the PR that made the change, and on its issue: the Actions run link, both commits, seeds and games, and the per-faction table (observed seats, wins, win rate, change, and uncertainty). Do not commit census records to the repo. The PR comment is the record, and it sits next to the diff that caused the change, which is what a later retrospective needs. Post soon: artifacts expire in 7 to 14 days, but the "Summarize paired results" job log (which prints the whole table) lasts 90 days. Older 8-player `--all-factions` results remain historical records only and are not rerun for new benchmarks.

### 3. Single-faction screen and held-out benchmark (within the 6-player random sample)

To measure or tune a single civilization, run the same paired six-player random all-civilizations benchmark — **do not** pin the faction with `include_faction`, construct fixed `factions` lineups, or reroll seeds for it. Every game draws six distinct civilizations uniformly without replacement from `Faction::ALL`. With 13 civilizations, in **plain full-lobby runs** (both `baseline_search` and `candidate_search` empty, where every seat is counted) each civilization appears in roughly `6/13` (~46.2%) of games; when a **search spec is set** (`baseline_search` or `candidate_search` non-empty, `--search-rotation`), `tools/sim/summarize_matrix.py` counts only the single rotated search seat per game, so each civilization appears in roughly `1/13` (~7.7%) of games. Size total games (or pool disjoint seed ranges) to achieve the observed-seat sample size you need:

- **Plain full-lobby runs** (both search inputs empty): both `tools/sim/summarize_matrix.py` and `python3 tools/sim/ratchet_census.py summarize` count all six seats per game. Read the target civilization’s observed seat count, win-rate delta, paired flips, exact two-sided McNemar `p`-value, and VP share delta from `summarize_matrix.py` (or `ratchet_census.py summarize --target-faction <Faction>`), and use `ratchet_census.py summarize` (one arm at a time via `--prefix cand` or `--prefix base`) on downloaded shard JSONs for per-arm 95% Wilson intervals.
- **Rotated-search runs** (`baseline_search` or `candidate_search` non-empty): **do not** use `ratchet_census.py summarize` (or `--target-faction`) to measure the search effect — it ignores search seats and pools all six seats, including rivals that did not run the search under test. Report observed search-seat games, raw `wins/games`, win-rate delta, paired flips, exact two-sided McNemar `p`-value, and VP share delta from `summarize_matrix.py`’s summary (`ai-bench-summary/summary.md` and Actions Job Summary). If a 95% Wilson interval is needed, compute it from **only** those searched-seat `wins/games` counts printed in `summarize_matrix.py`’s headline or per-faction table. Any whole-table figure from `ratchet_census.py` on a search run must be explicitly labeled as **all seats**, not the search effect.

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=<baseline-sha> \
  -f seed_start=60001 \
  -f games_per_shard=128 \
  -f shards=16 \
  -f players=6 \
  -f difficulty=hard \
  -f random_all_factions=true
```

### 4. Default headless Fast AI vs search / Live AI (6-player random roster)

Under the Asymmetric Compute Budget (RFC #3236), `legatum-sim` defaults Normal seats to the **Fast AI** (`SearchConfig::fast_normal()` / `experimental_full()`, `jtd=0`, `jta=false`) when `baseline_search` / `candidate_search` are `""` — NOT the Live AI (`SearchConfig::live_normal()`, `jtd=3,jta`, which is the default in human-facing browser WASM / online `Host` sessions). Use leading preset shorthands `--search fast` (explicit Fast AI, `jtd=0`) and `--search live` (the Live AI, `jtd=3,jta`, optionally with overrides such as `live,opr`) whenever benchmarking or comparing the Live AI in `legatum-sim` or `ai-bench.yml`. For local paired `--search-rotation` runs against Live AI rivals (or all-Live-AI censuses / Proxy-vs-Live-AI runs), pass `--rival-search <spec>` (e.g. `--rival-search live`; omitted keeps `fast_normal()` bit-identically, and `--rival-search` requires at least one eligible non-focal, non-legacy scripted seat). For scenario evaluations, `legatum-sim scenario` runs plain `ScriptedBrain` (no search) on the evaluated seat and `fast_normal()` on AI rivals by default; pass `--search <spec>` (e.g. `--search live`) and optionally `--rival-search <spec>` to evaluate true `SearchBrain`-parity AI play on the scenario seat or rivals.

Always use `-f players=6` and `-f random_all_factions=true` (leaving `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset) for paired Fast AI / Live AI comparisons:

```sh
gh workflow run ai-bench.yml \
  -f candidate_ref=<your-branch-or-sha> \
  -f baseline_ref=<baseline-sha> \
  -f candidate_search="live" \
  -f seed_start=60001 \
  -f games_per_shard=64 \
  -f shards=16 \
  -f players=6 \
  -f difficulty=hard \
  -f random_all_factions=true
```

To compare the default headless Fast AI (`jtd=0`, `jta=false`) against a search candidate, pass `-f candidate_search="live"` or `-f candidate_search="k=2,h=10,d=1,r=3,z,jt,jtb=280,vf,wp"` (keeping `baseline_search=""`); `summarize_matrix.py` matches the rotated search seat across both arms and verifies identical rosters. For deeper Layer 2 tactical search sweeps, pass `jtd=1` (3-turn horizon, 3 theaters, 10 units/theater, 320 default budget, 3 foe policies), `jtd=2` (4-turn horizon, 3 theaters, 12 units/theater, 600 default budget), or `jtd=3` (`LiveTactical v2`: 4-turn horizon, 3 theaters, 14 units/theater, 960 default budget, up to 4 deduplicated adversarial foe policies with risk-aware minimax scoring, spillover v2 continuation, top-2 basin beam descent, and pair-swap polish) alongside `jt`, and optionally add `jta` (Tactical v3 air-aware `joint_tactics::Arena`; requires `jt` and `jtd>=1`) — the `live` preset expands to `k=0,jt,jtd=3,jta,vf,wp` (NOT `k=0,jt,jtd=3,vf,wp`, which leaves `jta=false` and is a distinct `SearchConfig` profile). Use `-f candidate_search="live"` (the human-facing Live AI `jtd=3,jta`) or `-f candidate_search="k=0,jt,jtd=3,vf,wp"` (non-air `jtd=3` ablation); `jtd=0,jta=false` is the headless `fast` default, `jtd>=1` without `jt` or `jta` without `jt` + `jtd>=1` is a parse error, and combining `jtd`/`jtb`/`jta` labels as `-jtd<N>[-jtb<B>][-jta]`. For plain-vs-plain full-lobby runs (both `baseline_search` and `candidate_search` empty), the single-seat headline win rate is omitted and the per-faction breakdown counts every seat appearance across all games.

### 5. Head-to-head for one AI gene

A paired run changes the gene in every seat at once, so it shows balance, not strength. To test strength, some seats of each game play the gene and the others don't.

**On Actions (the result to quote).** `ai-bench.yml` takes no params files, so set the gene by people on a scratch branch, in `DecisionParams::builtin_for_difficulty` (`crates/ai/src/params.rs`), Normal level only. One commit has it on for half the peoples and off for the rest; the next commit swaps the halves. Run the 6-player random all-civilizations census command above (`players=6`, `random_all_factions=true`) with the first as `baseline_ref` and the second as `candidate_ref`. From the per-people table, wins with the gene are the first half's baseline wins plus the second half's candidate wins; the rest are wins without it. Halves of 7 and 6 peoples even out over the two arms. Never merge the branch.

**With params files (a quick local check).** Seat `s` of game `i` plays the opponent file when `s + i` is odd, so use an even number of games:

```sh
echo '{"schema":1,"name":"on","decisions":{"<gene>":1}}' > on.json
echo '{"schema":1,"name":"off","decisions":{"<gene>":0}}' > off.json
cargo run --release -p legatum-sim -- --players 6 --random-all-factions --difficulty normal \
  --games 2 --seed <first-seed> --ai-params on.json --opponent-params off.json --out-dir <dir>
```

Each seat's `brain` in the output JSON says which file it played (`scripted@on`, `scripted@off`). Since #2969 these seats play the shipped AI, search included; head-to-heads from before that used the plain scripted AI for any seat with a file.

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

The summary (`tools/sim/summarize_matrix.py`, saved as `ai-bench-summary/summary.md` and printed in the Actions Job Summary) validates complete shard/seed coverage, matching rosters, and panic records, and reports paired win rate (raw `wins/games`), relative WR lift, exact two-sided McNemar `p`-value, VP share, average rank, eliminations, turn-time latency (`avg / p50 / p95 / p99 / max`), and per-faction breakdown (raw `wins/games` per civilization). `summarize_matrix.py` does not print Wilson intervals: for **plain full-lobby runs** (both search inputs empty), use `python3 tools/sim/ratchet_census.py summarize` (one arm at a time via `--prefix cand` or `--prefix base`, plus `--target-faction <Faction>` for paired full-table target checks); for **rotated-search runs**, compute any 95% Wilson interval directly from **only** the searched-seat `wins/games` counts printed in `summarize_matrix.py`’s headline or per-faction table (`ratchet_census.py summarize` pools all six seats and must not be used to report the search effect; label any `ratchet_census.py` table on a search run as all seats). Before citing any run, also verify from the run inputs or shard artifacts that `players=6` and `--random-all-factions` were used (with no pinned or fixed roster selector) and report observed seat appearances and uncertainty.

## Notes & Limits

- **Scope:** Pair the hosted matrix with the public human gate (`tools/sim/human_bench.py`, `docs/sim-results/human-bench/README.md`): recorded human games replayed against the candidate from turn 1, plus the checkpoint suite. An AI default change needs its `Gate: PASS`. Do not require private out-of-Git tapes.
- **Security:** `workflow_dispatch` only, `permissions: contents: read`, zero secrets, SHA-pinned actions.
- **Shard cap:** `shards` is bounded to `1..20` (up to 80 free vCPUs on public GitHub Actions) and `games_per_shard` to `1..160` (each shard has a 30-minute timeout on 4 vCPUs).
- **Determinism:** Every shard uses disjoint seeds `seed_start + shard * games_per_shard`, so baseline and candidate play the exact same seeds and rosters.
- **Binary & baseline caching:** The `build` job runs twice at once, on its own `ubuntu-24.04-arm` runner for the baseline and for the candidate, builds `--bin legatum-sim` with ThinLTO (`lto = "thin"`) and `-C target-cpu=neoverse-n2`, and looks up each compiled binary (`actions/cache`, `ai-bench-bin-v4`) keyed on `(profile, runner.os, runner.arch, sim_hash)`, where `sim_hash` hashes the full crate trees in `legatum-sim`'s transitive workspace graph (`crates/{core,ai,sim,wasm,archive,analysis,rl,client}`, including any `build.rs`) plus `.cargo`, `Cargo.toml`, `Cargo.lock`, and `rust-toolchain.toml`. Each shard also looks up its baseline JSON (`ai-bench-base-v2`) keyed on `(baseline_sim_hash, base_config_hash, seed, games_per_shard)` where `base_config_hash` hashes the workflow run configuration (`players`, `difficulty`, `random_all_factions`, `baseline_search`, and the unset legacy roster selectors). The base role can always save its binary. Candidate binaries and baseline shards are saved only when the corresponding commit is on `master`, including pinned SHAs in its history. If the history lookup fails, those writes are skipped. All refs can read matching entries. Repeated candidate sweeps against a baseline on `master` with unchanged sim dependency trees reuse both the compiled binary and cached baseline shards across non-sim commits (reused binaries retain their originally-built `LEGATUM_ENGINE_COMMIT` in raw shard metadata while the summary labels both arms with their resolved `HEAD` SHAs). Pass `-f skip_baseline_cache=true` to force a cold baseline shard rerun.
- **Speed profile:** Both simulators compile with a speed profile (PGO), which makes games about 10% faster and never changes a result. `.github/workflows/ai-bench-profile.yml` trains one for every simulator commit on `master` (about 5 minutes on a free runner). Each build uses the profile of the `master` commit its ref branched from. If that doesn't exist, it uses the newest one from the same toolchain (which can be older or newer than the ref), else none. The binary's cache key says which: the profile's own key, `fallback` or `plain`. A `plain` binary is replaced on the next run after any usable profile exists. A `fallback` binary is reused as it was compiled, even if the log shows a newer profile being restored, until the branch point's own profile exists; then the next run replaces it. The profile fades quickly as code changes, so branch from recent `master`.
- **Comparing the speed of two engines:** pass both `-f use_profile=false` and `-f skip_baseline_cache=true`. The profile fits `master`'s code better than the candidate's, and a cached baseline keeps the timings of an earlier run, whatever it was compiled with.
