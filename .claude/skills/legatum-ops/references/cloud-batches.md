# Ops: cloud simulation batches and AWS (retired 2026-12-25)

> **Retired (2026-12-25, #3161):** AWS `cloud-box`, AWS spot sim batches, and the former `tools/{cloud,ops}` scripts were retired and deleted (`docs/design/decisions/2026-12/26-retire-aws-mac-tooling.md`). Standard paired `legatum-sim` proofs now run on GitHub Actions (`.github/workflows/ai-bench.yml`, `.claude/skills/legatum-ai-bench/SKILL.md`), and GPU/heavy self-play sweeps run on prepaid Google Colab (`.claude/skills/legatum-colab-gpu/SKILL.md`). Keep this note as history only.

## Historical lessons that still apply
- **Narrow simulators (user, 2026-10-10):** when sims study one subsystem through full games, build a dedicated Rust harness that drives the real engine for just that slice (`combat_lab` is the model). Never write a second rules implementation.
- **Gate size is the main cost lever (2026-11-01 audit):** run the smallest cohort that answers the question.
- **Infrastructure changes need explicit maintainer approval:** never run `terraform apply` or paid cloud provisioning without the maintainer's approval.
