# Playtest setup (Loop 1 browser and build mechanics)

Mechanics for running Loop 1 desktop playtests ([playtest.md](playtest.md)); other families use the parts their runner notes point to. The loop's prompt covers judgment; this page covers how to build, play, save, and block uploads safely. Never use the maintainer's Mac or their browser for playtests: browser control there competes with them for the screen.

## Files (private storage, not this repository)

Claude stores these files in its private run directory under `/mnt/project-files/playtest/runs/` (other families use their runner notes' private directory):

| File | What |
| --- | --- |
| `checkpoint.md` | The campaign checkpoint the next session resumes from; newest entry on top. |
| `backlog.md` | Findings ranked below the top three, with their evidence, for a later session to promote. |
| `verdicts.md` | One row per reviewed issue: issue, category (ai, ui, art, text, rules, perf, crash), verdict (accepted, narrowed, rejected), date. |
| `saves/<campaign>/` | Exported saves and game histories, named `<faction>-t<turn>-<build>.legatum.json`. |
| `shots/<issue or date>/` | Screenshots used as evidence (`1000×600` and `1440×900`). |

`/mnt/project-files` is a network mount: write a file, then read it back about ten seconds later before relying on it.

## Concurrent runs

Each invocation creates its own directory with an exclusive create (for example `mktemp -d "$runs_dir/run-XXXXXXXXXX"`). Keep exported saves, evidence, and checkpoints inside it. Use a fresh temporary browser profile for each run and remove it after the browser closes. Concurrent builds use separate worktrees, separate `CARGO_TARGET_DIR`s, and available loopback ports (`--port 0`). A browser left open by a stopped agent cannot block a new run.

Resume from the most recent verified save for the intended runner and campaign. Record the parent save and campaign in the new checkpoint. Publish an updated checkpoint only after verifying its save. Honor runner-wide pause requests across all run directories and search the shared GitHub tracker before filing.

## Builds

Rotate between a fresh build of `origin/master` (default) and production.

**Master (default).** Build the exact fetched commit in its own worktree, with uploads off:

```sh
set -e
scratch=$(mktemp -d /tmp/pt-XXXXXXXXXX)
git fetch origin master
git worktree add --detach "$scratch/master" origin/master
cd "$scratch/master"
unset LEGATUM_GAMES_URL VITE_LEGATUM_GAMES_URL
cargo install wasm-pack --version 0.15.0 --locked   # once per container if missing
LEGATUM_WASM_NO_OPT=1 CARGO_TARGET_DIR="$scratch/target" scripts/build-wasm.sh
LEGATUM_RELAY_URL=none scripts/build-web.sh --skip-wasm
cd app
npx vite preview --host 127.0.0.1 --port 0
```

Use the local URL printed by this preview. Stop it after the session, delete `$scratch/target` and temporary scratch files, and remove the clean worktree with plain `git worktree remove "$scratch/master"` from the original checkout. Keep verified saves outside the scratch directory.

Leave `LEGATUM_GAMES_URL` and `VITE_LEGATUM_GAMES_URL` unset so local builds upload nothing. Use `LEGATUM_RELAY_URL=none` for solo play. Record the commit (`git rev-parse --short HEAD`) and the rules version in the checkpoint. If `RULES_VERSION` moves and an old save no longer loads, start a fresh campaign on current `origin/master` (or rebuild the old commit only to finish a specific reproduction).

**Production (`https://playlegatum.com/`).** A runner's network proxy may reach `archive.playlegatum.com` or `games.playlegatum.com`, so an unblocked production game would upload as if a real player had played it. Before creating or loading any game on production:

1. Use a fresh browser profile and route both `https://archive.playlegatum.com/**` and `https://games.playlegatum.com/**` to abort (`context.route(...)`). A route lives only while the script that set it is attached, so every step script must set it again before touching the page.
2. Verify both blocks from the page: `fetch('https://archive.playlegatum.com/v1/games/x', {method: 'HEAD'})` and `fetch('https://games.playlegatum.com/v1/games/x', {method: 'HEAD'})` must both fail (`Failed to fetch`). Log every request to those hosts for the whole session.
3. If either step fails, inspect production read-only (title screen, menus, Guide) and play on a local build instead.

Record the web commit shown on the title screen. Do not rely on `?playtest=astra` alone without verified upload blocking (see #1430 and [game-archive.md](../../game-archive.md#automated-browser-playtests)).

## Browser recipe (desktop-first)

Keep one headless Chromium browser alive for the session and drive it step by step like a player. On Linux hosts with hardware GPU access (`/dev/dri/renderD128`), pass `--use-gl=angle --use-angle=vulkan --enable-features=Vulkan --enable-unsafe-webgpu --ignore-gpu-blocklist --disable-software-rasterizer` so WebGL2/WebGPU 3D boards render on real hardware (never force SwiftShader or Mesa `llvmpipe`).

```sh
profile=$(mktemp -d /tmp/pt-profile-XXXXXXXXXX) || exit 1
/opt/pw-browsers/chromium --headless=new --no-sandbox --remote-debugging-port=0 --user-data-dir="$profile" about:blank &
```

Use the full WebSocket URL printed after `DevTools listening on` as `PT_CDP_URL`. Each step attaches with `chromium.connectOverCDP(process.env.PT_CDP_URL)`, takes one player action on the rendered screen, waits for the screen to settle, and saves a screenshot that you inspect visually before deciding the next move.

- **Desktop viewports (default):** `1000×600` (compact laptop) and `1440×900` (standard desktop), plus wide desktop when checking panel spacing. Evidence screenshots for desktop UI/art findings include both `1000×600` and `1440×900`.
- **Phone viewports (only when a mobile session is explicitly requested):** run a dedicated Playwright `devices['iPhone 13']` (`390×844`) and `devices['iPhone SE']` (`375×667`) context with touch input only (`page.touchscreen.tap` / CDP touch events, never `page.mouse`) and verify the upload block on every context.
- Known cloud noise: requests to `cinematics.playlegatum.com` may fail in restricted containers; that is not a finding.

## Saves

- Save with the game menu's **Save to file…** at least every 15 turns, at the first city capture in a rush session, and before closing the browser. Load with **Load from file…**. The menu's **Advanced → Export game history** writes the full history for replay.
- Move downloaded saves to `saves/<campaign>/`, then reload once to verify the save opens at the same turn.
- A rush session where the AI clearly failed to respond: attach the save path and history to the AI issue, and propose the position as a candidate defence checkpoint for `tools/sim/fixtures/human-checkpoints.json` ([human-bench README](../../sim-results/human-bench/README.md)). Agent games never enter `tools/sim/fixtures/human-games/`.

## Verdicts

After each session, read new comments on issues this loop filed (whose body ends `"Filed by the <family> playtest loop."`) and add a row to `verdicts.md` for each new verdict. A category with at least five verdicts and fewer than a third accepted is switched off: write `off: <category> (<date>, n accepted of m)` at the top of `verdicts.md`. The maintainer turns a category back on by deleting that line.
