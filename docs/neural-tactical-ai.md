# Training a Deterministic Neural Tactical AI on Cloud GPUs

> **Status:** Both neural models described below are **offline experiments**, not part of the shipped browser AI yet. On `master` today, `crates/ai/src/search/value_fn.rs` is an opt-in 18-feature fixed-point logistic evaluator (`#765`), while the 19-input quantized MLP refit is in Draft PR `#1120` (`#1103`) and the Entity-Attention tactical Transformer is tracked in `#1122`.

One of Legatum's core design rules is that **the AI never cheats**: Very Easy, Easy and Normal get no extra yields, no cheaper units, no combat bonuses, and no extra sight. A stronger AI has to *decide better* — while still running deterministically in the browser (WebAssembly) in milliseconds per turn.

This guide explains how we run offline cloud GPU experiments (PyTorch on NVIDIA L4 GPUs) to train small neural networks for Legatum's AI, what failed along the way, and how to build a similar pipeline for your own strategy game.

---

## 1. Why Not Full-Game Deep RL?

When people think of "ML for a 4X game," the first instinct is end-to-end reinforcement learning over a full 300-turn game. In practice, full-game RL stalls on 4X games (as seen in the CivRealm benchmark on Freeciv):
- **Credit assignment is too sparse:** a settler placement on turn 15 affects victory on turn 240.
- **The action space is huge and variable:** dozens of cities, tech trees, diplomacy deals, and hundreds of hexes.
- **Rules keep changing:** every balance patch invalidates a monolithic end-to-end policy.

Instead, we split our offline learning work into two bounded components designed to plug into the deterministic Rust engine:

1. **Position Value Evaluator (`#1103`, Draft PR `#1120`):** On `master`, `crates/ai/src/search/value_fn.rs` is an opt-in 18-feature fixed-point logistic regression. Our offline GPU experiment tests replacing its linear dot product with a compact quantized MLP (`19 -> 64 -> 32 -> 1`, ~3,400 `i32` weights) trained on self-play game snapshots to predict win probability from `PlayerView` features (~13 seconds to train on an L4 GPU once data is generated).
2. **Bounded Tactical Combat Policy (`#1122`, offline experiment):** Where the AI actually loses to humans is *fighting wars* — feeding units piecemeal into city fire, ignoring exposed shooters, failing to surround cities, or letting wounded units die. A local siege or border clash lasts 1–12 turns with 10–16 visible entities and dense combat feedback. That is the exact sweet spot for GPU RL.

---

## 2. Architecture: Rust Engine + Python GPU Trainer

The rules engine (`crates/core`) is never re-implemented in Python. Instead, a compiled Rust binary steps 96 real `legatum_core` arenas in parallel via `rayon` and speaks a minimal binary protocol over `stdin`/`stdout` to a PyTorch PPO trainer on the GPU:

```text
  Rust (`tactical_rl_env`, 12 vCPUs via rayon)          PyTorch PPO (NVIDIA L4 GPU)
  ────────────────────────────────────────────          ───────────────────────────
  96 parallel real `legatum_core` arenas        ──obs─▶  Entity-Attention Transformer
    • Strict `PlayerView` only (no fog cheat)            (24 -> 64, 2 layers, 4 heads)
    • 12 legal per-unit tactical macro-actions  ◀─act──  Masked Categorical policy + V(s)
    • `resolve_turn` exact simultaneous rules
```

### Why an Entity-Attention Transformer?
A hex map has a variable number of units in arbitrary positions. Instead of a fixed spatial grid, we represent a combat theater as an unordered set of up to `16` visible entities (the target city + up to 8 friendly combat units + visible enemy units), each described by `24` normalized `PlayerView` features:
- Ownership & type (`is_mine`, `is_enemy`, `is_city`, `is_mounted`, `is_siege`, `prod_cost`)
- Geometry & survival (`dx`, `dy`, `dist_to_city`, `in_city_fire_range`, `hp`, `fortify`, `terrain_defense`, `allies_near_city`)
- City state (`city_hp`, `city_low_hp`, `has_walls`, `walls_hp_frac`, `turn_frac`)
- Exact `PlayerView` combat forecasts from `legatum_core::forecast::forecast_attack_mode` (`city_melee_win_chance`, `best_enemy_kill_chance`, `expected_city_dmg`)

Two layers of multi-head self-attention (`d_model=64`, `4` heads, `dim_feedforward=128`, **77,709 total parameters**) let every friendly unit attend to every other friendly unit, every enemy unit, and the city simultaneously. A melee unit sees whether ranged allies are in position and whether the city is low HP; a wounded unit sees whether to retreat or finish the capture.

### Legal Macro-Actions Instead of Raw Hex Coordinates
Rather than predicting raw `(x, y)` coordinates (most of which are illegal or suicidal), each friendly unit picks from **12 legal, deterministic tactical macro-actions** translated into real `legatum_core::Order`s:

| ID | Macro-Action | Behavior |
| --: | --- | --- |
| 0 | `Hold / Fortify` | Hold tile and build fortify bonus |
| 1 | `Assault City` | Attack/enter city (melee) or fire at city (ranged) |
| 2 | `Focus Lowest-HP Enemy` | Attack or close in on the weakest visible enemy |
| 3 | `Snipe Enemy Shooter` | Prioritize visible enemy ranged units |
| 4 | `Stage Safe` | Approach city while staying outside city fire range (`dist >= 3`) |
| 5 | `Flank / Surround` | Move to an unoccupied passable hex adjacent to the city |
| 6 | `Retreat Wounded` | Step away from the city and nearby threats |
| 7 | `Ranged Unit-First` | Shoot weakest enemy in range, else city, else move to firing ring |
| 8 | `Ranged City-First` | Hammer city/walls from range to breach quickly |
| 9 | `Smart Charge City` | Attack city only if melee forecast `>= 50%` or city HP `<= 40` |
| 10 | `High-Ground Advance` | Step toward city preferring Hills/Forest defensive cover |
| 11 | `Kill-Confirm` | Attack the in-range enemy with highest forecast win chance |

Illegal actions (e.g. ranged actions for melee units, or shooter-sniping when no enemy shooter is visible) are masked out before softmax.

---

## 3. Benchmarking on Real Gameplay, Not Just Synthetic Arenas

Synthetic siege arenas (`combat_lab`-style grids across Ancient/Classical/Renaissance, Melee/Mixed/Shooters/Mounted, Walls, and Flat/Hills/River terrain) give broad coverage, but they can drift from real games where armies are wounded, mixed-era, and fighting across irregular terrain.

To prevent overfitting to synthetic maps, we train on a **50/50 mix** of synthetic arenas and **real mid-game combat snapshots** harvested automatically from live 6-player Normal games (any turn where an empire at war has 2+ military units within 3 hexes of an enemy city), and we evaluate on **two separate disjoint held-out benchmarks**:
- **Synthetic Held-Out (`256` arenas):** disjoint seeds vs. the shipped AI and naive `storm`.
- **Real-Gameplay Held-Out (`128` snapshots):** cut from disjoint 6-player Normal games vs. the shipped AI.

---

## 4. What Failed, What Worked, and How We Iterated

The most instructive part of training RL on a real strategy game is watching what the optimizer *actually* learns when your reward function has a loophole.

### Lesson 1: The "Passive Turtling" Reward Loophole (Gen 1 & Gen 2)
In our early reward function (`+4.0` to `+6.5` for capturing the city, `-1.0` per `100` Production of own units lost, `-0.02`/turn, no timeout penalty), a rational PPO agent did the math:
- Attacking a tough walled city with 40% odds risks `-3.0` in losses.
- Refusing to attack and retreating costs `-0.24` over 12 turns (`0` losses).

So after ~200 updates, pure PPO learned to **stop attacking hard cities altogether** (`SYNTH` capture rate collapsed to `0–3.5%`, even while net Production exchange looked great).

### Lesson 2: Decisive Siege Reward Shaping + Behavior-Cloning Warm-Start (Gen 3)
Two changes completely eliminated passive turtling:
1. **Price a city like a real 4X city:** raised capture bonus to `+10.0`, city/wall damage to `+1.5`, lowered own-loss weight to `-0.5`, and added a **`-1.5` stall penalty** if 12 turns expire without capturing. Now retreating from a winnable siege loses reward, while preserving wounded units and killing defenders still pays strongly.
2. **Behavior-Cloning (BC) warm-start:** before PPO starts, we roll out a fast heuristic teacher for 100 batched steps, keep only winning / positive-exchange episodes (~3,300 transitions), and pretrain the Transformer for 12 epochs (~2 seconds on GPU). PPO starts already knowing how to breach walls and focus-fire, then spends 1.1M+ turns discovering coordinated multi-unit timing.

### Progression Across Generations (Held-Out Benchmarks, Rules 119)

| Generation / Policy | Held-Out Real Gameplay (`128` pos) Cap % | Real Net Prod Exchange | Held-Out Synthetic (`256` arenas) Cap % | Synth Net Prod Exchange | Notes |
| --- | ---: | ---: | ---: | ---: | --- |
| **Shipped AI (`hard`)** | 23.44% | −97.5 | 14.45% | −547.1 | Baseline scripted AI |
| Naive `storm` | — | — | 26.95% | −593.8 | Suicides units straight into city |
| Gen 0 (200 upd, 460k turns, 8 act) | 29.69%* | +12.0* | 19.92% | −305.9 | *Evaluated on 64-pos real split |
| Gen 1 (pure PPO, `-1.0` loss pen) | 21.88% | +17.4 | 3.52% | −258.9 | Found passive-turtling loophole |
| Gen 2 (BC + 12 act, `-1.0` loss pen) | 25.00% | +11.6 | 16.41% | −262.4 | BC helped, still drifted passive >200 upd |
| **Gen 3 (`gen3-decisive`, 1.1M turns, INT8)** | **33.59% (+10.15 pp)** | **−24.0 (+73.5)** | **24.22% (+9.77 pp)** | **−398.2 (+148.9)** | Decisive siege rewards; cut real losses 57% |
| **Gen 4 (`gen4-polish`, 1.66M turns, INT8)** | **30.47% (+5.47 pp†)** | **−16.9 (+88.8†)** | **24.22% (+9.77 pp)** | **−384.4 (+162.7)** | Faster captures (`4.94` vs `5.63` turns), −63% real losses; confirmed asymptote |

*†Gen 4 evaluated after a `master` commit shifted the 128-snapshot real shipped-AI baseline to `25.00%` / `−105.7` (`gen3-decisive` scored `28.91%` / `−29.8` on that same baseline).*

---

## 5. Path to Deterministic Browser WebAssembly

A browser 4X game cannot ship PyTorch or depend on a GPU at runtime, and Legatum requires bit-identical native and WASM replays (`docs/learnings.md`). Here is what we have measured so far versus what remains a target for Rust/WASM integration:

- **Measured offline (`#1122` [results](https://github.com/samcorcos/legatum/issues/1122#issuecomment-7507173373)):**
  - **Model size & training time:** `77,709` parameters (~78 KB at 1 byte per weight), trained in ~40–75 minutes per generation on a single NVIDIA L4 GPU.
  - **Aggregate INT8 parity on evaluated suites:** Post-training `int8` weight quantization preserved aggregate capture rate and net Production exchange on both held-out evaluation suites (Gen 3: `33.59%` real / `24.22%` synthetic captures; Gen 4: `30.47%` real / `24.22%` synthetic captures, `−16.9` real net exchange). Per-decision equivalence and full-game 6-player win-rate impact are not yet measured.
- **Targets for future Rust/WASM integration (not yet implemented or benchmarked in-engine):**
  - **Zero-allocation integer inference:** Following the fixed-point pattern in `crates/ai/src/search/value_fn.rs`, export weights to static integer arrays with `i64` accumulators and truncating division, targeting zero heap allocations, bit-exact native/WASM parity, and sub-millisecond inference per combat theater (to be verified with golden-vector tests and WASM latency benchmarks before shipping).
  - **Refitting after rules changes:** Because the inputs are relative shares and live `forecast_attack_mode` outputs rather than hardcoded unit IDs, the design is intended to tolerate minor balance tweaks and support offline refitting after major combat reworks; actual cross-patch robustness remains to be measured as rules evolve.

---

## Further Reading

- [docs/design/research/ai-strategy-options-2026-10-27.md](design/research/ai-strategy-options-2026-10-27.md) — why operational and tactical war AI is the primary bottleneck in 4X games.
- [crates/ai/src/search/value_fn.rs](../crates/ai/src/search/value_fn.rs) — deterministic integer position evaluator (`PlayerView`-only).
- [crates/sim/examples/combat_lab.rs](../crates/sim/examples/combat_lab.rs) — mass city-siege benchmark on the real engine.
- [ARCHITECTURE.md](../ARCHITECTURE.md) — crate graph, simultaneous turn pipeline, and determinism invariants.
