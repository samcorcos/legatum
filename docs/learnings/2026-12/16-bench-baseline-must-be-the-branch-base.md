# A paired benchmark against the moving `master` ref measures `master`'s changes too

**Date:** 2026-12-16 (peer review of PR #2074, Hard Inca)

**Finding.** `ai-bench.yml` builds two binaries: the baseline at `baseline_ref` and the candidate at `candidate_ref`. With `baseline_ref=master` and a branch that has not merged `master` since it was cut, the two arms differ by everything `master` gained in between, for all six seats, and not only by the branch's diff. The summary's per-faction delta then mixes the two.

**The case.** PR #2074's branch was cut from `8dc787423`. Before its later runs, `master` gained `settle_for_runaway = 30` for every Hard AI (#2075) and Rules 159, Russia's capital at population 2 (#2090). Its four runs for Inca, in order:

| Baseline | Shares the branch's base | Games | Inca |
| --- | --- | --- | --- |
| `8dc78742` | yes | 480 | -0.6 pp, p=0.845 |
| `50f76529` (has #2075) | no | 2,048 | +1.0 pp, p=0.358 |
| `bf722279` (has #2075 and Rules 159) | no | 480 | +5.6 pp, p=0.010 |
| `d4a56639` (has #2075 and Rules 159) | no | 2,048 | +8.5 pp, p=0.000 |

The candidate also changed between runs, so the jump may be real. The data cannot separate it from the baseline's rule and AI changes.

**How to check a cited run.** The "Summarize paired results" job prints both commits (`Baseline: master (<sha>, ...)`, `Candidate: <branch> (<sha>, ...)`). Run `git merge-base <candidate-sha> <baseline-sha>`: the comparison is clean only when the result is the baseline commit.

**Rule for authors and reviewers.**

- Before a held-out run, merge current `master` into the branch, then pass that exact `master` commit as `baseline_ref`, not the name `master`.
- A reviewer checks the merge base of the two commits in the run summary before reading the win rates.
- Report every run made for a PR, including nulls. A pre-declared held-out that came back flat is part of the evidence.
