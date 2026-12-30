# 2026-12-30: Colab is for GPU jobs only

- **Decision (user, 2026-12-30):** "we're going to go back to the rule that says collab should be used for GPUs and not for overflow", and "let's just use Colab now for dedicated GPU time for this task". The task is the AlphaZero research program, which has first call on Colab GPU time.
- **What stops:** Colab CPU runtimes, and CPU-only work on a Colab GPU runtime. A busy host or a full disk is no longer a reason to use Colab.
- **Where work goes now:**
  - Builds, tests, scripts, local simulations and CPU sweeps run on the Hetzner server, the MacBook, or EC2 through the managed `legatum-run` route.
  - Multi-game paired AI benchmarks and censuses stay on GitHub Actions (`ai-bench.yml`).
  - Colab runs jobs that need a GPU, such as neural network training. The CPU steps inside such a job, such as building its library or stepping games to feed the network, are part of it.
- **What stays:** prepaid Colab units need no per-issue approval for GPU jobs. Overage charges and extra units still need the maintainer's approval. The data, licence and session cleanup rules do not change.
- **Replaces:** the CPU and heavy self-play sweep parts of [the 2026-12-26 Colab approval](26-colab-compute-preapproved.md), the same clause in [the Hard AI compute decision](26-hard-ai-asymmetric-compute-and-operations.md), the use of Colab for CPU sweeps in [the AWS retirement decision](26-retire-aws-mac-tooling.md), and the 2026-12-27 guidance that made Colab the default overflow pool (#3598). The old AWS build box and spot batch tooling stays retired.
- **Why:** to keep Colab for dedicated GPU time, in the words above.

Issue: #4326.
