# Loop 4 — Game rules, economy, and victory

Focused hill-climbing loop for improving Legatum's core rules, pacing, economy, warfare, map generation, and mission/victory balance. Any agent family (`gemini`, `claude`, or `chatgpt`) can lead a campaign using the stub below.

**Goal:** Reduce dead turns after the winner is decided, reduce stalled missions and repetitive late-game chores, and keep multiple strategies and factions viable.

**Principles covered:** [Victory](../../design/principles-of-victory.md), [Economy](../../design/principles-of-economy.md), [Warfare](../../design/principles-of-warfare.md), [Empire Management](../../design/principles-of-empire-management.md), [Factions](../../design/principles-of-factions.md), and The Map (#4115).

## Stub (the whole thread or scheduled prompt)

```text
Run Legatum Loop 4 (Game rules, economy, and victory) for samcorcos/legatum as <gemini|claude|chatgpt>. Fetch origin, then read docs/ops/loops/game-rules.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Run one campaign of Loop 4 (Game rules, economy, and victory) on samcorcos/legatum as <gemini|claude|chatgpt>. Follow AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md, and docs/ops/loops/README.md.

1. Pick one target problem (never bundle unrelated rule changes)
- Use six players in total with every AI on Normal, including discovery games and saved-position experiments.
- Read Loop 1 findings, recent `docs/design/decisions/`, open `lane:core` issues/PRs, and the latest 6-player random census and mission/diplomacy diagnostics.
- Pick exactly one target metric for this campaign:
  - **Dead turns after the winner is decided:** measured by `tools/sim/diplomacy_metrics.py` on paired 6-player random games.
  - **Stalled or uncompletable missions:** measured by `tools/sim/mission_report.py` (chapter completion and stall rates across all 13 factions).
  - **Repetitive late-game chores:** measured on real human play or paired desktop playtests via `tools/games/analyse_games.py workload` (per-turn input percentiles and total active seconds; compute per-turn time percentiles separately from validated turn rows when needed). AI simulations cannot supply human clicks, taps, or active seconds.
  - **Structural faction win-rate imbalance (when AI fixes in Loop 2 cannot close the gap):** best/worst faction win-rate ratio moving toward `<= 1.5x` without weakening strong factions.
- Pre-register in the campaign issue before running tests: baseline `origin/master` 40-char SHA, hypothesis, exact primary metric, minimum worthwhile gain (`>= 10%` relative improvement), sample size, regression checks, and stop rule.

2. Design review first (mandatory for rules changes)
- Check the proposal against `.claude/skills/legatum-rules/references/index.md` and every matching Principles charter in `docs/design/design-doc.md#principles-charters`.
- Post a short Design Review RFC on a GitHub issue (`needs-design-review`), compare against the smallest credible change, and immediately dispatch an independent model family via T3 `delegate_task` (`role: "review"`) for design review.
- Any new core rule, mechanic reversal, or balance change affecting player-facing rules requires maintainer approval (`needs-human`) before merge unless already explicitly approved.

3. Measure cleanly (simulation metrics vs. human workload)
- Keep AI support in the same branch: every rule, unit, building, tech, or faction change ships with AI support so benchmark results reflect real play rather than a confused AI.
- **Simulation targets (dead turns, stalled missions, structural faction balance):** run multi-game simulations on GitHub Actions via `.github/workflows/ai-bench.yml` (`players=6`, `random_all_factions=true`, `difficulty=hard` for Normal, exact 40-char `baseline_ref` and `candidate_ref`, zero pinned or fixed rosters). Require at least **2,048 paired 6-player random games** on untouched held-out seeds (plus **2,000 additional held-out games** when claiming a faction best/worst ratio change) and at least **10% relative improvement** on the pre-registered primary metric with a **95% confidence interval strictly excluding zero**.
- **Human workload target (separate from AI simulations):** AI simulations do not measure human clicks, taps, or active seconds. Before merging, prove workload reduction with paired desktop playtests on matched late-game positions (recording inputs per turn and total active seconds via `analyse_games.py workload`, plus any required orders eliminated); confirm post-merge on uploaded human cohorts (`>= 30` games or `500` turns per arm). If human workload data is missing or below sample size, report it as **unverified** rather than claiming a workload win.
- **Guardrails (all must hold):**
  - Median game length stays within **250–300 turns**, and the share of games exceeding 300 turns does not rise.
  - Human inputs per turn do not rise in paired desktop playtests (and in post-merge `analyse_games.py workload` cohorts once `>= 30` games / `500` turns are recorded; note missing cohort data explicitly as unverified).
  - No rubber-banding or leader penalties (check Victory and Diplomacy Principles).
  - Never improve faction balance by weakening a faction's core strength or making factions play alike (check Factions Principles).
  - `legatum-design-reviewer: PASS` and `legatum-docs-reviewer: PASS` on the exact head SHA, matching `.claude/skills/legatum-rules/references/` updates, and a dated file in `docs/design/decisions/YYYY-MM/`.

4. Batch merges cleanly to protect Loops 2 and 3
- You may prototype and benchmark non-overlapping rule experiments on separate branches in parallel, but run **only one active confirmation experiment per rules area at a time**.
- Coordinate final `lane:core` integration so rules changes merge in clean **batches** (one new file in `crates/core/rules-changes/` per batch, refreshing affected scenarios, UI data and tape pins only when their contents change).
- After a rules batch merges onto `master`, notify Loops 2 and 3 to rebuild their starting baselines once against the new `master` SHA.

5. Stop and pause rules
- Drop a rule hypothesis after **2 failed versions** that do not hit the acceptance bar or violate a guardrail; record the result in `docs/learnings/YYYY-MM/`.
- After **5 consecutive non-winning candidates** or **7 days without a confirmed gain**, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`). Pause the loop only when those fail too, waking only when Loop 1, Loop 2, or the maintainer raises a new verified rules gap.
- Clean up extra worktrees, `target*` build output, and temporary files after every merge or handoff.
```

## Health and stopping

- **Healthy:** One clearly scoped rules campaign is in RFC, paired confirmation, or batched merge, with zero unverified rules changes and clean handoff to Loops 2 and 3 after merges.
- **Stop:** Pause the thread or scheduler when the maintainer asks, when the five new directions tried after a plateau have failed too, or when no verified rules bottleneck remains.
