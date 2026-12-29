# Architecture

Legatum is a deterministic Rust simulation with thin hosts around it. The rules live in one crate, `crates/core`. Everything else (AI, the WASM API with the online host, the batch runner, the UI) drives that crate and never reimplements it. This document explains how the pieces fit. For build and run commands see [README.md](README.md).

## Crate graph

Dependencies are taken from each crate's `Cargo.toml`. An arrow means "depends on".

```
  hosts            app (WASM in the browser)       crates/sim   crates/analysis
                            |                           |              |
                            v                           v              v
  shared loop       crates/wasm  (Session, saves, tapes, position loading)  <- crates/archive
                         |
                         v
  brains            crates/ai    (Brain trait: PlayerView -> Orders)
                         |
                         v
  rules             crates/core  (resolve_turn, views, data; no I/O)
```

`crates/client` (player-side UI logic over a `PlayerView`) sits beside `crates/ai` under `crates/wasm`; see the notes. Every host also links `crates/core` directly for types. `crates/archive` and `crates/analysis` sit beside the session layer and read its recording format.

Direct dependencies, from the manifests:

| Crate | Depends on |
| --- | --- |
| `core` | none (workspace crates) |
| `ai` | `core` |
| `client` | `core` |
| `wasm` | `core`, `ai`, `client` |
| `archive` | `wasm` |
| `analysis` | `core`, `wasm`, `archive` |
| `sim` | `core`, `ai`, `wasm`, `archive`, `analysis` |
| `render` | `core`, `client` |
| `map-web` (wasm32 only) | `core`, `render` |
| `painted-map-web` (wasm32 only) | `core`, `render`, `client` |
| `native` | `core`, `ai`, `wasm`, `render`, `client` |
| `rl` | `core`, `ai` |

Notes:

- `crates/core` has only `serde` and `serde_json` as dependencies. Outside tests it does no file I/O, spawns no threads and never reads the clock. `lib.rs` also sets `#![deny(clippy::float_arithmetic)]`.
- `crates/wasm` is both a `cdylib` (for `wasm-pack`) and an `rlib`. The native headless crates (`sim`, `archive`, `analysis`) link it as a plain Rust library to share the `Session` game loop and the save and tape code, and turn off its default `browser` feature (`default-features = false`) so they skip `legatum-client`, `client`, and `host`; any new headless crate that depends on `crates/wasm` must do the same or Cargo feature unification brings `legatum-client` back into `legatum-sim` builds. On native targets it adds `rayon` so AI seats plan in parallel; on `wasm32` it stays single-threaded.
- `crates/native` is the engine the iPhone app runs instead of WebAssembly (issue 2280; Lockdown Mode turns WebAssembly off in the app's web view). It wraps `legatum_wasm::Game` and its free functions behind one JSON request per call (`{"m": method, "h": game handle, "a": arguments}`), exported as the C functions in `crates/native/include/legatum_engine.h`. Each game belongs to the web view that made it: a page's first call (`open`) drops games an earlier page in that web view left behind (a reload, or WebKit restarting a crashed page), and the shell releases a web view's games when it goes away. It is built as a static library by `tools/release/ios-engine.sh`. In `crates/wasm`, exported functions return `BindErr`: `JsError` on `wasm32` and `String` natively, so native callers get the engine's message (`JsError::new` panics off `wasm32`). `legatum-engine-stdio` speaks the same requests over stdin for tests. For the native game screens (`plans/native-client.md` Phase 2a) it also holds a `ClientSession` (`src/session.rs`, the `legatum_client_*` functions in the same header): one local game, kept in the engine's game table under the reserved owner `LEGATUM_CLIENT_OWNER` so `legatum_map_show` draws it, plus the player's selection, tap preview, open picker and this turn's orders, all decided by `crates/client`. Swift sends one JSON request per tap or button (`{"m": "tap", "hex": {...}}`, `confirm`, `found`, `build`, `research`, `end_turn`, ...) and draws the JSON snapshot it gets back; saves are the web's `legatum-save` envelope. While the player plans, a background thread plans the AI's turn from a copy of the state and the AI's memory (`Game::plan_source`, `PlannedTurn`), and End turn adopts those orders with the brains that planned them (`Session::adopt_planned`), so the game is the one End turn would have played; `crates/native/tests/client_turn_loop.rs` plays 40 turns through the C functions and checks the saves match byte for byte with and without it. The engine's games are thread-local (`Game` is not `Send`), so every call that touches a game comes from the one thread that made it: the web view's bridge on the main thread, the native game screens on a dedicated engine thread with its own run loop (`EngineThread.swift`, which also drives the map's display link); a serial dispatch queue is not enough. Watching an all-AI game is a separate `ObserverSession` (`src/observer.rs`, `legatum_observer_*`): no seat or orders, it owns its `Game` outside the game table and publishes a view under its own handle for the map. Signing in and synced games are in `src/cloud.rs` (`legatum_cloud_*`): it decides each request to `infra/accounts`; Swift sends it and holds the token.
- `crates/client` (`legatum-client`, `plans/native-client.md` Phase 2a) is the web's turn logic ported to Rust, as pure functions over a `PlayerView` and the seat's pending orders: move reach, route previews, tap intents, the order plan (units needing orders, the pending decisions), founding blockers, city and research pickers, the turn report's lines (`src/report/`, after `format.ts`; `app/src/report.wasm.test.ts` checks them), the `legatum-save` envelope and the timeline of a turn's fights (`combat_fx`, which `crates/render` also reads). It also holds what a tap on the map does (`map_tap`) and what the map marks for the turn (`marks`). Each module names the TypeScript it mirrors in `app/src`; the TypeScript copies stay in use until the web adopts the Rust ones, and `app/src/client.wasm.test.ts` checks the two agree on real saves. `crates/wasm` exposes it as `Game::client_call` (`crates/wasm/src/client.rs`, one JSON request per call, also in the `STATIC_METHODS` list of `app/src/platform/nativeEngine.ts` and `crates/native`) and, for live post-game reports, `Game::player_game_report`. It holds no engine session and no rendering. The native game screens use it through `crates/native`'s `ClientSession` (behind the iOS test switch "New game screens (test)", `docs/design/decisions/2026-12/21-native-2a-turn-loop.md`); on the web, the post-game report (`app/src/postgame.ts` via `postgame`) and the `?rustmap=1` map (`map_tap`, `marks`, `air`, `lens::yield_tiles`) use it.
- `crates/ai` has an optional `parallel-search` feature (rayon) used only by the simulation runner's forward search (`--search`).
- `crates/map-web` runs the 3D tabletop map in the browser (#2353; WebGPU; not on phones; `plans/map-surface.md`): it draws what the page sends of one seat's view with `legatum_render::Board` (`crates/render/src/board/`). The board is behind the Cargo feature `landscape` that only this crate turns on, so the iPhone app never contains it. A site holds it only when built with `LEGATUM_WEB_MAP=1`, as the live one is; it is the default there, and players can choose 2D in Settings.
- `crates/render` (`legatum-render`) is the map renderer for the native client (`plans/native-client.md`, issue 2298): it turns a `PlayerView` into triangles (`scene::build`) and draws them with wgpu, so one Rust map serves Metal on iPhone and, behind a dev flag for now, WebGPU or WebGL2 on the web. The land is painted as on the web: `terrain/` ports the web map's `paintChunk` (water, coast, relief, woods, rivers, towns, fog, borders) with `tiny-skia`, reading the web build's `terrain/` art with `image` (PNG, WebP), then paints the static layers the web draws over its chunks (`terrain/overlay/`: roads, improvements, wonders, resource medallions, ruins and camps, far-zoom seals from the SVG icons with `resvg`, and sea, range and region names lettered with `ab_glyph` from the `.woff` faces checked in at `app/public/terrain/fonts`), and `chunks.rs` paints the 512 px chunks on `rayon` threads and hands the ready ones to the GPU (a new view is taken into a copy of the painter on its own thread and swapped in, so the drawing thread never waits on a paint, and chunks the turn changed stay on screen until repainted); `pieces/` paints each unit, city banner and natural wonder's bonus badge once on the CPU (`tiny-skia`, as the web does) and draws it as a sprite; `gpu.rs` lays the screen's soft dark edge over the painted land. `effects/` draws the last turn's fights over the pieces, and `pieces/fx.rs` moves the pieces with them; what is where comes from `crates/client`'s `combat_fx`, and `crates/native/src/playback.rs` plays them on the map. `overlay.rs` draws the turn's marks (selection, reach, route with its turn roundels, pending orders, aircraft rings and targets, and on the web the tile pickers and the Yields overlay's icons, painted by `yields.rs`) and the dashed hex on a barbarian camp between the land and the pieces, and on the web a picker's pointed tile, its prices and confirm mark, queued purchases, and the air targets and reticles over them (`Overlay::top`), rebuilt only when the marks or the zoom change (the air rings' labels are placed each frame, clear of the banners and the page's panels); the native session publishes them, with the selection for the banners' fade, and the map reads them each frame, and new chunk paintings upload at most two a frame. Colours stay sRGB-encoded and the target is not an sRGB format, so blending matches a browser canvas; other markers are still flat shapes. Floats are allowed here and never feed back into the engine. `crates/native` links it and exports `legatum_map_*` (same header), which draw a game the native engine already holds into a `CAMetalLayer` (`legatum_map_set_art` points it at the app's `terrain/` art, which `tools/release/app-dist.sh` adds, city art included). Tests render real saves offscreen on any GPU adapter, a software one included (`mesa-vulkan-drivers` on Linux); `crates/render/tests/terrain.rs` and `tests/overlays.rs` compare the painted chunks, and `tests/marks.rs` the marks, with fixtures made from the web's own painting by `tools/render-golden/`.
- `crates/painted-map-web` runs `crates/render` in the browser (WebGPU, else WebGL2) for the web app's `?rustmap=1` dev flag, inside a worker (`app/src/rustmap/`). It gets one seat's filtered view as JSON and reads art through a function the worker supplies (`crates/render/src/files.rs`). `scripts/build-rustmap.sh` builds it on request; the ordinary builds leave it out. It also gets what the player has in hand (orders, selection, waiting tap, hovered and dragged-to tiles, Shift, Ping), draws the marks from `legatum_client::marks`, an aircraft's rings, targets and order lines from `legatum_client::air`, and the tile pickers' marks the page works out (`app/src/map/tilePickers.ts`), and answers what a tap does with `legatum_client::map_tap`; the page carries the answer out (`app/src/rustmap/input.ts`). It is also told the lens: the Settle lens's sites as the page scores them, and whether Yields is on, whose tiles it works out with `legatum_client::lens::yield_tiles`.
- The primary public release is a static web app (`app/dist`, built by `scripts/build-web.sh`, served by Cloudflare Pages). Installed apps wrap the same `app/dist` today, with every cinematic packed in so a whole game plays offline (`tools/release/app-dist.sh`): the iPhone test shell (`mobile/`, Capacitor, cut manually to TestFlight via `.github/workflows/ios-testflight.yml`) and the desktop app for Windows, macOS and Linux (`desktop/`, Electron, built and tested by `.github/workflows/desktop.yml`); see [docs/ops/releasing.md](docs/ops/releasing.md). The iPhone app also links the engine as native Rust code (`crates/native`). Installed apps may carry more native code where a platform needs it (2026-12-20, `docs/design/decisions/2026-12/20-native-apps-allowed.md`). There is no game server program.
- `crates/rl` (`legatum-rl`, `rlib` + `cdylib`, issue 2309) is an offline RL/self-play research environment that links `crates/core`, `crates/ai` and `rayon`. It encodes fog-filtered `[32, 48, 32]` spatial and `[192]` global tensors directly from `&GameState` without allocating a `PlayerView`, decodes masked multi-head actions into `legatum-core` orders, and steps `N` parallel 6-player games behind a C ABI consumed by `tools/rl/legatum_env.py`.

## The turn pipeline

State changes by exactly one function:

```
resolve_turn(&GameState, &BTreeMap<PlayerId, Vec<Order>>) -> (GameState, Vec<Event>)
```

defined in `crates/core/src/rules/mod.rs`. It clones the state, applies every player's orders together, and returns the next state and a turn report. Invalid orders are skipped and reported as `OrderFailed` events; they are never fatal. Related entry points:

| Step | Where |
| --- | --- |
| Create a game from a `GameSetup` | `new_game` in `crates/core/src/game.rs` (map from `mapgen.rs`, then each empire's founded capital, a Scout and a Spearman) |
| The order vocabulary | `Order` in `crates/core/src/orders.rs` |
| Validate a player's orders without applying them | `validate_orders` in `crates/core/src/rules/mod.rs` |
| Resolve a turn | `resolve_turn` in `crates/core/src/rules/mod.rs` |
| What a player may see | `player_view` and `public_view` in `crates/core/src/view.rs` |
| Combat previews | `forecast_attack_mode` in `crates/core/src/forecast.rs` |

Orders are simultaneous: nobody acts "first", and each unit, city or research slot receives at most one order per turn. `resolve_turn` runs these phases in order (see the body of the function; per-system detail is in `crates/core/src/rules/`):

1. Start-of-turn effects and surprise declarations of war.
2. Barbarian planning, unit orders, city orders, then one-time empire actions.
3. Ranged attacks.
4. Movement rounds with combat, repeated until nobody advances; then barbarian camp clearing.
5. City founding, elimination, healing and fortification.
6. City production and growth, gold and upkeep, research, borders, roads, visibility.
7. Scoring and victory checks, diplomacy updates at the turn boundary, barbarian end-of-turn, then `turn += 1`.

### Who produces orders

`crates/wasm/src/session.rs` defines `Session`: a `GameState` plus one `Brain` per AI seat. Every host uses the same three calls:

1. `Session::ai_orders()` builds each living AI seat's own `PlayerView` and asks that seat's brain for orders. Seats are independent, so native builds plan them in parallel and gather results by seat id.
2. The host adds human orders to the resulting `OrderMap`.
3. `Session::step(&orders)` calls `resolve_turn`, replaces the state and appends to the optional recording.

The WASM `Game` type in `crates/wasm/src/lib.rs` wraps a `Session` for JavaScript. Its `end_turn_json` validates that the submitted orders belong to human seats, adds AI orders (those `Game::plan_ahead` already planned, one seat per call while the player plans in the local web game, and a plan of the rest; the orders and the resulting state are the same however many were planned ahead), resolves the turn, and returns the events each human seat is allowed to see (`crates/core/src/event_visibility.rs` filters the report per viewer) along with the new state hash.

## Determinism

The same setup and orders must yield the same state on every platform, native and WASM. The rules that make this true:

- **Integer maths only.** `crates/core` denies float arithmetic at compile time. Percentages, rates and ratios are integers with explicit rounding.
- **Seeded RNG streams, one per purpose.** `crates/core/src/rng.rs` implements SplitMix64 and `Rng::derive(seed, &[turn, purpose, entity ids...])`. Each draw is a function of the game seed, the turn, a purpose constant (`MAPGEN`, `RUINS`, `AI`, `CITY_CAPTURE`, `BARBARIANS`, `OBJECTIVES` and others) and the entities involved, so the result never depends on the order in which systems call it. AI seats get their own seed from `brain_seed` in `session.rs`.
- **No iteration-order dependence.** State uses ordered collections (`BTreeMap`, `BTreeSet`, and the flat `FlatMap` and `KindSet`) and sorted vectors. Ties break on ids or hex order, never on hash order.
- **A canonical hash.** `GameState::hash` (`crates/core/src/state.rs`) is FNV-1a 64 over the state's JSON serialization. 64-bit seeds and hashes cross the JavaScript boundary as decimal strings (`crates/wasm/src/json.rs`).
- **Hidden information stays hidden.** Clients and the brains of Easy, Normal and Hard seats receive a `PlayerView`, not the state. AI difficulty changes decisions, not resources or rules. Two research tools read the true state and are listed under [AI layers](#ai-layers).

How the rules are enforced by tests:

- **Order tapes** (`crates/wasm/src/tape.rs`) record a game's setup, every turn's orders and the state hash after each turn. `replay_checked` replays a tape twice, the second time saving and reloading at every turn boundary, and fails on the first mismatching hash.
- **Pinned fixtures.** `crates/sim/tests/determinism.rs` replays three committed 40-turn tapes (seeds near `u64::MAX`) and checks all 120 hashes. `crates/sim/tests/pins.json` holds digests for longer runner games and a scripted-Hard city-fire tape. After an intentional rules change, `tools/sim/repin.sh` regenerates the tapes and pins; the procedure is in `crates/sim/tests/fixtures/README.md`. A diff in those files is meant to be reviewed, not waved through.
- **Cross-target checks.** `scripts/wasm-tape-check.mjs` replays native tapes in the WASM build under Node and compares hashes. `scripts/wasm-search-check.mjs` plays whole games with the `search` flag set on Hard seats through the app's entry point on both targets and compares per-turn hashes.
- **Runner self-check.** `legatum-sim --determinism` plays every game twice and compares per-turn hashes.
- **Property tests.** `crates/core/tests/property_fuzz.rs` resolves randomized turns twice and checks invariants. `visibility_equivalence.rs` compares production visibility against a reference traversal, and `order_privacy.rs` checks that rejected orders do not reveal hidden entities.

## How the UI talks to the engine

The UI depends on one interface, `GameClient` in `app/src/client.ts`. Local games use WASM; online seats use the remote client:

| Client | File | Used for |
| --- | --- | --- |
| WASM | `app/src/wasmClient.ts` | Single player. The engine runs in the page, loaded from `app/src/wasm-pkg` (built by `scripts/build-wasm.sh`). Views, validation, forecasts, saves and turn resolution are JSON strings across the WASM boundary. In the iPhone app (`window.legatumNativeEngine` set by the shell) the same client uses `app/src/platform/nativeEngine.ts` instead, a stand-in for the package's `Game` that sends each call to the native engine through a synchronous `prompt()`, with no Worker; modules that call `Game` directly import it from `app/src/engineGame.ts`, which routes there. Online hosting (`BrowserHost`) always loads the WebAssembly package. |
| Remote | `app/src/remote.ts` | Online play. The client is bound to one human seat and talks to the host's tab through the relay's room URL (`setServerBase`); `app/src/relaySocket.ts` reassembles `chunk` messages. The host's own seat uses an in-tab socket instead. |

The game state lives in a Zustand store (`app/src/store.ts`); the 2D map is a canvas (`app/src/map/`, entry points `MapCanvas.tsx` and `render.ts`). In 3D, the default where the site and the browser have it, a WebGPU board (the land and everything solid on it) lies under that canvas; input, badges and plates stay with MapCanvas (see `plans/map-surface.md`). Test fixtures in `app/src/test/` start from Rust-generated saves and resolve turns through WASM.

**Online host.** Hosting runs in the host's browser tab. `crates/wasm/src/host` is the authoritative game: one `Session`, its staging room, seat credentials and every connected player. It has no transport and does no I/O. `app/src/net/browserHost.ts` feeds it messages and sends what it queues to the relay tunnel or to the host's own UI, and keeps the save and game histories in the browser (IndexedDB). Clients send tagged JSON messages (`crates/wasm/src/host/protocol.rs`: `Join`, `Orders`, `Ready`, `Forecast` and others). When every connected human seat is Ready or the configured planning timer expires, the host asks the session for AI orders, steps the turn, saves and queues per-seat views. A seat only ever receives its own view. The host contains no game rules.

**Game uploads.** The hosted web build (`scripts/build-web.sh` with `LEGATUM_GAMES_URL`) uploads ordinary game recordings after each of the first five turns, then every five turns, and at the end. `app/src/platform/archive.ts` calls `uploadGameHistory` in `gameUpload.ts` for delivery and retries. Local games started with `?playtest=astra` skip the network at this upload step, even when retried later. The engine's `Recording::anonymized` (exposed as `Game::public_archive` in `crates/wasm/src/lib.rs`) renames every seat to its default and replays the orders to recompute the hashes; the `infra/games` Worker stores the file in a private R2 bucket and refuses any other seat name. An online game is uploaded by its host's tab, which takes the renamed copies from `BrowserHost::take_public_recordings` (`crates/wasm/src/host/net.rs`). Other builds upload nothing.

**Online relay.** Online play (`plans/online-play.md`) adds no game code. The host's tab dials out to a Cloudflare Worker (`infra/relay`: a `Lobby` Durable Object listing rooms and one `Room` Durable Object per game) over a WebSocket tunnel (`app/src/net/tunnel.ts`). The relay pipes frames between the host's tunnel and up to 8 guests and parses none of the game messages; the host stays authoritative. Closing the host's tab ends the game; reloading it resumes from the save. Guests need the same version. The lobby screen is `app/src/screens/OnlineLobbyScreen.tsx` (`app/src/platform/relayLobby.ts`).

## Save files and versioning

- **Save format.** A save is the serialized `GameState` as JSON, written by `state_to_json` and read by `parse_state` in `crates/wasm/src/json.rs`. `Session::save_json` adds two optional sections: `archive` (the game's recording, see below) and `ai_opponent_memory` (what each AI seat has learned from its own views, which contains no hidden state). Faction ids in saves are the `Faction` enum names (for example `Switzerland`); a renamed faction keeps its old name as a serde alias (`Japan` still parses as India). Units, buildings and improvements are named the same way: the identifier is the PascalCase of the display name (`Spearman`, `GreatLibrary`), and the names used before the 2026-11-22 rename (`Soldier`, `RelayUplink`, ...) still parse as serde aliases in `crates/core/src/types.rs`, for tapes, archived games and fixtures. The state hash is taken over this JSON, so renaming an identifier changes every hash and needs a `RULES_VERSION` bump.
- **Versions.** The writer stamps every save with `save_version = legatum_core::RULES_VERSION`, and `parse_state` refuses a save whose version differs (or is missing) with an explicit "incompatible rules version" error. Any change to the rules or to the serialized shape bumps the constant; there are no migrations. The hosted site opens an other-rules save in the build that made it if that is still kept, or else in the newest kept build with the same rules, and refuses it when there is neither. Every web build is also published at `v/<id>/` and listed in `versions.json`; a replaced build stays for 3 days, and the newest available build per rules version for 30 days (`tools/release/keep-builds.mjs`, `app/src/platform/versions.ts`; `docs/ops/releasing.md`), and the autosave database stays at version 1 so every kept build can open it. Tapes carry their own `version`.
- **Stable serialization by serde defaults.** New fields are added with `#[serde(default)]` and, where a default value should leave existing serializations untouched, `skip_serializing_if`. The comments in `crates/core/src/state.rs` call this out ("omitted when absent, so old hashes hold"), which keeps pinned tape hashes stable.
- **Fixtures.** Current-version playtest saves live in `crates/wasm/tests/fixtures/saves/` (see its README); `current_browser_fixtures.rs` loads them, resolves a turn and reloads the result. Other fixtures in `crates/wasm/tests/fixtures/` pin specific reported bugs, each replayed from a saved state.
- **Archive and replays.** `crates/wasm/src/history.rs` defines a portable recording (tape, metadata, periodic checkpoints). `crates/archive` stores recordings as compressed files outside the repository, and `crates/analysis` replays them to produce AI diagnostics. On load, an embedded recording is kept only if it replays under the current rules and matches the saved state; otherwise the game resumes from the saved state with a fresh recording.

## AI layers

All brains implement `Brain` (`crates/ai/src/lib.rs`): `orders(&mut self, &PlayerView) -> Vec<Order>`. The brains behind the game's three levels (Easy, Normal and Hard) are deterministic functions of their view and seed, and keep only view-derived memory. Under the Asymmetric Compute Budget (RFC #3236), `make_brain` in `session.rs` wraps human-facing Hard seats (browser WASM `Session`, online `Host`, native app) in `SearchBrain` with `SearchConfig::live_hard()` (`jtd=3,jta`, air-aware LiveTactical), while headless simulators (`legatum-sim`), CI tape pins, and training sweeps explicitly pass `SearchConfig::fast_hard()` (`experimental_full()`, `jtd=0`, `jta=false`) via `Session::new_with_hard_search` / `make_brain_with_hard_search`. The last two rows of the table are research tools that read the true state; each needs its own setup flag, which no level sets. Separately, the offline RL research crate `crates/rl` reads `&GameState` directly to avoid `PlayerView` allocations while enforcing Pillar 6 fog isolation (`visible_tiles`, `tile_memory`, `attack_revealed_to`, met-rival gating, verified by fog-mutation and differential `PlayerView` tests).

| Layer | Where | Role |
| --- | --- | --- |
| Random | `random.rs` | A random-but-plausible baseline, used as the floor in simulations. |
| Scripted | `scripted.rs`, `production.rs`, `military.rs`, `research.rs`, `diplomacy.rs` and others | The main AI. Per-faction knobs (expansion, military, science, economy, aggression) steer production, research, expansion, settling, defence and diplomacy. `difficulty.rs` scales the knobs for Easy, Normal and Hard without touching resources or rules. |
| Plans | `plan.rs`, `campaign.rs`, `threat.rs`, `opponents.rs` | Hard reviews strategic plans (build economy, make peace, run a campaign against a target, contain a leader, snipe, hold) and tracks rivals and threats from public information. |
| Search | `search/` | `SearchBrain` wraps the scripted brain. Human-facing Live Hard defaults to `SearchConfig::live_hard()` (3-layer stack with deeper `jtd=3,jta` air-aware LiveTactical joint army tactics); headless sims/CI pins default to `SearchConfig::fast_hard()` (`experimental_full()`, `jtd=0`, `jta=false`); custom specs and `fast`/`live` presets are available via `--search`. Rollouts are seeded, so games replay exactly. |
| Search diagnostic | `search/` with `SearchConfig::omniscient` | Simulator only. An upper-bound measurement that gives the search the true state instead of sampled worlds. The app never sets it. |
| Battle study | `training.rs` | A Hard seat with the setup's `search` flag plays plain Hard, except that each battle is cut from the true state into a small arena, including units the seat cannot see, and searched. The results are saved as training data. It is a research tool: the app's level pickers offer Easy, Normal and Hard only, and list it only in a development build opened with `?training=1` (`app/src/lobby.ts`). The search is capped by wall-clock time, so such a game replays from its recorded orders but not from its seed alone. |
| Tunable parameters | `params.rs` | `AiParams` is a JSON file of decision knobs. It cannot express rules, costs or vision. |
| Benchmark opponents | `proxy*.rs` | Fixed scripted policies modelled on human play, used as reference opponents by the runner. |

## The simulation runner and scenarios

`crates/sim` builds `legatum-sim` (`src/main.rs`; `--help` lists every flag). It plays AI-only games in parallel with rayon, one game per task, using the same `Session` as the app. Typical outputs are markdown and JSON reports (win rates by faction, pacing, telemetry modules such as `hold_telemetry.rs` and `opponent_telemetry.rs`), optional order tapes (`--tape-out`) and replays. Other modes: `--determinism`, `--proxy` (a human-proxy benchmark seat), `--duel-matrix`, `--search`, `--ai-params`, `--replay` and `--tape-in`. Larger studies live in `crates/sim/examples/`, such as `audit_states.rs`, `combat_lab.rs`, and `rush_ladder.rs`, which the scripts in `tools/sim/` wrap.

Scenario files are AI measurement positions with a checked start state, objective and predictions:

- **Format.** `crates/wasm/src/scenario.rs` defines the file format (a gzip and base64 encoded save, checked against a recorded hash). `crates/core/src/scenario.rs` defines objectives and scoring, which read only game state, so the runner and replays score a position identically.
- **Files.** `scenarios/*.json` holds root-level test positions; `scenarios/lab/*.json` holds AI measurement cuts from saves. `scenarios/war/*.json` holds short wars cut from recorded human games (their builder was removed once they were made).
- **AI baselines.** `legatum-sim scenario <file> --runs N` has the scripted AI play the scenario seat across many seeds and writes a report. Current human-benchmark evaluation runs through `tools/sim/human_bench.py` (`docs/sim-results/human-bench/README.md`) and `.github/workflows/ai-bench.yml`; historical human-seat and war-suite measurements live in [docs/sim-results/hard-vs-human/README.md](docs/sim-results/hard-vs-human/README.md).

## Test layers

| Layer | Location | Command |
| --- | --- | --- |
| Rust unit tests | Inline `#[cfg(test)]` modules and `*_tests.rs` files in each crate | `cargo test --workspace` |
| Rust integration tests | `crates/*/tests/`: determinism and pins (`sim`), playtest saves and scenarios (`wasm`), the online host protocol (`wasm`), property and privacy tests (`core`), AI behaviour (`ai`) | `cargo test --workspace` |
| TypeScript unit tests | `app/src/**/*.test.ts(x)` (Vitest, Node environment) | `cd app && npm test` |
| WASM behavior tests | `app/src/**/*.wasm.test.ts`: core-backed fixtures and browser-facing engine APIs | `cd app && npm test` (needs `scripts/build-wasm.sh` first) |
| Browser end-to-end | `app/e2e/*.spec.ts` (Playwright, Chromium) against the static production build and a local relay (`wrangler dev`); CI runs a smoke subset per pull request and the full suite nightly | `cd app && npm run e2e` |
| Cross-target determinism | `scripts/wasm-tape-check.mjs`, `scripts/wasm-search-check.mjs` | see the headers of those scripts |

`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and, for the 3D map, `cargo clippy -p legatum-render --all-targets --features landscape -- -D warnings` are the expected lint gates for Rust; `npm run build` type-checks the TypeScript, including the Playwright specs.
