# Prepaid Google Colab compute pre-approved for AI experiments and training

**Date:** 2026-12-26 (decided by the user, superseding the Colab-approval clause of [2026-12-08](../2026-12.md) and updating [26-hard-ai-asymmetric-compute-and-operations.md](26-hard-ai-asymmetric-compute-and-operations.md))

> **Partly replaced on 2026-12-30:** Colab is now for GPU jobs only. The CPU, TPU and heavy self-play sweep parts below are history; see [30-colab-is-for-gpu-jobs-only.md](30-colab-is-for-gpu-jobs-only.md).

**Decision (user).**
- Agents may use prepaid Google Colab compute units (CPU, GPU, and TPU via `colab --auth=adc`) without per-issue permission for Legatum AI training, heavy self-play counterfactual sweeps, and experiments.
- Use prepaid subscription credits only; never incur overage charges or buy extra units without the maintainer's approval. Use `colab run` for short jobs, or the skill's `ssh` workflow with its cleanup trap for long ones, and confirm your own session is gone on exit.
- **The other 2026-12-08 rules stay.** Only checked-in public data, synthetic/self-play data, or explicitly approved data may be uploaded to Colab (never unapproved private human replays, tokens, or account identifiers). Generated art stays on openly licensed base weights. Shipped Hard stays readable; the bar for reopening that with the user is unchanged (see [the Hard AI decision](26-hard-ai-asymmetric-compute-and-operations.md)). Any other paid GPU or cloud compute still needs per-issue approval with a cap.
- **Compute routing:** Prefer GitHub Actions (`ai-bench.yml`) for standard multi-game paired benchmarks and censuses, Colab for GPU training and heavy self-play sweeps, and keep the private dev server focused on agent development, builds, tests, and short private-tape checks that cannot leave private machines.

**Why.**
- The subscription's prepaid Colab units went largely unused under per-issue approval.
- Offloading heavy sweeps and neural experiments to Colab and GitHub Actions keeps the private dev server responsive for concurrent agent dev and test worktrees.

**What we give up.** The maintainer no longer reviews each Colab run or its cap in advance, so a wasteful run can burn through the month's prepaid units before anyone notices.
