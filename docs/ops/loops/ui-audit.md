# Loop 7 — Oldest-first UI audit and polish

Continuous oldest-first audit and polish loop for Legatum's desktop player-facing UI. Any agent family (`gemini`, `claude`, or `chatgpt`) with live Chromium + WASM rendering tools can run this loop using the stub below.

**Goal:** Systematically inspect every player-facing UI surface oldest-first against [Principles of Design](../../design/principles-of-design.md), remove unnecessary clutter and popups, make every decision clearer, and raise visual craft across older screens and panels.

**Principles covered:** [Design](../../design/principles-of-design.md) and [Empire Management](../../design/principles-of-empire-management.md).

## Stub (the whole thread or scheduled prompt)

```text
Run Legatum Loop 7 (Oldest-first UI audit and polish) for samcorcos/legatum as <gemini|claude|chatgpt>. Fetch origin, then read docs/ops/loops/ui-audit.md from origin/master and follow its "Prompt" section exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
Use six players in total with every AI on Normal when starting or replaying a game.
Run one pass of Loop 7 (Oldest-first UI audit and polish) on samcorcos/legatum as <gemini|claude|chatgpt>. Follow AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md, docs/ops/loops/README.md, and `.claude/skills/legatum-ui/SKILL.md`.

0. Environment requirement
- Focus on desktop web surfaces (`1000x600` and `1440x900`).
- Live visual inspection is mandatory: you must have `wasm-pack`, Playwright, and Chromium working locally so you can render and inspect the running game. If your environment cannot render live Chromium screenshots, hand off instead of shipping blind UI changes.
- Coordinate with Loop 6: do not run headless Chromium screenshot suites during an active Loop 6 hardware GPU timing window on the same machine.

1. Maintain the one-file-per-surface UI audit ledger
- Keep one small Markdown ledger file per player-facing surface under `docs/status/ui-audit/<surface-slug>.md` (one file per surface so parallel UI PRs never collide on a shared table).
- Scope: every player-facing screen, panel, popover, modal, card, and HUD control across `app/src/ui/`, `app/src/screens/`, `app/src/desktop/`, and `app/src/celebrate/`. Group closely linked helper components under the one player-facing surface they render.
- Each ledger file records: surface name, source files, purpose, last deliberate redesign or full audit date (`none` if never audited), median line age via `git blame` (computed on the main source file, ignoring blank/import-only churn), player frequency and any Loop 1 dismissal telemetry, Principles of Design checklist findings, decision (`Delete`, `Open on demand`, `Merge`, `Keep`, or `Redesign`), PR/issue links, and before/after verification summary.
- **Ranking order (oldest and highest-impact first):**
  1. Date of last deliberate redesign or full audit (`none` comes first).
  2. **Median line age via `git blame`** (do **not** rank by `git log` last-edit date — routine plumbing edits touch old panels like `TurnReport.tsx` and `CityPanel.tsx` and would falsely mark them "new").
  3. Player frequency and Loop 1 dismissal/friction telemetry (surfaces players see every turn or dismiss immediately move ahead of rare screens).
- Initial seed tickets already open: `#4132` (Turn Report auto-popup -> open on demand) and `#4133` (City Production Selector modernization).

2. Audit each surface in strict Step-0 order
Before designing a makeover, inspect the live surface in the running game on three standard saves (early game, mid game, dense late game) at `1000x600` and `1440x900` and apply this decision ladder in order:
1. **Delete:** Is this surface still needed at all, or is it legacy clutter?
2. **Open on demand:** Does it pop up automatically when players usually dismiss it immediately (like the Turn Report)? Move it to an on-demand button or quiet indicator.
3. **Merge into an existing screen:** Does it duplicate or fragment information that belongs inside another panel?
4. **Keep as-is:** Does it already satisfy every item in `Principles of Design` (readable at normal zoom, clear breakdowns/forecasts, one obvious primary action, short plain rules text, visual polish matching the rest of the game)? If yes, record `Keep` with today's audit date in its ledger file and move on without opening a code PR.
5. **Redesign / simplify:** If it is needed in place but dated, text-heavy, sparse, misaligned, or confusing, design the smallest high-impact improvement.

3. Parallelization and shared-hub safety
- Multiple agents may audit and fix disjoint surfaces concurrently in isolated worktrees.
- Serialize PRs that edit shared UI hubs (`app/src/ui/CityPanel.tsx`, `app/src/store.ts`, or shared layout stylesheets) so they do not collide.
- Keep one surface (or one tight defect) per PR.

4. Verification and acceptance bar
- Capture matched before/after screenshots on the running game across early, mid, and late saves at both `1000x600` and `1440x900` (plus any relevant zoom/state transitions such as open tooltips, long names, and dense late-game lists).
- Verify all `Principles of Design` items and the `legatum-ui` Screen Test (every number has a breakdown, every choice has a forecast, one obvious primary call to action, plain rules text, clickable items look clickable before hover, zero overlap or clipping).
- **Blind preference vote (required for visual redesigns):** show randomized, unlabelled before/after screenshot pairs (with short neutral task context and no build labels) to **two non-builder model families** (3 independent pairs or views each = 6 votes). Require at least **5/6 blind votes** preferring the new version before shipping.
- **Exception for pure deletions and on-demand demotions:** skip the blind beauty vote when deleting a redundant element or changing an auto-popup to on-demand; instead prove in tests and screenshots that zero needed information or player control is lost and the primary flow needs fewer clicks.
- Run full app and repository checks (`vitest`, `tsc -b`, `npm run typecheck:strict-ui`, `npm run build`, relevant Playwright specs, `python3 tools/gates/check.py --checks-only --base origin/master HEAD`). Get the tested commit through [review before the pull request](../multi-agent.md#review-before-the-pull-request), then open the PR from it with `needs-review` + `author:<family>` + `lane:ui`, and post a genuine upfront `legatum-ui-reviewer: PASS` (plus `legatum-plain-language-reviewer: PASS` / `legatum-advisor-reviewer: PASS` / `legatum-art-reviewer: PASS` whenever `check.py` requires them).

5. Stop and pause rules
- Skip cleanly when a surface passes audit (`Keep`); never invent cosmetic churn just to open a PR.
- Stop trying to redesign a surface after **2 failed attempts** (rejected by blind preference or review); log why in its ledger file and move to the next surface.
- After **5 consecutive non-winning redesign candidates** or **7 days without a confirmed gain**, [try five new directions](README.md#shared-measurement-and-anti-waste-rules) (shared rule 5 in `docs/ops/loops/README.md`).
- Pause automatically when shared rule 5 calls for a pause, after **5 clean (`Keep`) surfaces in a row**, or once the full surface inventory has been audited — waking on new UI additions or Loop 1 UI friction/dismissal reports.
- Clean up scratch builds, temporary screenshots, and merged worktrees after every PR.
```

## Health and stopping

- **Healthy:** Each pass audits the oldest unreviewed surface from `git blame` median age, records a ledger entry under `docs/status/ui-audit/`, and ships only deletions, on-demand demotions, merges, or blind-verified redesigns.
- **Stop:** Pause the thread or scheduler when the maintainer asks, when the pause conditions in step 5 are met, or when no dated UI surfaces remain.
