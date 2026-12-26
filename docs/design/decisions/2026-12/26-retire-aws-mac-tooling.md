# Retire AWS cloud-sim/build-box tooling, Mac-era Astra/ops scripts, and superseded sim harnesses (2026-12-26)

**Decision:** Retire and delete the AWS EC2/spot build-box and batch tooling (formerly `tools/{cloud}/`, `infra/cloud-box/`, `infra/cloud-sims/`, and the `cloud.env` template), the Mac-era Codex/Astra queue and ops scripts (formerly `tools/{astra,ops}/` and `webkit-docker.sh`), and the superseded local/cloud AI benchmark harnesses (`hard_vs_human`, `war_suite`, `war_trace`, `war_script`, `scenario_gate`, `crates/ai/src/designer.rs`, `card_loop`, `quality_gate.py`, `nightly.sh`, `decision_audit`, `seat_run`, `tools/decision-audit/`). Keep `audit_states.rs` (needed to maintain `tools/sim/human_bench.py`), `combat_lab.rs`, `hill_suite.rs`, `rush_ladder.rs`, `scenario_cut.rs`, and `scenario_check.rs`.

Current compute and gating workflow:
- **CI and verification:** GitHub Actions (`.github/workflows/ci.yml`, Chromium) and `tools/ci/local-ci.sh` replace the AWS build box, `verify-branch.sh`, and Mac Docker WebKit container. For WebKit checks on Linux after building `app/`, run `npx playwright install --with-deps webkit` followed by `LEGATUM_E2E_BROWSER=webkit npx playwright test` or `LEGATUM_E2E_BROWSERS=webkit npm run e2e:hosted`.
- **Retired AWS Terraform modules:** `infra/cloud-box/` and `infra/cloud-sims/` are retired and unusable (for example, `infra/cloud-box/main.tf` references the deleted `idle-watch.sh`) until maintainer PR D removes `infra/cloud-*` under the hard governance fence.
- **Large paired AI proofs and censuses:** GitHub Actions (`.github/workflows/ai-bench.yml`, `.claude/skills/legatum-ai-bench/SKILL.md`) and prepaid Google Colab compute ([26-colab-compute-preapproved.md](26-colab-compute-preapproved.md)) replace AWS spot batches and the cloud-box idle filler.
- **AI quality gate:** `tools/sim/human_bench.py` (`docs/sim-results/human-bench/README.md`) plus paired `ai-bench.yml` censuses replace the human-seat benchmark, war suite, scenario gate, card loop, nightly battery, and designer-seat score.

**Why:** The maintainer confirmed on 2026-12-25 that AWS is no longer used for builds or simulations, Mac-era Codex/Astra queue runners and ops wrappers are no longer used, and `human_bench.py` + GitHub Actions `ai-bench.yml` replace the older benchmark harnesses and decision-audit stack. Removing ~20k LOC of unmaintained scripts and harnesses reduces drift, dead callers, and maintenance surface.

**Supersedes:**
- [2026-10.md](../2026-10.md) (2026-10-08 and 2026-10-23 AWS/cloud training and build-box clauses; 2026-10-17 human-seat benchmark and war-scenario gate clause).
- [2026-11.md](../2026-11.md) (2026-11-07 designer-seat headline metric clause; 2026-11-22 war-suite, nightly position runs, and card-loop fixture clause).

Issue/PR: #3161, #3282.
