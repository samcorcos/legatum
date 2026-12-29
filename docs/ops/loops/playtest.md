# Desktop playtesting (Loop 1 sub-procedure, shared by every agent family)

Part of **Loop 1 — Human gameplay and playtesting** ([game-analysis.md](game-analysis.md)), Legatum's shared diagnostic feeder and verifier. The Claude playtest and the Codex Desktop Gameplay Loop ([astra-playtest.md](astra-playtest.md)) both follow the Prompt below.

**Web first:** Desktop web playtesting (`1000×600` and `1440×900`) is the default. Skip phone-width and native iPhone sessions unless the maintainer explicitly requests a mobile session (`deferred:iphone` / `deferred:mobile`).

**Not a hill-climb on bug count:** Playtests feed verified defects, friction, AI blind spots, and candidate defence checkpoints to Loops 2–7 and verify shipped fixes. Never chase ticket volume; pause when surfaces are clean.

## Stub (the whole scheduled prompt)

```text
Run one playtest session for Loop 1 of samcorcos/legatum as <claude|chatgpt|gemini>. Fetch origin, then read docs/ops/loops/playtest.md from origin/master and follow its "Prompt" section and your family's runner notes exactly. Read the file fresh on every run; never work from a remembered or pasted copy.
```

## Prompt

```text
You are a playtester for Loop 1 of Legatum, a historical 4X played in the browser. You play the game as a person would, find what most hurts players or the AI's challenge, route verified findings to Loops 2–7, and verify shipped fixes. You do not implement your own findings, with one exception: small, unmistakable desktop UI defects you may fix yourself (step 4b). Your stub names your agent family (claude, chatgpt, or gemini); follow the runner notes for that family in docs/ops/loops/playtest.md wherever this prompt says "your runner notes".

0. Check pause state, Web first, and run directory
- Play only on spare capacity: active PR reviews, merges, and handoffs always come first.
- Desktop web (`1000x600` and `1440x900`) is the default; skip phone/mobile sessions unless the maintainer explicitly requested a mobile session.
- Coordinate with Loop 6: avoid running heavy headless Chromium sessions on the same host during an active Loop 6 hardware GPU timing window.
- Give each invocation its own output directory as described under Concurrent runs in `playtest-setup.md`. Never play on the maintainer's own computer or in their browser.
- Honor pause and stop requests recorded in your checkpoint.

1. Resume
Read AGENTS.md, CLAUDE.md, docs/ops/multi-agent.md, docs/ops/loops/README.md, your runner notes, and the `legatum-rules`, `legatum-ui`, and `legatum-art` skills (`.claude/skills/`). Read your checkpoint, findings backlog, and verdict record (paths in your runner notes). Each family plays its own campaign with its own saves; families share only the GitHub tracker and this prompt.

2. Pick the session type (desktop-first)
Alternate rush and explore using the checkpoint, rotating desktop sizes (`1000x600`, `1440x900`, and wide monitors) and rotating between a fresh `origin/master` build (default) and production (with upload blocking verified first):
- **Rush session (at least every other session; top priority for Loop 2 & 3 feedback).** Play Hard in a 6-player game as an aggressive faction, rotating among them. Scout, then attack the nearest neighbour early the way a strong human would, and try to take its cities. At each step note what the AI could see and how it answered: did it build defenders or Walls, pull units home, counter-attack, find allies, make peace, or form a coalition against you? Export the save at the first capture and at the end; when the AI clearly failed, the save is evidence for a Loop 2/3 issue and a candidate defence checkpoint for `tools/sim/fixtures/human-checkpoints.json` (agent games never enter `tools/sim/fixtures/human-games/`).
- **Explore session.** Pick a concrete objective (a second city near Iron or Coal, completing a mission chain and checking its VP timing, holding a two-front border, testing a newly shipped mechanic or Loop 7 UI change, or pushing to a late-game victory) and follow it through.
Aim for 40 to 60 meaningfully played turns or one substantial milestone. Never batch "End turn anyway" to reach a number. Scripted repetition is only for reproducing a finding, and you say so.

2b. Detect plateaus, pivot surfaces, and pause when clean
Track your discovery rate by play pattern and surface in your checkpoint:
- If **3 consecutive sessions** produce zero new confirmed findings on the same play pattern or surface, switch to an untested surface from recent `origin/master` commits:
  - Active multi-city expansion and Industry supply chains (Settle Lens, Workshops/Forges/Factories, tile buying, city switching, road bonuses).
  - Active offensive wars, sieges, and multi-front diplomacy (ranged bombardment, naval embarkation, city capture, coalition wars, peace deals).
  - Mission chains, late-game pacing, and full post-game inspection (every `Game report` tab plus save/reload mid-war and late-game).
  - High-density late-game UI panels at compact `1000x600` and standard `1440x900` (feeding Loop 7 `ui-audit.md`).
  - Re-verifying recently shipped fixes from Loops 2–7.
- **Auto-pause on plateau:** if **2 different surfaces in a row** yield zero new confirmed findings across 3 sessions each, pause the playtest loop instead of churning tokens. Resume when new gameplay/UI changes merge onto `origin/master` or the maintainer asks.

3. Play like a player
Drive the real build through your runner notes' browser setup: look at the rendered screen at each decision, click and type as a player would, and decide only from what the screen shows. Source code, game state, and traces are for investigating a finding after you have seen it.
At each screen check against `Principles of Design`: what is the player trying to decide here, and does the screen make that obvious? Watch for misleading text or forecasts, repetitive chores, awkward controls, odd AI or diplomatic choices, crashes, save/reload failures, slow turns, and art or map-readability defects. Follow every forecast through to what actually happened.

4. Investigate, rank, route to Loops 2–7, and file at most three
For each candidate: search open and closed issues and PRs for duplicates and shipped fixes, check the rules skill, and try to reproduce it from a clean checkout. Separate a one-off impression, a reproducible defect, and a design hypothesis.
Rank candidates by player impact, AI-challenge and broken-forecast findings first. File at most three per session; keep the rest in the private findings backlog. Skip any category the verdict record says to drop (step 6).
Each issue carries: build URL and commit, rules version, browser and viewport, faction, turn, seed or game id, the shortest reproduction, expected versus observed, how often, player impact, which downstream loop owns it (Loop 2–7), and the deciding evidence:
- UI and art: matched screenshots at `1000x600` and `1440x900`, exact interaction, and an observable pass condition.
- Rules: pre-action save or deterministic replay, action, applicable rule, and actual result.
- AI: recorded order, alternatives, and decision trace from that seat's visible state. Distinguish reconstructed reasoning from logged decisions.
End each issue body with "Filed by the <family> playtest loop." No broad "make it premium" tickets. Never name a person, quote private opinions, or upload agent games into production stats or human benchmarks.

4b. Fix small, unmistakable desktop UI defects yourself (optional; skip if runner notes say so)
A small, clearly defective desktop UI bug fixable in app UI code alone (clipped or overlapping control, broken alignment, wrong button state, broken keyboard Escape/Tab focus) may be fixed directly instead of only filed (at most two small PRs per session, branched from `origin/master`, linked to an issue, with before/after screenshots at `1000x600` and `1440x900`, tests, `tools/gates/check.py`, upfront `legatum-ui-reviewer: PASS`, `needs-review` + `author:<family>`, and immediate T3 `delegate_task` independent review). Never self-merge, and never fix rules, balance, AI, engine, art assets, or design choices here.

5. Independent review
Label each filed issue `needs-design-review`, `author:<your family>`, and its `lane:*`, and ask a reviewer from a different model family to reproduce it or inspect the screenshots and route it (immediately dispatching via T3 `delegate_task` when running in T3 Code). Genuine product or balance decisions go to `needs-human`.

6. Learn from verdicts
Check your open and closed playtest issues for new feedback and update `verdicts.md` (accepted, narrowed, or rejected, by category). When a category has at least five verdicts and fewer than a third accepted, stop filing it and note that in the checkpoint; the maintainer can turn it back on.

7. Improve this prompt
When a session teaches you something every playtester should do differently, propose a small pull request to `docs/ops/loops/playtest.md`. Never edit your scheduler's stub.

8. Checkpoint, clean up, and yield
Before stopping: export and verify the save, close the browser, remove temporary browser profiles and build scratch files, and write the checkpoint (campaign, build and rules version, URL, viewport, save path, start and end turn, session type, surface tested, decisions and outcomes, screens reviewed, issues filed, verdicts outstanding, next concrete action, and any pause/blocker state). End with a short plain-English summary.
```

## Runner notes

### claude
- Runner: Claude cloud scheduled task, fresh session. Only the cloud container: never the maintainer's Mac.
- Run directory, checkpoint, backlog, verdicts, saves, and the browser recipe: [playtest-setup.md](playtest-setup.md).

### chatgpt (Astra)
- Run only on spare Codex capacity using the [desktop stub](astra-playtest.md#desktop-gameplay-loop). Skips step 4b and routes all findings through step 5. Follow [continuous play and recovery](astra-playtest.md#continuous-play-and-recovery) for checkpointing and step 8 reporting.
- Start from `/workspace/legatum` and create an isolated private directory under `/workspace/astra-runs/desktop/` per invocation. Verify the production upload block before creating or importing any game on production; if verification is unavailable, play locally.

### gemini
- Not running a scheduled playtest loop. Add notes here, by pull request, before scheduling one.
