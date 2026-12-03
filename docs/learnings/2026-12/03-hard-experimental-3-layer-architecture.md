# Hard (experimental) 3-layer architecture: why Stage 3 confirmation and Layer 1+2+3 synergy unlock wins

On Rules 85 (base `041ab586`, PR #770, Refs #755 / #765 / #766), we built and validated an opt-in 3-layer `Hard (experimental)` AI (`SearchConfig::experimental_full()`, `--search k=0,jt,vf,wp`) that remains strictly `PlayerView`-only, deterministic, and decoupled from shipped Hard defaults.

## Architecture

1. **Layer 1 — Strategic Win-Plan (`crates/ai/src/search/win_plan.rs`, `wp`):** commits each empire to an explicit victory path (Expansion/VP, Domination, or Defensive Consolidation) from public standings, guides the research queue toward the active plan's value-maximizing tech, spends surplus treasury above safety reserves on high-value upgrades/buys, and enforces diplomacy restraint against uncoordinated multi-front wars.
2. **Layer 2 — Joint-Army Tactical Search (`crates/ai/src/search/joint_tactics.rs`, `jt`):** detects up to two active combat theaters (`Defend > Attack > Field`) from `PlayerView` alone, builds a local 11×11 tactical arena stepped with `legatum_core::rules::resolve_tactical_turn`, and runs Portfolio Greedy Search + per-unit coordinate descent over a 2-turn strength-aware rollout (`HORIZON = 2`) with Common Random Numbers.
3. **Layer 3 — Calibrated Position Value Function (`crates/ai/src/search/value_fn.rs`, `vf`):** offline-fitted position evaluation from `PlayerView` features that calibrates Layer 2's tactical leaf score and drives an `O(cities * K)` macro production scorer.

## Lesson 1: Eliminating winner's curse in tactical search (Stage 3 confirmation)

Early iterations of Layer 2 evaluated candidates on only the search CRN seeds (`SEARCH_SAMPLES = 4`) and accepted any candidate whose in-sample mean exceeded Hard's orders by a fixed threshold. Because coordinate descent tests dozens of candidate order sets per theater against noisy combat dice, selecting the in-sample maximum suffers from classic **winner's curse**: noisy dice rolls on 4 seeds routinely make a reckless attack look +30 Production better than Hard when its true expectation is negative.

Adding **Stage 3 disjoint out-of-sample paired confirmation** (`CONFIRM_SAMPLES = 12`, alternating 6 Hard-foe and 6 Sortie-foe Turn-1 responses on 12 unseen dice seeds derived from a separate RNG sub-stream) eliminated those false overrides. A candidate now replaces Hard's orders only if it clears both a minimum mean gain (`mean_d >= MIN_GAIN = 20`) and a paired t-statistic gate (`mean_d^2 * n * (n - 1) >= 2 * ss`, i.e., `t >= sqrt(2) ≈ 1.41`). Whenever no candidate clears Stage 3, Hard's scripted orders stand unchanged.

## Lesson 2: Why Layer 2 alone moved VP share while Layer 1 + 2 + 3 unlocked wins

We measured both Layer 2 alone (`k=0,jt`) and the full 3-layer stack (`k=0,jt,vf,wp`) on the same **600 disjoint held-out paired 6-player games** (`seeds 1001..1600`, rotated seat `(seed - 1001) % 6` vs 5 shipped Hard opponents):

| Arm (`seeds 1001..1600`, N=600) | Wins | Win Rate | Delta vs Hard (95% CI) | Discordant (`exp`/`base`) | Exact McNemar `p` | 5-Hard Field WR | Mean VP Share | VP Share Delta (95% CI) | Paired t `p` (Sign `p`) | Native Latency (med / p95) |
|---|---|---|---|---|---|---|---|---|---|---|
| Shipped Hard (baseline) | 104/600 | 17.33% | — | — | — | — | 17.05% | — | — | — |
| Layer 2 alone (`k=0,jt`) | 115/600 | 19.17% | +1.83 pp [-1.32, +4.99] | 52 / 41 | 0.2997 | 16.17% (485/3000) | 18.23% | +1.18 pp [+0.39, +1.96] | 0.0033 (0.0612) | 8 ms / 88 ms |
| **Full 3-layer (`k=0,jt,vf,wp`)** | **132/600** | **22.00%** | **+4.67 pp [+0.98, +8.35]** | **78 / 50** | **0.0167** | **15.60% (468/3000)** | **18.29%** | **+1.24 pp [+0.27, +2.22]** | **0.0127 (0.0902)** | **4 ms / 46 ms** |

*Reliability:* `0` panics and `0` stalls across all 600 games in every arm (average game length `196.9` turns for `k=0,jt,vf,wp` vs `200.3` for shipped Hard). *Latency note:* measured on native release (`legatum-sim`, 107,492 turns for `k=0,jt,vf,wp`), not WASM.

**Why the jump from +1.83 pp to +4.67 pp happens:**
- **Layer 2 alone (`k=0,jt`)** wins tactical exchanges and city sieges reliably enough to produce a highly significant **VP share gain** (`+1.18 pp`, `t = 2.953`, `p = 0.0033`), yet its win-rate lift (`+1.83 pp`, `p = 0.30`) is diluted because tactical efficiency alone does not stop Hard's macro layer from drifting into unfocused tech paths, sitting on unspent Gold, or opening low-value second fronts that stall a VP hold.
- **Adding Layer 3 (`vf`) + Layer 1 (`wp`)** converts those tactical and territorial edges into actual game endings: explicit win-path commitment, value-guided production/tech, surplus treasury deployment, and diplomacy restraint turn `+1.24 pp` VP share into **`+4.67 pp` wins** (`22.00%` vs `17.33%` baseline, `p = 0.0167`; `+6.40 pp` above the 5 Hard field opponents at `15.60%`) while simultaneously **cutting median/p95 turn latency in half** (`4 ms / 46 ms` vs `8 ms / 88 ms`) because fewer wasteful multi-front wars trigger active tactical theaters.

## Exact benchmark commands

```sh
# Shipped Hard baseline (600 games, seeds 1001..1600):
legatum-sim --players 6 --difficulty hard --games <N> --seed <start> --out-dir <dir>

# Layer 2 alone (k=0,jt; 10 rotated chunks of 60 games, seeds 1001..1600):
for i in 0 1 2 3 4 5 6 7 8 9; do
  start=$((1001 + i * 60))
  legatum-sim --players 6 --difficulty hard --games 60 --seed "$start" \
    --search k=0,jt --search-rotation --out-dir "/tmp/bench-755-heldout-chunks/c${start}-$((start+59))"
done

# Full 3-layer Hard (experimental) (k=0,jt,vf,wp; 10 rotated chunks of 60 games, seeds 1001..1600):
for i in 0 1 2 3 4 5 6 7 8 9; do
  start=$((1001 + i * 60))
  legatum-sim --players 6 --difficulty hard --games 60 --seed "$start" \
    --search k=0,jt,vf,wp --search-rotation --out-dir "/tmp/bench-770-heldout-full/c${start}-$((start+59))"
done
```
