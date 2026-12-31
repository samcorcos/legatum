# Workflow: test gates, public-repo rules, and retired cloud-box notes

Player text in briefs, the AI-impact gate, open-source rules, release note checks, and historical notes on the retired AWS cloud build box and verify profiles.

> **Retired (2026-12-25, #3161):** The AWS cloud build box, AWS spot batches, `verify-branch.sh`, Mac Docker WebKit container, and `tools/{cloud,astra,ops}` were retired (`docs/design/decisions/2026-12/26-retire-aws-mac-tooling.md`). CI and verification now run on GitHub Actions (`.github/workflows/ci.yml`) and `tools/ci/local-ci.sh`, paired benchmarks run on `.github/workflows/ai-bench.yml`, and only jobs that need a GPU run on prepaid Google Colab.

## Standing rules from this era

- **No wait without a deadline (user, 2026-11-08: "ensure that does not happen again", after a remote job hung six hours overnight and stalled the landing queue):** any remote job or background wait loop must carry a hard deadline and report when it hits it instead of waiting indefinitely.
- **Player-facing text in briefs (user, 2026-10-17):** any agent brief whose task writes or changes text a player reads must include this line: "Follow the plain-language guide in `.claude/skills/legatum-ui/SKILL.md` (Game text: plain language, with its glossary), and `npx vitest run src/ui/textArtifacts.test.tsx src/ui/copySource.test.ts` must pass." Agents had been translating code into rule text ("per complete pair" for `pop / 2`).
- **AI-impact gate (lead, 2026-10-11, after A2 halved the AI's win rate):** any branch that changes units, buildings, techs, factions or rules ships with AI support (the AI values and uses the new content, informed by combat sims) and runs the AI quality gate (`tools/sim/human_bench.py` and paired `ai-bench.yml` census) before landing. A significant drop blocks landing unless an AI fix lands with it.
- **Open source rules (user, 2026-10-11 & 2026-11-21):** the repo is public on GitHub. Keep it professional:
  - commit only what belongs, and gitignore the rest;
  - delete dead code;
  - keep README, ARCHITECTURE and the docs current;
  - add no secrets or personal details to repo files.
  - **What stays public and what never goes in (user, 2026-11-21):** keep the design reasoning, learnings, plans and the AI workflow public so people can learn from them ("don't scrub too much"). Leave out only personal details (people are named by role: the designer, the co-op partner, the second player), account and machine identifiers (account ids, profile and user names, addresses, device models), and budget or spending notes (bills, caps, subscription usage). Record the lesson without the number.
  - **A scrub list never contains what it scrubs (2026-11-21):** tracked files hold only generic patterns (`tools/release/scrub-patterns.txt`); the specific values to hide live in the git-ignored `.private/scrub-patterns.txt` (shape in `.private.example/scrub-patterns.txt`). Never write such a value in a test, a comment, a commit message or a learnings entry, even obfuscated or in part. `tools/release/test-scrub.sh` (also in CI) fails when the tracked tree matches a pattern.
- **Check release notes against the tag (2026-10-11):** before telling the user what's in a build, verify each feature branch is an ancestor of the release tag (`git merge-base --is-ancestor <branch> playtest-N`).
- **The tour is split by domain:** `app/e2e/tour/{title-lobby,turn-one,diplomacy-war,combat,research-unlocks,victory-race,factions,yam-relay,post-game,first-run-advisor}.spec.ts` share `helpers.ts`. Run one with `npx playwright test e2e/tour/combat`. Shots land in `test-results/screen-tour/<size>/<domain>/`; `LEGATUM_TOUR_OUT` moves them. A new screen joins the domain it belongs to.
- **Artifact steps never hit a build cache across worktrees:** `app-wasm` and `app-build` produce files in the worktree, so a stale package must never be reused. `scripts/build-wasm.sh` has its own exact-input cache keyed to the crates WASM actually compiles.
- **Nextest ordering (`.config/nextest.toml`):** long Rust tests (`twenty_standard_games_have_no_panics_and_at_most_two_stalls`, etc.) are prioritized to start first so the test step wall time is bounded by the longest test, not serialized at the end.

## Historical note: retired AWS cloud build box & test gate profiles (2026-10-10 to 2026-12-25)
During the Mac-era workflow, heavy Rust/WASM/Playwright gates and sim builds ran on an on-demand AWS Graviton build box (`docs/ops/cloud-box.md`) and three verify profiles (`fast`, `extended`, `release`; timings in `docs/ops/test-gate-timings.md`). Those scripts and the AWS cloud box have been retired in favor of GitHub Actions (`.github/workflows/ci.yml` and `.github/workflows/ai-bench.yml`) and `tools/ci/local-ci.sh`.
