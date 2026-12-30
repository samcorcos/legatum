# Hard AI asymmetric compute budget and executable operations roadmap

**Date:** 2026-12-26 (decided by the user, issue 3236)

> **Partly replaced on 2026-12-30:** Colab is now for GPU jobs only, so self-play sweeps that need no GPU no longer run there; see [30-colab-is-for-gpu-jobs-only.md](30-colab-is-for-gpu-jobs-only.md).

**Decision (user).**
- Hard AI being competitive against skilled humans matters more than minimal live turn time.
- **Simulation, training and CI (`Fast`):** keep at least 95% of current baseline throughput.
- **Live play (`Live`):** whole-lobby p95 of at most 2.0 s per turn, including resolution. This replaces the 1 s target in `plans/ai-war.md`.
- **Colab is pre-approved; the other 2026-12-08 rules stay.** Prepaid Google Colab compute units are pre-approved for GPU training and heavy self-play sweeps (prepaid subscription credits only; see [26-colab-compute-preapproved.md](26-colab-compute-preapproved.md)), using only public, self-play, or explicitly approved data. Any other paid compute still needs approval per issue, with a cap. Shipped Hard stays readable. That rule is reopened with the user only if an undistilled neural model beats the best readable one by at least 3 points in held-out full games at matched latency, and distillation loses most of the gain.

**Plan (three-model RFC, [#3236](https://github.com/samcorcos/legatum/issues/3236#issuecomment-8084200018), which holds the full gates).**
1. **G0:** match an uninterrupted `Session`, play to the natural end, and cover at least 8 positions from at least 6 games.
2. **G1:** operations (`Strike`, `Defend`) that keep their target and resources through the final orders, with no full-game regression. `Prepare` is a separate test arm.
3. **G2, G3:** confirm that better choices exist, then ship a readable ranker only at +3 points or more over shipped Hard.
4. **G4:** after G1 and G3, ship `Live` search only at +2.5 points or more over `Fast` (95% CI above 0), within 2.0 s p95 in WASM. It will plan in the background with fixed rollout counts, never timers.
5. **G5:** a preregistered series of at least 10 games against the user.

**Why.**
- Turns are simultaneous, and humans average more than a second per turn.
- In exploratory runs Hard switched targets and missed captures that a fixed target made (Delhi 0/8 against 8/8). These are capture results, not win rates.
- The bundled human-prior patch (#3239) failed the human benchmark, and flat 1-hex RL (#2309) won no evaluation games. Whether live search helps is unproven; G4 decides.

**What we give up.** A player who ends a turn at once may wait up to about 2 s, occasionally longer, once `Live` ships. Both profiles need their own determinism tests and benchmarks.
