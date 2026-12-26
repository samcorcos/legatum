# Playtest setup (Claude cloud container)

Mechanics for the Claude runner of the [playtest loop](playtest.md); other families use the parts their runner notes point to. The loop's prompt covers judgment; this page covers how to build, play, save and coordinate. The Claude runner works only in the Claude cloud container. Never use the maintainer's Mac or their browser for playtests: browser control there competes with them for the screen, and the Mac's agent lanes stay browser-free.

## Files (private project storage, not this repository)

Claude stores these files in its private run directory under `/mnt/project-files/playtest/runs/`. Existing files directly under `/mnt/project-files/playtest/` remain available as resume inputs.

| File | What |
| --- | --- |
| `checkpoint.md` | The campaign checkpoint the next session resumes from; newest entry on top. |
| `backlog.md` | Findings ranked below the top three, with their evidence, for a later session to promote. |
| `verdicts.md` | One row per reviewed issue: issue, category (ai, ui, art, text, rules, perf, crash), verdict (accepted, narrowed, rejected), date. |
| `saves/<campaign>/` | Exported saves and game histories, named `<faction>-t<turn>-<build>.legatum.json`. |
| `shots/<issue or date>/` | Screenshots used as evidence. |

`/mnt/project-files` is a network mount: write a file, then read it back about ten seconds later before relying on it.

## Concurrent runs

Each invocation creates its own directory with an exclusive create, for example `mktemp -d "$runs_dir/run-XXXXXXXXXX"` after creating the runner’s base directory. Keep exported saves, evidence and checkpoints inside it. Use a fresh temporary browser profile for each run and remove it after the browser closes. Concurrent builds use separate worktrees and available loopback ports. A browser left open by a stopped agent cannot block a new run.

Resume from the most recent verified save for the intended runner and campaign. Read earlier checkpoints, verdicts and backlog as inputs. Record the parent save and campaign in the new checkpoint. If two sessions resume the same position, choose another campaign or keep the two continuations separately identified. Publish an updated checkpoint in the current run directory only after verifying its save. An incomplete run leaves previous verified saves usable. To hand off across machines, transfer the verified save and checkpoint together. Honour runner-wide pause requests across all its run directories. Search the shared GitHub tracker before filing.

## Builds

Rotate between a fresh build of `origin/master` and production.

**Master (default).** Build the exact fetched commit in its own worktree, with uploads off:

```sh
set -e
scratch=$(mktemp -d /tmp/pt-XXXXXXXXXX)
git fetch origin master
git worktree add --detach "$scratch/master" origin/master
cd "$scratch/master"
unset LEGATUM_GAMES_URL VITE_LEGATUM_GAMES_URL
cargo install wasm-pack --version 0.15.0 --locked   # once per container, about 3 minutes
LEGATUM_WASM_NO_OPT=1 CARGO_TARGET_DIR="$scratch/target" scripts/build-wasm.sh
LEGATUM_RELAY_URL=none scripts/build-web.sh --skip-wasm
cd app
npx vite preview --host 127.0.0.1 --port 0
```

Use the local URL printed by this preview. Stop it after the session and remove the clean worktree with `git worktree remove "$scratch/master"` from the original checkout. Keep the verified save outside the scratch directory.

Leave `LEGATUM_GAMES_URL` and `VITE_LEGATUM_GAMES_URL` unset: a build without them uploads nothing. Use `LEGATUM_RELAY_URL=none` for solo play. Record the commit (`git rev-parse --short HEAD`) and the rules version in the checkpoint. If the rules version moves and an old save no longer loads, keep that campaign on its old build (rebuild that commit) and use current master separately for checks of shipped changes.

**Production.** `https://playlegatum.com/`. This container's network proxy may reach `archive.playlegatum.com` or `games.playlegatum.com`, so an unblocked production game from here would upload as if a real player had played it. Before creating or loading any game on production:

1. Use a fresh browser profile and route both `https://archive.playlegatum.com/**` and `https://games.playlegatum.com/**` to abort (`context.route(...)`). A route lives only while the script that set it is attached, so with the step-by-step recipe below every step script sets it again before it touches the page.
2. Verify both blocks: from the page, `fetch('https://archive.playlegatum.com/v1/games/x', {method: 'HEAD'})` and `fetch('https://games.playlegatum.com/v1/games/x', {method: 'HEAD'})` must both fail ("Failed to fetch"). Log every request to those hosts for the whole session.
3. If either step fails, look at production read-only (title screen, menus, the Guide) and play on a local build instead.

Record the web commit shown on the title screen. `?playtest=astra` marks a game as an agent playtest, but do not rely on it until persistence through save, reload and upload and the exclusion from human-player statistics have both been verified on the deployed build (see issue #1430 and [game-archive.md](../../game-archive.md#automated-browser-playtests)).

## Browser recipe

Chromium and Playwright are pre-installed in the container (`require('playwright')` works from any directory). Keep one browser alive for the whole session and drive it step by step, the way a player would:

```sh
profile=$(mktemp -d /tmp/pt-profile-XXXXXXXXXX) || exit 1
/opt/pw-browsers/chromium --headless=new --no-sandbox --remote-debugging-port=0 --user-data-dir="$profile" about:blank &
```

Use the full WebSocket URL printed by this browser after `DevTools listening on` as `PT_CDP_URL` in this session’s environment. Each step is a short Node script that attaches with `chromium.connectOverCDP(process.env.PT_CDP_URL)`, takes the open page, does one player action (click a visible button by its text or role, press a key, drag the map), waits for the screen to settle, and saves a screenshot that you then look at. Choose the next action from that screenshot, not from the page's code.

Viewports: 1000x600 and 1440x900 for desktop, 390x844 with touch for iPhone (Playwright's iPhone device profile). Evidence screenshots for UI and art findings use all three; screenshots only you look at can use device scale 1.

Phone sessions need a different setup, because a viewport or touch setting made through CDP lasts only while the script that made it stays attached, and the headless window will not shrink below 500 px wide. Run one long-lived Node process instead: `chromium.launch()`, a context from `devices['iPhone 13']` (390 px wide, touch), and a small HTTP endpoint bound to `127.0.0.1` only that runs one player action per request and saves a screenshot. On that context, install the upload block from "Production" above (route both `https://archive.playlegatum.com/**` and `https://games.playlegatum.com/**` to abort) and verify it with the same failing fetches before creating or loading any game, even on a local build. Stop the process (endpoint and browser together) when the session ends. Then:

- Act only with touch: `page.touchscreen.tap(x, y)`, and pan or scroll a sheet with CDP `Input.dispatchTouchEvent` (`touchStart`, a few `touchMove`, `touchEnd`). Never use `page.mouse` in a phone session: it leaves a mouse hover behind, and the map then draws desktop tile tooltips over everything, which looks like a bug but is not.
- Buttons styled in capitals often have a mixed-case accessible name: find them with `getByRole('button', { name: /…/i })`, not exact text.
- For desktop evidence from the same game, open a second context at 1000x600 or 1440x900 in that process and load the exported save on the local build with uploads off. Routes do not carry over between contexts, so set and verify the upload block on the new context first.
- Small-phone check: a second context from `devices['iPhone SE']` (375x667) in the same process, with the upload block set and verified again.
- Timings for the rubric's budgets: measure in the page with `performance.now()` around the action (tap End turn, then wait for the next turn's number in the top bar and the map's next frame), and record median and worst. Note the build type (no-opt local build or production); a no-opt build is slower, so compare only like with like.

Known cloud noise: requests to `cinematics.playlegatum.com` fail here (blocked host), so cinematics do not play. That is not a finding.

## Saves

- Save with the game menu's **Save to file…** at least every 15 turns, at the first city capture in a rush session, and before closing the browser. Load with **Load from file…**. The menu's **Advanced → Export game history** writes the full history for replay.
- Downloads land through Playwright's download event; move them to `saves/<campaign>/`, then reload the save once to verify it opens at the same turn.
- A rush session where the AI clearly failed to respond: attach the save path and history to the AI issue, and propose the position as a candidate defence checkpoint for the recorded-game gate (`tools/sim/fixtures/human-checkpoints.json`, [human-bench README](../../sim-results/human-bench/README.md)). Agent games are not human games: they never enter `tools/sim/fixtures/human-games/`.

## Verdicts

After each session, read the new comments on issues labelled `author:claude` that this loop filed (their body ends "Filed by the claude playtest loop."), and add a row to `verdicts.md` for each new verdict. A category with at least five verdicts and fewer than a third accepted is switched off: write `off: <category> (<date>, n accepted of m)` at the top of `verdicts.md`. The maintainer turns a category back on by deleting that line.
