---
name: legatum-ops
description: "This skill should be used when supervising or running Legatum's parallel work at scale (many Claude agents, Codex/Astra tasks, simulation cohorts, releases): budgeting tokens and usage limits, choosing concurrency, recovering from failures, and keeping the machine efficient. It's the operations playbook, built from real incidents."
---

# Legatum operations playbook (self-updating)

Any agent that learns an operations rule updates it. The [constraint loop](../../../docs/ops/loops/constraints.md) finds and fixes what slows development down (it replaced the `legatum-ops-supervisor` agent on 2026-12-30). Keep this file to current rules, one line each with date and who; put incidents and detail in `references/`. Delete anything proven wrong.

**Where work happens now (updated 2026-12-25, #3161).** GitHub `samcorcos/legatum` `master` is the source of truth (branch, PR, CI via `.github/workflows/ci.yml` or `tools/ci/local-ci.sh`, peer review and merge on GitHub per `docs/ops/multi-agent.md`). Playtests are Cloudflare Pages previews. AWS `cloud-box`/`cloud-sims` and the Mac-era Codex/Astra queue & ops scripts (formerly under `tools/{cloud,astra,ops}`) are retired; see `docs/design/decisions/2026-12/26-retire-aws-mac-tooling.md`.

## Principle

- Question every requirement first: question, delete, simplify, accelerate, automate (user, 2026-10-04).
- A new standing check is added whenever we find a cost nobody was measuring (user, 2026-10-06).
- A policy change does not reach running tasks: their prompts are frozen at start. Edit pending tasks and tell the lead about running ones (2026-10-04).

## Budgets and concurrency

- Claude and Codex budgets are both limited and cannot grow; pace both, and move work to whichever is further ahead of its pace (user, 2026-10-04).
- Default to at most 4-5 concurrent Claude agents; about 12 Opus agents once exhausted the 5-hour window and every agent died mid-task (2026-10-03). Above 60% of the window stop spawning; above 80% have agents commit WIP and pause.
- Extra usage stays off; never suggest turning it on (user, 2026-10-04).
- Model choice: cheapest model that meets the bar (table in `legatum-workflow`). Use Opus 5.6 instead of Fable, including for diagnosis and audits, unless the user asks for Fable by name (user, 2026-12-30; ends the 2026-11-11 allowance).
- Near 90% of the main session's context, the lead writes current state to the handoff before compaction.

## Standing rules

- Verify a long job's first unit of progress within minutes of launching it (first game finished, first decision logged); do not trust the launch (2026-10-05).
- Judge a job by its exit code and a fresh status file, never by the tail of its log.
- Each agent uses its own scratch directory and its own worktree; never several agents in one worktree, and never borrow another job's `CARGO_TARGET_DIR`.
- Check ownership before re-running, requeuing or landing someone else's branch: if an open PR, a thread or an agent owns it, report instead (2026-10-10).
- A landed-check must see real commits: a branch that still equals the master it forked from is not "landed" (2026-10-10).
- Never `pkill -f` or `killall` shared patterns (a hook blocks them); kill by PID. Supervisor kills of other workloads may be denied by the classifier: report PIDs and evidence to the lead, do not retry.
- Benchmarks in task prompts must cap threads (`RAYON_NUM_THREADS=4`; historically also via the retired hard-vs-human.sh wrapper) (2026-10-10).
- State truth (2026-11-25): every session's progress checklist must show its true state. RUNNING needs live processes and fresh output; WAITING ON THE MAINTAINER needs a decision card in the thread plus a "Waiting on the maintainer: <what>" ✱ line, posted the moment the block starts, with the exact steps needed; DONE means the result is reported; anything else is STALLED and is a bug. The ops check classifies every queue, lane and session this way and puts anything stalled or mislabelled on the first line of its report.
- After any session restart (or a context reset), re-arm every background watcher and wait loop at once (they don't survive a restart; on 2026-11-24 a dead download watcher left the anim pilot silently idle for hours) and re-post the current state to the checklist.
- Product performance (sim speed, AI thinking time, app size and load, CI and test time, flakiness, dead code) belongs to `legatum-perf-supervisor` and its nightly ledger; the ops check tracks turn size, game length, AI quality, rework and system health (user, 2026-10-06; split 2026-11-21).

## Compute & simulations

- **AWS cloud-box and spot batches retired (2026-12-25, #3161):** the former cloud scripts under `tools/` have been deleted. The only AWS compute in use is the EC2 route managed by `legatum-run` (below). Never run `terraform apply` or any cloud infrastructure write without explicit maintainer approval.
- **GitHub Actions AI benchmark matrix (user, 2026-12-05; updated 2026-12-29, #3919):** for all multi-game paired `legatum-sim` benchmarks (`players=6`, `random_all_factions=true`; no 8-player confirmations or pinned/fixed rosters), dispatch `.github/workflows/ai-bench.yml` (`gh workflow run ai-bench.yml`) to fan out across up to 20 free 4-vCPU `ubuntu-24.04-arm` runners (~6–8 min) instead of grinding sequentially on a 2-core agent VM; see `.claude/skills/legatum-ai-bench/SKILL.md`.
- **Colab is for GPU jobs only (user, 2026-12-30):** prepaid Colab units go to jobs that need a GPU, AlphaZero research first. No Colab CPU runtimes, no CPU-only work on a Colab GPU, and no overflow to Colab when a host is busy. Builds, tests, scripts and CPU sweeps run on Hetzner, the MacBook or EC2 through the managed `~/.local/bin/legatum-run` route. See `.claude/skills/legatum-colab-gpu/SKILL.md` and `docs/design/decisions/2026-12/30-colab-is-for-gpu-jobs-only.md`.
- **Narrow Rust harnesses:** build a narrow Rust harness for a subsystem study; never write a second rules implementation (user, 2026-10-10).
- Gate size still matters: run the smallest cohort that answers the question.

## Decided and rejected

- A local open-weights LLM as a cheap tier: rejected for now (user, 2026-10-04).
- A big EC2 instance to make one job faster: no; offloading to relieve overload is wanted (user, 2026-10-04; revised 2026-10-10).
- No faction balance sims for now (user, 2026-12-30): the rules are changing too fast for the numbers to last. Play a game or two to check that a change works. An AI change still gets its strength test. This ends when he asks for balance again.
- Budget appetite: keep the pipeline full at about 5 agents rather than throttling to pace the window (user, 2026-10-04 evening).

## References (open only when needed)

| File | Open it when |
| --- | --- |
| `references/budgets-and-decisions.md` | You need the incidents and numbers behind the budget, concurrency and 2026-10-04 audit decisions |
| `references/mac-era-operations.md` | Historical reference for retired Mac-era operations (Codex lanes, runner, slot pool, watchdog, battery) when diagnosing old history |
| `references/cloud-batches.md` | Historical reference for retired AWS sim batches and build box (superseded 2026-12-25; current routing is under Compute & simulations above) |
