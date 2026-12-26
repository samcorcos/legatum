# Hard AI asymmetric compute budget and executable operations roadmap

**Date:** 2026-12-26 (decided by the user, issue 3236)

**Decision.**
- **Primary objective:** Hard AI competitiveness against skilled human players takes precedence over microsecond live-turn budgets.
- **Asymmetric performance budget:**
  - **Headless simulation / training / CI (`Fast` profile):** stay maximally performant (`>= 95%` of current baseline throughput) so large paired sweeps and counterfactual labeling run fast.
  - **Live human play (`Live` profile, browser/phone/online):** up to **1–2 seconds per turn** (`whole-lobby p95 <= 2.0 s` including turn resolution) is acceptable because turns are simultaneous and human players average more than a second per turn; AI computes asynchronously in background workers while the player thinks, using fixed rollout-count budgets (never wall-clock timers) so native and WASM remain bit-for-bit deterministic.
- **Execution plan (unanimous 3-model Consensus RFC on #3236):**
  1. Complete **G0** control parity (`Session`-identical shipped Hard, `T500` natural end) across `>= 8` distinct positions.
  2. Build **Phase 1** executable operations (`Strike` with anti-thrash commitment, fixed assault pressing, and tested `Prepare` phase; `Defend` with emergency reserves/walls) backed by one enforceable end-to-end `OperationAllocation` record (`gold_floor`, `protected_units`, `reserved_production_cities`, `research_priority`) enforced through `value_fn`, `win_plan`, and `joint_tactics` and verified on final emitted orders.
  3. Build **Phase 2** counterfactual opportunity validation (**G2**) and a readable additive integer operation ranker (**G3**), keeping the 2026-12-08 explainability and Colab GPU approval rules intact until **G2/G3** justifies an offline GPU challenger or league self-play run.
  4. Build **Phase 3** `Live` search infrastructure (zero-delay browser worker, authoritative online-host preplanning, hardened background adoption, explicit non-recursive continuation policy) and ship `Live` search only if it beats `Fast` by `>= +2.5 pp` within `p95 <= 2.0 s` (**G4**), culminating in a preregistered human competitiveness bar (**G5**).

**Why.**
- Skilled humans consistently snowball past Hard AI (e.g., T18 early war, Keshig/Legionary timing attacks, gold-banked batch upgrades, choke holds) while Hard AIs thrash between targets, fail to execute committed `Strike` assaults, and stay broke/passive on defense.
- Prior rule-patch nudges (PR #3239 v1/v2) and naive flat 1-hex RL (`#2309`/`#2361`/`#2425`) hit structural walls; separating fast simulation throughput from a 1–2 s live simultaneous-turn search budget unlocks test-time lookahead over executable operations without slowing simulation benchmarks.

**What we give up.**
- Live games that end a turn immediately (before background worker planning finishes) may wait up to ~1–2 s at consequential commitment turns once `Live` search ships.
- Two reproducible AI profiles (`Fast` and `Live`) must both be tested for native/WASM determinism and benchmarked explicitly as themselves rather than proxying one with the other.
