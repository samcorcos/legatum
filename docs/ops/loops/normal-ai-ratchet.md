# Loop 2 — AI strength and faction balance (Normal AI ratchet)

Focused hill-climbing loop for making the AI stronger and closing faction win-rate gaps (#1160, #3894) on `samcorcos/legatum`. Any agent family (`gemini`, `claude`, or `chatgpt`) can run or resume it using the stub below.

**Goal:** Make the AI beat its previous version (starting with the weakest factions) and beat human players more often, while closing the best/worst faction win-rate spread toward `1.5×`.

**Principles covered:** [Factions](../../design/principles-of-factions.md), [Warfare](../../design/principles-of-warfare.md), [Economy](../../design/principles-of-economy.md), [Victory](../../design/principles-of-victory.md), and AI Empires (#4110).

## Stub (the whole thread or scheduled prompt)

```text
Run Legatum Loop 2 (Normal AI ratchet) for samcorcos/legatum as <gemini|claude|chatgpt>. Fetch origin, then read docs/ops/loops/normal-ai-ratchet.md from origin/master and follow its "Prompt" section and your family's runner notes exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Run Legatum Loop 2 (AI strength and faction balance, #1160 / #3894) on samcorcos/legatum as <gemini|claude|chatgpt>. Follow AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md, docs/ops/loops/README.md, and your family's runner notes below.

1. Core objective, track isolation, and coordination
- Maintain up to two parallel, non-overlapping AI improvement tracks targeting the lowest-win-rate unblocked factions (or one shared AI decision track plus one single-faction track; skip any faction or file actively claimed by another thread or agent).
- Before opening new tracks:
  - Check whether a Loop 4 (`lane:core`) rules batch is currently merging. If a rules batch is actively landing, wait for it to merge before running fresh census or confirmation baselines.
  - Check open `status:handoff` issues and active Draft/Ready AI ratchet PRs and resume any unowned handoffs first.
  - Coordinate `crates/ai/` file-level claims with Loop 3 (`diplomacy.md`).
- Use isolated git worktrees and separate `CARGO_TARGET_DIR`s for each track so builds and edits never collide.
- Handle each track autonomously through `MERGED` (never self-review or self-merge). After a merge, run a fresh census and rotate the freed track to the next lowest-win-rate unblocked faction.

2. Standard benchmark format (6-player random all-civilizations FFA; #3919)
- Use Normal for every AI in discovery games, benchmarks and replay experiments. Required regression checks keep their fixed setups. Pass `difficulty=hard` in Actions so both old and new builds run Normal. Check the level and seat count in both reports.
- Run multi-game `legatum-sim` benchmarks on GitHub Actions via `.github/workflows/ai-bench.yml` whenever Actions is healthy (reserve local `legatum-sim` runs for tiny 1–2 game debug checks). Always pass full 40-char SHAs for `baseline_ref` and `candidate_ref`, and omit `label` (unsupported by the workflow).
- Every benchmark — census, screen, regression check, and untouched held-out verification — uses **six-player FFA with all six seats drawn uniformly at random without replacement from all civilizations in `Faction::ALL`**: `players=6`, `random_all_factions=true`, leaving `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset. Do **not** pin a target faction (`include_faction`), use fixed/rotated rosters, reroll seeds for a faction, or run 8-player confirmations.
- **Target-selection census (sample-size math for 13 civilizations):** each 6-player random game gives each faction an expected `6/13` (~46.2%) seat appearance, so a 1,024-game run yields ~473 seats per faction (fine for a quick status check, too small for final slot selection). Pool disjoint fresh batches (`tools/sim/ratchet_census.py dispatch`) until every faction reaches at least **1,536 observed seats** (**≥ 3,328 games**, e.g. two 2,048-game disjoint runs) before locking target selection or updating `docs/status/faction-ratchet-ledger.md`.
- **Cheap screen:** `players=6`, `random_all_factions=true`, `shards=16`, `games_per_shard=64` (1,024 paired games on discovery seeds) to drop dead ideas quickly.
- **Untouched held-out verification (pre-register exact 40-char SHAs, hypothesis, metric, and seed range before running; one look per candidate):**
  - **Shared AI changes (affecting all factions):** mixed-table half-roster swap on untouched fresh seeds (at least `2,048` paired games) with the **95% confidence interval strictly above `0` win rate per seat**.
  - **Single-faction changes:** paired 6-player random census on untouched fresh seeds (`2,048–4,096` paired games; pool disjoint batches when more target-faction seats are needed) showing **exact two-sided McNemar `p < 0.05`**, **95% CI strictly above `0`**, and positive `VP Share Δ` for the target faction inside the random sample.
  - Verify `players=6`, `--random-all-factions`, exact 40-char refs, seed coverage, and `0` panics directly from downloaded artifacts. For plain full-lobby runs (both search inputs empty), use `summarize_matrix.py` or `ratchet_census.py summarize --target-faction` for paired flips, exact two-sided McNemar `p`, and `VP Share Δ`, plus `ratchet_census.py summarize` (one arm at a time) for per-arm 95% Wilson CIs. For rotated-search runs (`--search-rotation`), use `summarize_matrix.py` only and compute any 95% Wilson CI strictly from its searched-seat `wins/games` counts.

3. Per-faction campaign workflow
1) Diagnose first (Human-Replay Decision-Diff Strategy):
   - Pull shard telemetry from the latest census and compare winning vs. losing games for the target faction against the top factions on survival (`Al%`, `d80`, `d160`), VP breakdown (`ScoreSources`: `missions`, `capitals_taken`, `total` in `crates/sim/src/telemetry.rs`), expansion (`c50`, `c100`, `Pop`, `Tech`), and mission completion (`telemetry.missions`).
   - Verify exact faction rules in `crates/core` and `.claude/skills/legatum-rules/references/factions.md` before changing AI code.
   - Replay recent human victories against the Normal AI for the target faction (via Loop 1 / checked-in `tools/sim/fixtures/human-games/` or verified `$LEGATUM_GAMES_READ_TOKEN` uploads on `origin/master` commits; never print tokens or load raw player text into context) and diff the human's turn-by-turn build order, tile improvements, tech timing, unit mix, and late-game close-out against the AI at the exact same board states.
2) Iterate cleanly:
   - **Respect the faction's defensive core and unique identity:** never weaken a strong faction to improve the best/worst ratio, and never remove a faction's distinctive mechanics or defensive core just to chase FFA aggression.
   - **Stack synergistic pieces before held-out verification:** screen the coherent combined package on discovery seeds, prune any piece that hurts `human_bench.py` or FFA, and only then run the pre-registered untouched held-out verification.
   - Distinguish weak AI decisions (fix here in Loop 2) from weak underlying faction rules or impossible mission chapters (escalate to Loop 4 `game-rules.md` with replay evidence).
3) Ship gates (all required before marking a PR Ready):
   - Untouched held-out verification passing the statistical bar in Section 2, with no significant whole-table faction regression and `0` panics.
   - Unified 3-part human-play gate (`tools/sim/human_bench.py`) on the exact pushed code head: run `python3 tools/sim/human_bench.py run --mode all --out <dir> --base-bin <base-sim> --cand-bin <candidate-sim> --base-replay-bin <base-hill-suite> --cand-replay-bin <candidate-hill-suite>` (building `legatum-sim` and `--example hill_suite` in `--release`, or splitting `--mode proxy`, `--mode checkpoints`, and `--mode replay` with `--out <dir>` if needed to stay under command timeouts); all three parts must print `Gate: PASS`.
   - Performance guardrail: AI simulation turn time stays within Loop 6's budget (no turn-time regression on matched settings).
   - Strict #1160 net-zero `crates/ai/` line budget: both production lines (excluding tests) and total `git diff --numstat origin/master -- crates/ai` must be `<= 0` by compacting or retiring genuinely dead code without deleting tests of live behavior or colliding across tracks. Verify every `BUILTIN_NORMAL_FACTION_DECISIONS` entry actually overrides `DecisionParams::default()` or `BUILTIN_FACTION_DECISIONS`.
   - Engine, test, and tape hygiene: zero `crates/core` edits; `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p legatum-ai --lib`, `cargo test --release -p legatum-sim --test determinism`, and `python3 tools/gates/check.py --checks-only --base origin/master HEAD` must pass. Post the table from `python3 tools/sim/compare_games.py --base origin/master` on the PR: the Easy games must show no difference, and a changed Normal game needs concrete evidence of the cause.
   - Docs and review: post the full benchmark table and run links on the PR, record results and failed attempts in `docs/learnings/YYYY-MM/...` and a new file `docs/status/ai-landings/YYYY-MM/DD-<slug>.md` (label non-significant `p > 0.05` lifts as "observed"; ensure prose matches exact code behavior). Get the commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request) by a different model family, then open the PR from it, post canonical upfront specialist verdicts required by `check.py`, label it `needs-review`, `author:<family>`, and `lane:ai`, and release `claimed:<family>` on the tracking issue.
4) Follow through to `MERGED` and clean up:
   - Fix review findings or merge conflicts immediately and re-dispatch review until `MERGED` on `master`, then remove scratch files, build output, and merged worktrees.

4. Stop and pause rules (anti-token-burn)
- Drop any candidate whose effect size would require more than **8,000 paired games** to prove.
- Close a hypothesis after **3 failed candidates** and log the dead end in `docs/learnings/YYYY-MM/`.
- Move off a faction after **24 hours of active effort** without a confirmed gain; switch to the next lowest-win-rate faction or escalate a structural rules gap to Loop 4 (`game-rules.md`).
- **When progress stops:** after **5 consecutive non-winning candidates** across tracks or **7 days without a confirmed gain** on `master`, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`). Pause the loop only when those fail too. Resume only after a Loop 4 rules batch, a new `held_out` human win or Loop 1 AI ticket, or an explicit maintainer request.

5. Cadence and plain-English updates
- Watch GitHub Actions runs with `gh run watch <RUN_ID> -i 60 --exit-status` (never shell `sleep`).
- Always run local `cargo test` with `--release`.
- Keep chat updates short and in plain English: which factions are being tested, how win rates and VP share moved, and what is next (put raw SHAs, run IDs, and shard flags in PR descriptions and `docs/learnings/`).
```

## Runner notes

### gemini (Antigravity)
- Long-lived interactive or T3 thread; use `gh run watch <ID> -i 60 --exit-status` with `NotificationTimeoutSeconds: 360` or `schedule` timers rather than polling loops.

### claude / chatgpt
- Follow the exact same benchmark, ship-gate, auto-pause, and plain-English reporting rules above, using `author:claude` or `author:chatgpt` and never merging own-family PRs.

## Health and stopping

- **Healthy:** While enabled, active non-overlapping AI tracks progress through diagnosis, paired 6-player random screens, untouched held-out verification, and peer review, with a fresh census after merges and no plateau churning.
- **Stop:** Pause automatically when the five new directions tried after a plateau have failed too, or immediately when the maintainer tells the thread or scheduler to pause or stop.
