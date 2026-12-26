# The iPhone app shell

The game is a web app. This folder wraps the web build (`app/dist`) in a native iPhone app with
[Capacitor](https://capacitorjs.com), so it can be installed from TestFlight and reach what a browser on an iPhone
cannot (haptics, through `@capacitor/haptics`; see `app/src/feel/haptics.ts`). Today the same
files the website serves are copied into the app when it is built, so an installed app shows a change only after
a new build. The app also carries every cinematic, which the website streams, so a whole game plays with no
connection (`tools/release/bundle-films.mjs`; without that step the app shows each film's card instead).

- `capacitor.config.json`: the app's name, and where the web build is.
- `ios/`: the Xcode project, made once by `npx cap add ios` (Capacitor 8, Swift packages, no CocoaPods). The app
  icon comes from `tools/design/app-icon/build.mjs`; the launch image is the page's own boot colour (`#e6dcc4`).
- `scripts/add-licenses.mjs`: adds the native engine's Rust crates and Capacitor's licence notices to the build's `THIRD_PARTY_LICENSES.txt`.
- `ios/App/LegatumEngine/`: the game's engine as native code. The app does not run the engine as WebAssembly, which
  Lockdown Mode turns off in the app's web view (or runs with no compilers, at about 30 s a turn): it links the Rust
  crate `crates/native` (the same `legatum_wasm::Game` the website runs, behind a JSON request per call), and
  `EngineBridge.swift` answers the page's `prompt("legatum-engine:…")` calls with it, synchronously, so the web
  build's engine calls stay ordinary function calls (`app/src/platform/nativeEngine.ts`). The page knows it is there
  from `window.legatumNativeEngine`; the website and the desktop app never set it. A turn takes milliseconds this
  way, so the engine runs on the page's main thread (`docs/design/decisions/2026-12/20-iphone-native-engine.md`).
- `NativeMapViewController.swift`: the map drawn natively, by the Rust renderer (`crates/render`) into a Metal
  layer, from the game the engine holds: the first step of the native client (`plans/native-client.md`). For now a
  test screen: hold three fingers on the game to open it; it shows frames actually submitted per second, the longest
  gap between them and the renderer's time per frame, and hides the map if the game is closed.
  The land is painted with the web build's art (`public/terrain/`, which `tools/release/app-dist.sh` fills: city, improvement, landmark, ruin and resource art, the unit
  miniatures and roundels, every icon and the faction glyphs; the fonts the names and banners are lettered in are checked in at `public/terrain/fonts`) through `legatum_map_set_art`; without it the map falls back to flat colours.
- `NativeArt.swift`: the paintings and yield icons beside a build's, building's or technology's name on the native pages, from
  `public/terrain/`; `crates/native/src/art.rs` names each file. `NativeResearch.swift` and `NativeProduction.swift`: the
  Research and Production pages, their queues and their details (`crates/native/src/research_page.rs`, `production_page.rs`).
- `NativePortraits.swift`: the peoples' paintings beside their names on the native pages, from `public/people/`, which
  `tools/release/native-portraits.sh` fills from the web's art; a people without one shows its name alone.
- `NativePeople.swift`: choosing a people, the web phone's roster grid and people's card; its words are the web's, read
  from `public/guide/peoples.json` (`app/src/mobile/pregame/peopleCardExport.test.ts` writes it). Random's painting is
  the web build's own file under `public/assets/`.
- **New game screens (test)**: a switch in iOS Settings → Legatum (`App/Settings.bundle`, UserDefaults
  `nativeUI`, off by default; read when the app opens). Off, nothing changes. On, `SceneDelegate.swift` opens SwiftUI
  screens instead of the web view, which is then never created, so the game plays with Lockdown Mode on
  (`plans/native-client.md`, Phase 2a). If the native side cannot start (no GPU, or the engine does not answer), the
  classic screens open with a short notice; the title and the game's menu have a "Classic screens" row that turns
  the switch off. What the native screens cover so far, in `ios/App/LegatumEngine/Sources/LegatumEngine/`:
  - the title (`NativeGameRoot.swift`): Continue the newest saved game (or, signed in, a newer
    synced game; Host online when it has other players), or New game;
  - New game (`NativeSetup.swift`): your people, Standard or Blitz, the opponents (count, people, teams), the AI
    level, the map size and the map seed, with Start game bottom right. The rules are the web's, ported to Rust
    (`crates/client/src/lobby.rs`, called through the engine's `lobby_call`) and kept in step with
    `app/src/lobby.ts` by `app/src/lobby.wasm.test.ts`. Under More options, First empire is Play or Watch;
  - watching an all-AI game (`NativeObserver.swift`, `crates/native/src/observer.rs`, `crates/client/src/observer.rs`): the map with the turn and the four empires with the most VP on top, and a playback bar (step back and forward, speed ½× to 8×, Seen by Everything or one empire, Play or Pause). A watched game is not saved;
  - watching an online game once your empire is out of it (`NativeOnlineWatch.swift`, `RemoteTurn::watch_status` in `crates/native/src/online.rs`): leave, the turn and the leaders on top; at the foot who the turn waits for, Seen by once the whole team is out (the whole map or one empire's view, from the host), and Next turn with Play or Pause when every human has fallen and this phone is the first connected seat. Ready goes by itself otherwise, and for every seat after One more turn past a victory;
  - saves (`NativeSaves.swift`, `crates/native/src/saves.rs`): files in Application Support/Autosaves, written
    after a game starts, after each turn, when Settings opens during a game, when the app goes to the background and on Back to title (this
    turn's orders included); the classic screens' autosaves are copied there too (`app/src/platform/appSaves.ts`
    posts each one to the app), so Continue opens whichever game was played last (signed in, a newer synced game takes its
    place). The newest game keeps 3 turns and the game before it is kept too; an
    older synced game with turns still to send keeps its newest one. Not yet the other way: the classic screens do not see a game played here;
  - the game (`GameView.swift`; its top bar, foot, unit tray and forecast strip are in `TopBar.swift`, `TurnFoot.swift`, `UnitTray.swift` and `ForecastStrip.swift`): the native map full bleed (drag, pinch, tap to select (a repeat tap on a tile goes round its units, then its city), preview and confirm on a
    second tap), plaques on top for Gold, the race and research (`crates/native/src/this_turn.rs`: Gold opens where it comes from, `NativeGold.swift`; the research medallion shows the technology's painting, a ring of its Science and the turns left; a chip names a city under attack and goes to it), the unit tray (one row of orbs, four buttons and More: Found city or Ranged Attack first, Upgrade and Siege, Heal, Pillage, Explore, Auto-fire, Add a stop on a route, Fortify
    or Sleep, Skip, Cancel order; Disband and orders that cannot be given now, with the reason, are on the unit page
    that More opens, with its strength and what makes it up, health, moves, promotions and upgrade
    (`NativeUnitPage.swift`, `crates/native/src/unit_page.rs`); a waiting
    promotion takes the tray's place; a ranged unit fires on a tap at a target; attacking an empire at Peace opens a
    Declare War page; a captured city's page has Raze; `UnitOrders.swift`, `crates/native/src/unit_orders.rs`), the Research page (`NativeResearch.swift`), the forecast strip for a previewed move or attack, and one
    turn button that names the first decision left with its picture (the unit, "Choose production" with the city,
    "Choose research") and goes to it, then End turn; the turn number at the bottom left counts what still needs you
    and opens This turn (`NativeTurnList.swift`, `crates/native/src/turn_list.rs`): those decisions, cities in danger, hurt units
    beside enemies, every order given (folded under their count, each with its × and Put back), End turn anyway and the turn report; an order the map draws no mark for can be undone for 6 seconds; a few lines about the turn that ended, which open
    the turn report;
  - the city page (`NativeCity.swift`, `crates/native/src/city.rs`): tapping your city opens it: population and
    growth, Food (left over after eating), Production, Gold and Science per turn with every source on a tap, what
    it makes with its turns and the rest of its plan, buying a tile (each with its yields; a tap queues it, a
    second cancels), defence and buildings; Change production in the bottom-right corner opens the
    Production page (its queue, every build by kind, and a build's details). Every page shares one frame (`NativeKit.swift`);
  - supply (`NativeSupply.swift`, `crates/native/src/supply.rs`): a coin under the top bar for each revealed
    strategic resource, and its page;
  - aircraft (`NativeAir.swift`, `crates/client/src/air.rs`, `crates/native/src/air.rs`): the city page lists its
    aircraft; one opens its air wing page with the targets in reach and each strike's result, Scout, Move to another
    city, Upgrade (the Biplane's Fighter or Bomber choice) and Stay on guard / Wait; the best target is pre-chosen
    ("Strike Surat" beside a quiet Wait). Aim on the map rings the aiming aircraft's strike range; every queued strike,
    recon or rebase draws a line from its base. Its page also offers a waiting promotion, the name of a level 3 veteran and Disband. Not yet: Sleep and Heal;
  - campaigns (`NativeCampaign.swift`, `crates/client/src/campaigns.rs`): a unit sent at an enemy city gets
    Start campaign (or Join) in its tray; each running campaign rings its target city, and a tap there selects its
    first unit; a member's card has the stage track, Call off and Leave campaign; three units sent at one city
    from turn 100 or the Medieval era are offered a campaign as the one bottom surface (Start campaign, or × for Not now). At End turn the session adds the AI's orders for each
    campaign's members;
  - the economy and empire orders (`NativeEconomy.swift`, `crates/native/src/economy.rs`): Buy beside the city's
    build (its price, or why not) and an Automate switch on the city page (automated cities choose at End turn);
    the faction goal's action as a row over the turn button, opening a plate that orders it; a broadcast's free
    technologies; the research goal and, after the last technology, the Science conversion on the Research
    page; Byzantium's offer for a rival city, from a tap on it;
  - your cities and your army (`NativeLists.swift`, `crates/native/src/lists.rs`), from Cities and Army in the game
    menu: what needs you first, a city with what it makes and its Production, a unit with its status, place and
    health; a city's row opens its page, which closes back to the list, a unit's selects it on the map, and the button
    goes to the first one that waits for a decision; the army is split into "Need orders" and "The rest" when it has
    both (aircraft are not listed: the page says they are on their city's page);
  - the turn report (`NativeReport.swift`, `crates/native/src/report.rs`), from the game menu or the end-of-turn
    lines: last turn's events in up to four sections (Victory race, War, Your empire, The world), most important
    first; a line with a place shows it on the map. A long row is cut to its first sentence as on the web's phone, and
    opens the rest under it, with Show on map if it has a place; a line that shows a health change or opens with a
    unit's own name stays whole. The
    lines are the web's; it lists the ones that concern you or
    everyone and a few public ones about a rival. Moves are left out;
  - game moments (`NativeMoments.swift`, found in Rust by `crates/native/src/moments.rs`): a War declared on you or on
    your ally, a broken treaty, an Alliance that ended, a team reaching its victory target, a city taken or razed, a VP
    your team scored, your first unit of a kind, a natural wonder found, the first barbarian raid (a film alone), your new era, a new Age's score check with Pay the price, first contact with an empire, the turn's technologies, a world
    wonder built, a wonder race lost, a wonder taken or razed, your empire's fall and the end of the game. One plate at
    a time over the game, with the film where the web plays one. Smaller news (a city founded, a treaty signed, a
    camp cleared) is a short strip under the top bar (`NativeStrips.swift`);
  - the game report (`NativeGameReport.swift`, `crates/client/src/postgame.rs`), from the end plate's Game report:
    Summary (final standings and your story), Over time (one measure at a time, a line per empire) and Battles; its
    dock holds View the map and Back to title (Leave game online);
  - the game menu's "Turn times": the latest End turn and the slowest this game, from the tap until the map's first frame of the new turn is shown and the panels show it;
  - the victory race and diplomacy (`NativeRivals.swift`, `crates/native/src/rivals.rs`): your VP of your target and
    the leader's by its seal on the top bar's race plaque (your score and rank in a score game; the countdown while someone holds the target); a tap opens the race (living teams ranked, Peace, War
    or Alliance in words, empires not met yet "Unknown" with only their VP, folded into one row at 0 VP); a met
    rival's row opens its page: where you stand, its numbers, offers to answer (an offer is the turn button's first
    decision, "Answer Sparta", and opens this page, Accept filled bottom right), Peace, Alliance and Open Borders at the price its AI
    would accept now (or why not), Give Gold, leaving an Alliance or closing borders, and Declare War last, armed by
    a first tap; an action that would replace the order queued toward them says so; every queued order has Cancel;
  - game uploads (`NativeUploads.swift`, `crates/native/src/feedback.rs`): at the web's checkpoints (the start,
    each of the first five ended turns, every fifth after, the end) the engine writes the game's public record
    (every seat under its default name), gzipped, to Application Support/Uploads, and the app sends it with
    URLSession to the same games server the web build uses, with the same body and headers; a file stays until
    the server has it, so games played offline go later. The server's address comes from the web build the app
    carries (`public/app-config.json`, written by `tools/release/app-dist.sh` from `LEGATUM_GAMES_URL`); empty
    means no uploads;
  - live game feedback (`LiveFeedback.swift`): a switch in the game menu, per game, asking once for consent. While
    on, the phone's speech recognizer (on the phone where it can) turns what the player says into text; each line
    is kept with the turn and what was selected, saved with the game (`liveFeedback` in the save, as the web's)
    and sent with its record as `live_feedback`. A microphone in the top bar is red only while it hears, pulses
    once when a line is kept, and turns grey and crossed out if listening stops by itself (the notice line says so
    once, with a warning haptic; a tap on it tries again). The menu shows the last note above Delete my last note,
    and Open Settings when the microphone was refused. Only text is kept;
  - online games (`OnlineGame.swift`, `OnlineScreens.swift`; Rust in `crates/native/src/online.rs`): Multiplayer on
    the title lists the relay's games, joins one, or hosts one on the phone (the website's host engine runs in the
    app). The relay and the build label the lobby compares come from `public/app-config.json` (`relayUrl`,
    `buildLabel`, written by `tools/release/app-dist.sh` as `scripts/build-web.sh` works them out), so the app and
    the website of one build play together. A hosted game stops when the app leaves the screen. Host a saved game
    hosts a save with its other human seats open for friends: a picked file, the title's newest save with other
    players (Host online), or a synced game's Host on Account; the host's menu has Save to file to host it again later, the watch screen's menu too;
  - Settings (`NativeSettings.swift`, from the title and the game menu): Sound, Effects and Music volumes, Vibration,
    Show the advisor and Show every step again, and the version line (the web build's Playtest label from `buildLabel` in `public/app-config.json` when the app carries one, else the app version); Settings has the filled Back button in its dock; the native screens play the web's effects, battle and land sounds and
    music from the bundled `public/audio` (`NativeSound.swift`; `crates/native/src/sound.rs` chooses the sounds; the music follows War and Peace, your people and your era (`crates/client/src/music.rs` names the track), yields to the player's own audio and resumes after interruptions; this playback has not yet been run or heard);
  - signing in and synced games (`NativeAccount.swift`, `NativeAccountPage.swift`, `crates/native/src/cloud.rs`):
    Settings' Account row, as on the web's phone page, against the same accounts server (`infra/accounts`; its address
    is `accountsUrl` in `public/app-config.json`, from `LEGATUM_ACCOUNTS_URL`; empty means no accounts). The session
    token is kept only in the iOS Keychain, on this phone only, and goes only to that server over HTTPS; Sign out
    deletes it. What is synced is in Application Support/Cloud, without the token or the email; signing in has
    worked in an iPhone simulator against a local server, and has not been tried on an iPhone;
  - saves to and from files (`NativeSaveFiles.swift`, `crates/client/src/savefile.rs`): Load an earlier turn (this
    game's kept turns, "Go back to turn N"), Save to file (the web's `legatum-turn-N.legatum.json`, to the share
    sheet; in an online game only the host's Save to file) and Open a saved file (the title only, since it replaces a game; the document picker; a file that is not a save, is damaged or has older rules
    is refused in the web's words, one with other human players opens Multiplayer to host it, and a watched AI vs AI game's file is refused with a line that sends the player to the website). Fields of a web save the phone does not use ride through
    its saves unchanged;
  - How to Play and the advisor (`NativeGuide.swift`, `NativeAdvisor.swift`, `crates/client/src/advisor.rs`): How to
    Play is on the title and in the game menu and reads `guide/phone.json`, the web Guide rendered by
    `app/src/ui/guideExport.test.tsx` with its `native` wording (a test keeps it to controls native has); the
    advisor is a one-line tip with your seal and × (spec §6) that rings the control or map tile to use next (Settings
    turns it off). It teaches the tray's orders by their labels (Fortify or Sleep, Skip turn, Heal, Upgrade,
    Explore, Ranged Attack). Not ported: strategy tips, discovery lessons, the new-era card and the economy orders
    (`docs/design/advisor-discovery.md`, Native screens).

  The Rust session (`crates/native/src/session.rs`) owns the selection, previews and orders and answers each tap
  with a JSON snapshot (`NativeSnapshot.swift` decodes the fields used). Every engine and map call runs on one
  thread of its own (`EngineThread.swift`, which also runs the map's display link), never the main thread: the
  engine keeps its games per thread. Haptics follow `docs/design/haptics.md` (`Feel.swift`).

Test builds are cut on GitHub, not here, by the **iPhone test build** workflow
(`.github/workflows/ios-testflight.yml`): on a merge that changes this folder or `app/src/mobile/`, nightly when
the game changed, or by hand from `master`. Setup and steps are in `docs/ops/releasing.md`.

## Screenshots of the native screens

`mobile/ios/screens/run.sh` opens the native pages listed in `Pages.swift` and the page files beside it from a saved game in the iOS Simulator and saves one PNG per page at
320x568 and 390x844 points (`mobile/ios/screens/out/`, not in Git). On a pull request labelled
`screens` that changes a file in the workflow's `pull_request` paths (`mobile/` and the native Rust among them), the
job "Screenshots of the native screens" does the same and keeps the PNGs for a week. It holds a Mac runner for most of an
hour, so add the label just before the push a reviewer will look at, and take it off afterwards. A label added after the push
counts from the next one; to photograph a pushed branch, run the workflow by hand with that branch as both `--ref` and
`screens_of` (below):

```sh
gh run list --workflow ios-testflight.yml --branch <branch> --limit 1   # the run's id
gh run download <run id> --name native-screens --dir <folder>           # race-320.png, race-390.png, ...
```

A branch that does not have the job yet is photographed by running the workflow by hand on one that has it (not `master`),
which merges the other branch in for that run only and builds nothing to sign or upload. That branch brings its new pages in
a file of its own beside `Pages.swift`:

```sh
gh workflow run ios-testflight.yml --ref <branch with the job> -f screens_of=<branch>
```

On an Apple-silicon Mac with Xcode and Rust, `mobile/ios/screens/run.sh race city` takes only those pages, and
`--size 320` only that width.

- **A new page is one line in `mobile/ios/screens/` (`Pages.swift`, or a page file beside it)**: its name, how to open it, and what is true once it is
  on screen. A page that never gets there fails the job, with the game's own notice. `open` can call anything on
  `NativeGame`; `save:` picks another file of `crates/wasm/tests/fixtures/saves` (the default is a turn 20 game), and
  `save: nil` stays on the title; `map: true` waits for the map's paintings;
  `keeps: true` starts from what the page before it left; `once: true` takes it at 390 points only, for a picture whose
  words and layout another page already shows at both widths; `slow: true` takes it last.
  Pages that need a server on the Mac bring a `<name>-server.sh`
  (`run.sh` says when it is read). Helpers such as `playTurn()` are in `ScreenTour.swift`.
- **To take only some pages in CI**, put a line of its own in the pull request's text before you push, such as
  `Screens: research, race`. A page that `keeps` brings the pages it starts from. A name that is no page fails the run at
  once. Without the line every page is taken.
- One width is taken after the other. The log ends with a summary: pictures taken, failed and not reached at each width, and
  the slowest pages. A failed or unreached page fails the run. In CI no page starts after 50 minutes
  (`LEGATUM_SCREENS_LIMIT`, in seconds), so what was taken is still uploaded.
- After a change to Swift alone, skip the Rust build:
  `LEGATUM_ENGINE_LIB=$PWD/target/aarch64-apple-ios-sim/release/liblegatum_native.a mobile/ios/screens/run.sh race`.
- The two simulators, `legatum-screens-320` and `legatum-screens-390`, are made on the first run (slow), then kept shut
  down and shared by every checkout on the Mac; runs wait for each other through a lock. `--clean` deletes them.
- The tool is an app of its own: the `LegatumEngine` package's Swift files compiled together with those in
  `mobile/ios/screens/`, so it opens pages directly and the shipped app needs no test hook. Art is laid
  out by `mobile/ios/screens/art.sh`: `app/public` without the sound, so it is silent, plus what
  `tools/release/app-dist.sh --art-only` copies.
- No iPhone on a current iOS is 320 points wide, so those pictures are the screens laid out at 320x568 in the corner of
  an iPhone SE (3rd generation), cut to size (less one pixel on each side). Layout, 2x pixels and the status bar's height are right; the status bar
  loses its battery, and a system sheet or alert would be placed for the bigger screen.

## Run it on a Mac

Needs Xcode and Node (the version in `.nvmrc`, 22.12 or later).

```sh
LEGATUM_WEB_MAP=0 scripts/build-web.sh   # from the repository root: builds app/dist, never with the 3D map
node tools/release/bundle-films.mjs app/dist   # packs the cinematics (about 270 MB), so the app plays offline
tools/release/ios-engine.sh          # builds the native engine (needs Rust from rust-toolchain.toml)
cd mobile && npm ci && node scripts/add-licenses.mjs && npx cap sync ios
npx cap open ios                     # then Run in Xcode, on a simulator or a phone
```

`npx cap sync ios` copies `app/dist` into the app and rewrites `ios/App/CapApp-SPM/Package.swift` from the
installed plugins. After changing a Capacitor version here, run it and commit that file.
