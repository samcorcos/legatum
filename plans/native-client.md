# Native client plan

Decision: `docs/design/decisions/2026-12/20-native-client-plan.md`. Goal: the iPhone app plays smoothly for everyone,
Lockdown Mode included, at least as smoothly as the website; web and desktop share the same map code.

Each phase ships on its own and is tested before the next starts.

## Phase 1. The Rust map renderer (`crates/render`)

- Draws a `PlayerView` with wgpu: terrain, fog and unexplored land, rivers, borders, cities, units; a camera with
  pan and pinch zoom.
- Tested offscreen on Linux (lavapipe, a software Vulkan): geometry and camera unit tests, plus a real save
  rendered to an image and checked.
- Exit: `cargo run -p legatum-render --example render_save -- SAVE out.png` draws a recognisable map of any save.

## Phase 1b. The renderer on iPhone

- A native map screen in the current app: Rust draws into a Metal layer; the engine's own game supplies the view.
- Exit, on the maintainer's phone with Lockdown on, from TestFlight: a Standard late-game map pans and zooms at
  60 fps with no stutter.

## Phase 1c. The map painted as on the web

- The web map's land painter (`app/src/map/terrain.ts` `paintChunk`, default look) ported to Rust
  (`crates/render/src/terrain/`): water and coast, land colour and painted ground, relief, woods, rivers, glyphs,
  improvement pieces, towns and walls, fog, borders and the unexplored veil, in the web's 512 px chunks and levels.
  The GPU shows the chunks (`crates/render/src/chunks.rs`), painted on background threads. Done in #2306.
- The static layers the web draws over its chunks, painted into the same chunks after the land, in the web's order
  (`crates/render/src/terrain/overlay/`): natural wonders, improvement paintings, roads, built wonders
  and their construction stages, sea, range and region names, ruins and barbarian camps. Tested the same way against
  the web's own drawing of those layers (`crates/render/tests/overlays.rs`).
- Units and city banners (`crates/render/src/pieces/`): the painted miniatures with their owner ring, class
  roundel, era plaque, health, rank, fortify mark, order badges and stack count; class roundels zoomed out; the
  lettered banners raised as `cityBannerRise`, with population, glyph, capital star, Walls level, meters and damage
  bar; the seals and names zoomed out. Each is painted once on the CPU and drawn as a GPU sprite. Tested against the
  web map's canvas for the same save and camera (`crates/render/tests/pieces.rs`, `tools/render-golden/web-map.cjs`).
- Resource medallions (the painted 32, 64 and 256 px art with the strategic rule, pillage stroke and dormant ring;
  the far-zoom marks), drawn into the chunks after the roads and before the names, as `draw` orders them: a road never
  crosses a medallion. Improvements and medallions keep clear of the city banners as they stand at each level's zoom,
  built wonders choose their spot against `referenceBannerCovers`, and zoomed out the names keep clear of the seals
  and their names. The overlay golden test covers all of it, and `app-dist.sh` ships the medallions (an ignored test
  in `crates/render/tests/overlays.rs` proves an app's art folder paints the same bytes as the checkout). One
  deliberate difference: when a medallion file is missing or will not decode, native draws the far-zoom mark in its
  place, where the web skips it while it loads; the app-folder test keeps that case out of shipped apps. The fixture's
  level 0 and 1 chunks (`0 0 0`, `1 1 0`) check the far-zoom marks.
- Live refresh: a new view is taken into a copy of the painter on its own thread and swapped in as an `Arc`; paints
  in flight finish from the painter they started with, and chunks it changed stay on screen until repainted. The
  caller never waits (under 0.1 ms with every worker busy on a first paint; `crates/render/tests/chunks.rs`). A turn
  stales only the chunks its changes reach (names by the set kept at each level, towns, banners and camps by their
  footprint): on real turns of p893, 6 to 18 of 45 chunks at level 5, and a test checks against a fresh painter that
  no changed chunk is missed. Taking the view in costs 5 to 25 ms off the drawing thread, mostly the painter's copy.
- A natural wonder's bonus (`crates/render/src/pieces/wonders.rs`: "+25%" and the yield's icon on a pill clear of
  banners and towns, over a unit that would hide it; zoomed out, a seal with a pip in the yield's colour), the dashed
  red hex on a barbarian camp (`overlay.rs` `CampMark`) and the screen's soft dark edge (`shader.wgsl`, drawn with
  painted land). Golden cases in `crates/render/tests/marks.rs`. Four differences from the web: the pill's text
  stays 12 px where the web shrinks it to 10; the pill draws over a route or reach edge, not under it; the camp's wash
  and dashes lie over its painting, not under it; and the dark edge lies over the names of seas and ranges and the
  camp paintings (all painted into the land) and under the badges, camp hexes, air rings and Settle
  washes, which the web darkens.
- Still to port from the web map: wonders' name labels (Georgia, not shipped), the Yam Relay Station's rhumb lines
  and badge (names keep clear of it on the web) and Sakoku's palisade, Egypt's Royal Tomb (its three stages and the
  finished painting; `app-dist.sh` must then also copy `construction/goal-*`); on units and banners, the selection
  mark's banner lift (the mark itself, reach, routes and pending orders are 2a PR 3's), previews, veteran name
  ribbons, Rome's Colonia and Egypt's tomb seals; yields; the siege ring's breathing (it is drawn still, as under
  reduced motion); and
  animation other than a turn's fights (below): plain moves, idle life and the map's other moments.
- Tested against the web's own painting in headless Chromium: `crates/render/tests/terrain.rs` holds per-block
  colours of web-painted chunks; a chunk passes at mean difference ≤ 1 of 255 and no block over 8.
- Exit: the native map looks like the web map at every zoom, and holds 60 fps while chunks paint.

## Phase 2. The native iPhone app

- SwiftUI screens around the Rust map, replacing the web view screen by screen: new game and setup, the turn loop
  (select, move, attack, found, end turn), city, research, diplomacy, reports, the Guide, settings, saves, online.
- Logic the web UI computes in TypeScript (forecasts, breakdowns) moves into Rust, shared with the web.
- Exit: a whole Standard game played on iPhone in Lockdown, no web view loaded, turn transitions under 1 s.

### Phase 2a. The turn loop on the native map

Decision: `docs/design/decisions/2026-12/21-native-2a-turn-loop.md`. Behind the iOS Settings switch "Native game
screens (test)", default off. Rust owns the UI state (`crates/client`, then a native session); SwiftUI renders JSON
snapshots; native autosaves are files in the web's `legatum-save` envelope, mirrored from the web UI.

Pull requests, each shipped and tested on its own:

0. The decision and this plan.
1. `crates/client` (`legatum-client`): reach, route preview, tap intent and confirm, the order plan with units
   needing orders and the 2a decisions, founding blockers, picker rows, the save envelope; ported from `app/src`
   with each module naming the TypeScript it mirrors. Rust unit tests, and `app/src/client.wasm.test.ts` comparing
   Rust and TypeScript on fixture saves through `Game.client_call`. No player-visible change.
2. The native session and the `legatum_client_*` C ABI in `crates/native` (`src/session.rs`): one JSON call per tap
   answering a snapshot; the AI's turn planned on a background thread from a copy of the state and the AI's memory
   while the player plans (not idle slices on the main thread), its brains adopted at End turn; a headless 40-turn
   game played only through that ABI, with determinism, a save round trip and End turn timings.
3. The renderer's overlay layer (`crates/render/src/overlay.rs`: selection, reach, route with turn pips and attack
   end, pending orders), drawn over the land and under the pieces as the web does, from marks the session
   publishes (attack targets on the map are PR 4, with the forecast strip); `legatum_map_pick` and
   `legatum_map_focus`; chunk uploads capped per frame (the view take-in was already off the main thread). Golden
   against the web's drawing (`crates/render/tests/marks.rs`). Since #2558 the marks are built in
   `crates/client/src/marks.rs` and the tap decided in `map_tap.rs`, both shared with the web's Rust map; a selected
   unit with no order but a standing destination (`goto`) shows its route there, as on the web.
4. The SwiftUI shell behind the switch: the switch and fallback, title, game screen, unit tray, forecast strip, End
   turn. The iPhone workflow's path filters gain `crates/render/**`, `crates/client/**` and `crates/wasm/**` (a
   governance path: maintainer merge, in its own commit). As built: every engine and map call runs on one engine
   thread with its own run loop, which also drives the map's display link, not on the main thread (the games are
   thread-local, so a serial dispatch queue would not do); the title's factions come from
   the engine (`factions`; the one-player quick start `solo_setup` was replaced on 2026-12-21 by the New game page's
   `lobby_call`, Phase 2b); the snapshot gained the route risk in words and a few lines about the
   turn that ended; the test screen keeps its own map view controller.
5. City and research pickers and the decision flow ("Next" / "End turn anyway"), with inline refusals. As built:
   the turn button names the first decision left in the web's words ("Choose production" with the city, "Choose
   research", the unit by name) with its picture and goes to it; End turn anyway is in This turn, the list the turn number
   at the bottom left opens, whose badge counts the decisions left (#2730, #2731; armed by a first tap, as the spec says; the session
   chooses where the button goes (`next_decision`: with a waiting unit in hand it sweeps on, so it reaches every
   waiting unit); when the unit it names is the only one left and already in hand, the button re-centres the map
   on it); the city page's Change production and the top bar's research medallion open the Production and Research
   pages (both below, 2026-12-23), which replaced step 5's pickers. A map tap while one is open only puts it away. Turn
   counts follow the plan's choice, not the turn's start. A wonder or an improvement is one row, not one per tile
   (#2530): the row stands on the best tile, an improvement's on the best one not queued yet (kept progress first; then a
   wonder takes a tile off a resource that gives up least, and an improvement takes a resource tile first, then the one
   that adds most; the advised row shows the planned tile, or for a wonder the tile that holds its progress), its details list every tile in that order with the chosen one
   marked, and the city page names the tile being built on. The web places wonders on the map instead.
6. Saves and Continue: native rolling autosaves, and the web-to-native autosave mirror. As built: the store is in
   Rust (`crates/native/src/saves.rs`, tested on Linux), files in Application Support/Autosaves, each save the
   web's envelope text plus a small record (the web's `AutosaveRecord` less its text), written to a temporary
   name and renamed; it keeps the newest game's newest 3 turns, none after a turn written again, and the game
   before it (so one side's game is never deleted by the other's). The native screens save after a game starts,
   after each End turn (once the new turn is on screen), when the app goes to the background and on Back to the
   title, this turn's orders included; the classic screens post each autosave to the app's `legatumAutosave`
   handler (`app/src/platform/appSaves.ts`), kept on a queue of its own. Continue, the title's primary when
   there is a save, opens the newest game's newest turn that loads, under its own campaign id, and says so when
   that is an older turn than it named; New game opens the setup page; a game with other
   human players is not continued but hosted online (the title's Host online, #2643); a failed Continue gives the primary to
   New game with one plain line; a turn that could not be saved says so once per game. Native to classic
   (the classic title seeing a game played natively) is left for when the classic screens are retired or a player
   needs it.
7. Turn transitions under 1 s on the maintainer's phone, measured and recorded; then 2a is done. As built so far:
   the game menu shows "Turn times" (the latest End turn and the slowest this game, from the tap until the
   map's first frame drawn from the new turn is shown, at that frame's display refresh, and the panels have it, with
   the engine's part), and each turn is logged. Ground the turn changed and a unit seen for the first time are
   painted off the drawing thread, units first, so they can follow a frame or two later. It is a diagnostic: when these screens become the
   default, it moves behind an explicit opt-in or goes. Headless on a 4-core Linux machine
   (`crates/native/tests/client_turn_loop.rs`): End turn about 7 ms early (40 turns) and about 33 ms at turn 141 with
   the AI planned ahead (120 to 140 ms without); the AI's plan still running 0 to about 100 ms after the player's
   orders at turn 141; a save (each autosave) about 14 ms and 1 MB there (runs vary by a few ms; two runs on
   2026-12-21). On the maintainer's iPhone with Lockdown on (TestFlight build of #2335, 2026-12-21): End turn
   0.02 s at turn 4, 0.01 s of it the engine; the maintainer: "Performance is massively better. Not just on
   lockdown mode but in general. This is clearly the right path." A late-game figure is still to come.

Exit: on TestFlight with Lockdown on and the switch on, start a game, move, attack, found, build, research and end
turns with no web view; Continue picks up a game last played in the classic screens.

### Phase 2b. Every screen native, then the default

Order (maintainer's priority is the phone): the rest of game setup (map size, AI level, empires, teams); the city
screen with its breakdowns and tile buying, and the turn report; diplomacy and the victory race; game moments (Age
cards, score checks, wonders, losses); How to Play, the advisor and Settings; Load an earlier turn and Save to file;
online games. Each ships to TestFlight on its own. Exit: the new screens become the default, the app no longer
loads the web view, and the test switch and the Turn times diagnostic go.

As built:
- New game (`NativeSetup.swift`) with your people, Standard or Blitz, opponents (count, people, teams), AI level,
  map size and seed, on the web's lobby rules ported to Rust (`crates/client/src/lobby.rs`, `lobby_call`; parity:
  `app/src/lobby.wasm.test.ts`, 400 random runs of 30 changes); the title is Continue, New game, Multiplayer and Classic screens.
- Diplomacy and the victory race (`crates/native/src/rivals.rs`, `NativeRivals.swift`; the rules and order slots in
  `crates/client/src/diplomacy.rs`, parity in `app/src/client.wasm.test.ts`): the race on the top bar, the Rivals
  page, and a met rival's page with offers to answer (the turn button's first decision), Peace, Alliance and Open
  Borders at the AI's price now, Give Gold, treaty endings and Declare War (two taps), each queued order with ×
  (once the game is over the page only describes them, as on the web);
  headless in `crates/native/tests/client_diplomacy.rs`.
- The top bar and turn button (#2730; `crates/native/src/this_turn.rs`, `TopBar.swift`, `TurnFoot.swift`, `NativeGold.swift`;
  headless in the module and `crates/native/tests/client_top_bar.rs`): Gold with its change a turn, the race with the rival's
  seal, the research medallion and the city-under-attack chip, laid out for 320 pt; a tap on Gold opens its sums, upkeep and
  the bankruptcy warning. Not yet: a queued Treatise payment in the
  research forecast.
- This turn (#2731; `crates/native/src/turn_list.rs`, `NativeTurnList.swift`; headless in `crates/native/tests/client_turn_list.rs`):
  the decisions with pictures, cities in danger, hurt units beside enemies, an Age card to pay, every order with its ×
  (a cancelled one keeps its row, with Put back, until the list closes), and Undo for 6 seconds after an order the map draws
  no mark for. Not yet: last turn's report as a tab beside it (a row opens it),
  campaign and seat rows, refused builds as decisions, and Undo for moves and shots (their × is in the list).
- Your team and Age cards paid later (#2556; `crates/native/src/team.rs`, `NativeTeam.swift`; the rules in
  `crates/client/src/age_cards.rs` and `diplomacy::{gift_teammates, gift_forecast}`, parity in
  `app/src/client.wasm.test.ts`, headless in `crates/native/tests/client_team.rs` and `online.rs`): the Rivals page
  lists Your team (living teammates who use Gold), each row opening the teammate's page with Give Gold (a stepper,
  what you keep and what they will have, and the filled "Give 50 Gold"); a gift, to a teammate or a rival, is a row in
  This turn with ×. Under your own row the race offers the Age card that can be paid now ("Age card: 450 Gold
  for +1 VP"), as the web phone does, and it opens the card's Pay page (the web phone's Pay plate): what you pay with
  your own numbers, what you get, a Triumph's veterans with a checkmark on each one chosen (the most promoted chosen
  first), the exposure, and Pay with the price. A Triumph's score check says Choose veterans and opens the same page.
  The web's `recommendedCard` prefers the card the Hard advisor would pay; the phone runs no advisor plan, so it offers
  the oldest ready card that scores this turn, else the oldest ready card. One payment a turn: once one is queued, the
  race shows its trace under your own row with × instead of offering another, and a Pay page that would replace it
  says so above Pay. While a Triumph's veterans are still to choose, that reason is the dock's line above a quiet Pay.
  A gift counts the purchases and a queued Gold Age card paid first (`diplomacy::free_gold`), and every surface shows
  the Gold that arrives ("Giving 50 Gold to the Mongols", its strip row's second line the cost, "−50 Gold"). Every
  Age card payment, the score check's Pay included, goes through `age_cards::pay_age_card`, so it replaces the one
  queued and says so first.
- The deal table, the coalition's call and the Score ledger (`crates/native/src/deal.rs`, `NativeDeals.swift`; the
  rules in `crates/client/src/{deals,coalition,ledger}.rs`, parity in `app/src/client.wasm.test.ts`, headless in
  `crates/native/tests/client_deals.rs`): a rival's page opens the deal table (agreement chips, Gold, Gold a turn and
  strategic resources on either side with steppers and ×, each term's forecast under it, their live answer, What
  would it take? when they want more, Use their price when they would take less than you offer or would pay you, and Offer deal). The empire page's Make a deal and each offer row's Offer both
  open the deal table (the row's on that agreement at their price): one path to an offer. The Rivals page has a
  Coalition section against a runaway, and its dock's button is Join the coalition or a Declare War armed by a first
  tap ("Declare War and join" when it also pledges); your own row opens the Score ledger, one empire at a time. Not yet: the Quick deals tab, the war plate's army comparison,
  goal controls, treaty marks, online games' quotes, and the full consequence lines on the deal table
  (what an Alliance costs, the wars it joins beyond the first line).

As built: the city page and the turn report (`crates/native/src/city.rs`, `report.rs`; `NativeCity.swift`,
`NativeReport.swift`). Tapping your city opens its page (no city tray): yields with their sources on a tap
(`crates/client/src/city.rs`, after `cityStats`), growth, the build and its plan with Change production in the
bottom-right slot (it opens the Production page, below), tile buying as a list with each tile's yields, defence and buildings.
The report is built in Rust from the turn's events with every event line `format.ts` writes
(`crates/client/src/report/`, one arm per event with no catch-all; parity `app/src/report.wasm.test.ts`, on the fixture
saves' real turns and constructed events of every type, and it fails when `format.ts` gains a case Rust lacks).
`crates/native/src/report.rs` keeps what concerns the player and a rival's public news, files it as War, Your empire or
The world by the line's category as the web's phone does (except that your own Wars and peaces go under War, and your
own finds and eras under Your empire), and leaves moves out. A long row is cut to its first sentence as on the web's
phone (`ReportLine::short`, after `turnRows.ts::short`, in the same parity test); a line that shows a health change or
opens with a unit's own name stays whole. The rest opens under the row, with Show on map if it has a place. Three more
differences from the web's phone (UI review of #2378): a siege is told once, by the city's "was attacked" line without
its battles, or by the capture if the city fell; a city of yours or a teammate's at 0 health leads War (yours first); and every victory line that
names you, goal and Age actions included, goes in the Victory race section, not The world. That section leads the
report, with a victory hold and the game's end first. An offer of Peace to you is under War. The end-of-turn lines are
your and your teammates' cities at 0 health (yours first), the first two whatever their length, then a victory hold or the game's end, which always
show, then the report's other major news, any offer to you included, then its routine news (your cities' own shots,
and goal steps that win or lose no VP, are routine): four at most (more only if the lines that always show run past
that), fewer when they are long, marked ▲ or ▼, for 4 seconds from when no game moment covers them. Not yet: a teammate's
other lines, which are dropped (the web's phone defaults to Team; settle this before native team or online games; a
teammate's besieged city is listed under their name and leads War and the summary when at 0 health); any sign of how many lines the summary left out; short rows
without a place can't be tapped; what each attacker lost to the city's defence, which the web's details show; folding routine rows; a line's detail rows and health bars; the Everyone filter and earlier
turns' reports; and the phone sheet's lines that come from no event (where a Settler could go, a garrison free to leave,
an objective or victory close).

As built (2026-12-23): each row of the turn report has the web's emblem for its news in a plain ring, with a red ▼ or a
green ▲ on its edge for a loss or a gain (`NewsEmblem` in `NativeReport.swift`; the end-of-turn lines keep the plain mark). The
line carries the icon's web name (`crates/client/src/report/icon.rs`, after `reportIcons.ts`, in the same parity test),
and `NewsGlyph` draws the names that are not files: a treaty's star, an era's numeral, a resource's medallion, a natural wonder's painting. The
reward emblems (`app/src/assets/rewards`) ship beside the icons.

As built: How to Play and the advisor (`NativeGuide.swift`, `NativeAdvisor.swift`; `crates/client/src/advisor.rs`).
The Guide has one source: `GuideContent.tsx` rendered with the phone and touch wording becomes
`app/public/guide/phone.json` (`app/src/ui/guideExport.ts`), which the app bundles and SwiftUI reads. A vitest
test fails when the file drifts from the TSX. The advisor's next tip is decided in Rust from the web's
`advisorSuggestion` (the lessons, the build and research tips, unit moves, Found, Sleep, End turn, and practice
for three turns), worded for taps and pointing at native controls: a gilt ring on the map tile, on the dock button,
the research button, the turn number, on the advised build and then its Build button, and on the
advised technology's card on the Research page and then its Research button. The Hard AI plan it follows runs on a
background thread. Since #2360 it teaches the tray's orders by their labels (Fortify or Sleep, Skip turn, Heal,
Upgrade, Explore, Ranged Attack). Not ported yet: strategy tips, discovery lessons other than promotion, the new-era card and the economy
orders (`docs/design/advisor-discovery.md`, Native screens). The tip is spec §6's one line with
your seal and ×. The native Guide names only controls the SwiftUI screens have: `GuideContent.tsx` takes `native`,
and `guideExport.test.tsx` fails on any word for a control native lacks. Each lane that lands a feature natively
(#2360 unit orders, #2363 online, #2359 economy; Settings and saves, #2352, have landed) writes its native Guide lines in the same
change and takes its words off that guard (#2359 and #2360 add native Buy and Upgrade lines). Links in the
Guide print their address after their text, so Credits keep each licence and source readable. Not yet: the
native Guide's pictures (unlock paintings, resource icons, wonder thumbnails), and the advisor's cream "place"
ring variant on the map (only the gilt ring is drawn).

As built (2026-12-21): the lists of your cities and your units (`crates/client/src/empire_lists.rs`, parity in
`app/src/client.wasm.test.ts`; `crates/native/src/lists.rs`, `NativeLists.swift`), the web phone's Cities and Army
list as two pages, opened by Cities and Army in the game menu. Both keep the web's Needs you order, with this turn's
decisions ahead of the rest, and the army counts them ("4 need orders") where the web counts idle units. A city's row
is its name, what it makes with its turns (red when it needs you, "Library of Alexandria lost to Sparta" included) and
its Production, and opens the city's page, which closes back to the list (at that city's row, or at the top when the
city was waiting, where the next one waits); a unit's is its name, its status and place, and its health, and selects it
on the map. The dock answers the top row when it is a decision (Choose production, Give orders), with the accent
outline on it, else Back to the map. With some units waiting and some not, the army has two headings, "Need orders" and
"The rest". Not yet: the web's other sorts, a city's other numbers (they are on its page),
the upgrades (the "1 can upgrade" count, the row's "To" line, its Upgrade button and a queued upgrade's × Cancel;
Upgrade is in the unit's tray, one tap away) and aircraft in the army list (the page says they are on their city's
page, where they open).

As built (2026-12-23): pictures on those rows (#2442), after the web's `ItemPicture`: the build a city makes or the unit,
painted as your people make it, 40 pt round. The client's rows carry the build and the unit's kind (in the same parity
test) and `crates/native/src/lists.rs` names the painting through `art.rs`. A city that makes nothing shows the web's
emblem, an alert when it needs you and the city's icon otherwise; a city that lost a wonder race shows the alert. The
numbers are the web's icons and figures, which leaves the words about 130 pt at 320 pt.

As built (2026-12-21): game uploads and live game feedback. Native games are uploaded like the web's, at the same
checkpoints and to the same server (`legatum_client_queue_upload`, `NativeUploads.swift`; pending files retried
until acknowledged), and the game menu has a Live game feedback switch whose spoken notes go into the save and the
uploaded record (`legatum_client_add_note`, `LiveFeedback.swift`, Apple's Speech framework). Native engines now
name games `web-<ms>-<hex>-<hex>` like the browser, which the upload server requires; before this, games the
iPhone app played (on either screens) were named `native-...` and never uploaded.

As built (2026-12-21): online games (`crates/native/src/online.rs` and `online/`; `OnlineGame.swift`,
`OnlineScreens.swift`). The title has Multiplayer: your name, the relay's list of games (the website's games too: the
app announces the web build's label, `buildLabel` and `relayUrl` in `app-config.json` from
`tools/release/app-dist.sh`), joining (with a private code), and Host a game, which runs the website's own host
engine (`legatum_wasm::host::net::NetHost`) on the phone behind one relay tunnel. The game room has the seats, your
people, Ready, and for the host the map size, AI level, seat kinds and teams, Remove (asked first) and Open seat, and Start game; the host's leaving asks "End the game for everyone?" once
guests are in. A game whose host is away shows a waiting line with a spinner in its room (not a refusal).
A refused Host a game (the relay's "too fast" wait, or a minute when it names none) stays tappable but quiet and works again by itself once the wait has passed (`Hosting::Failed` in `online.rs`, cleared in `tick`); a running game the relay stops listing shows "Your game is not on the game list right now. Trying again in {n} minutes." (`Refusal::relisting_line`) while the app retries.
In the game the native session runs in online mode: its view comes from the host, its orders go to the host as they
change, End turn is Ready (Keep planning takes it back; the app sends the state it wants, `end_turn` with `ready`, so a second tap changes nothing; Ready sends the plan with the automated cities' builds, exploring units' steps and campaigns' orders added, as the web's `toggleReady` does, `ClientSession::online_ready`), one hairline line on the map says who is away, and who is still planning once you are Ready (a tap opens the Players page), a Ready that would end the
turn without away players asks first, and forecasts are asked of the host. A guest reconnects by itself with its
seat's credential (kept between launches); another device taking the seat stops it; the host can remove a player
or open a seat, which ends the game on that player's phone and forgets the seat, and a late guest takes an open seat
from the list. Rust holds the protocol and the screens' state;
Swift moves bytes (one `URLSessionWebSocketTask`, a few requests). Tested on Linux against an in-test relay with the
relay's frame rules (`crates/native/tests/online.rs`): two humans' turns, a team of two humans, reconnect, seat
taken over, removal and leaving, a late guest, a Large map. Not yet: the host's turn timer setting, the invite
link (the web's link needs the site's address and build id, which the app does not carry), map pings, deal quotes,
deal prices from AI empires (the offer rows are muted under one line, "No live price in online games."; the deal table says live price quotes aren't available and can still send the offer), and the host's game history. Forecasts, the war prompt's fight included, come from the host; an order the host refuses leaves the plan with its reason (while Ready, a refused order you queued sends the plan again and clears Ready, so the player taps Ready again; the notice says why. A refused build, step or campaign order the game added at Ready leaves Ready standing: the host skips that order when the turn ends). A same-turn reconnect forgets the answers still owed (`RemoteTurn::reconnected`), so a late answer never pairs with the wrong list and a lost forecast is asked again. A relaunch while Ready gets the Ready list back from the host: when Ready on the player's own orders gives that list again, the campaigns' orders are taken out of the plan, so their members stay in the campaign (`ClientSession::drop_campaign_orders`; otherwise the list stays as the plan). A guest's forecast questions go to the host 60 at once and 3 a second after, an aircraft's chosen target first, and only those the screen still shows wait (`RemoteTurn::asks_due`): the relay closes a guest that sends too many messages. Game moments come from the host's turn events, as a local turn's do; a game that ended while the phone was away opens on its end, Final standings works without a connection, and the game report and a fallen empire's plate say Leave game, which asks a host before it closes the game for everyone. A turn that resolved while the phone was away shows none of its moments, only your empire's fall or the game's end, both read from the view. An online game's menu has no Load an earlier turn, and only the host's has Save to file (the host keeps its turns). A host's game stops when the app
leaves the screen (iOS suspends it; the relay keeps the room 120 s), as closing the tab does on the web.

As built (2026-12-22, #2643): hosting a saved game, as the web's Multiplayer → Host a saved game
(`hostOnlineFromSave`). A save is chosen first (`Online::choose_save`: a picked file or a downloaded synced game through
`legatum_online_choose_save`, an autosave through `choose_autosave`), checked in the web's words (not a save, not the
web's engine, older rules, damaged); Multiplayer's dock then names it ("Switzerland & Byzantium · Turn 40") over a filled
Host this save, and a quiet row reads Host a new game instead (without a save: Host a saved game, from a file). Host
runs the save in the phone's host engine with every seat but the host's open (`HostSide::from_save`), the host in seat
0, and friends take their former seats from the list; a refused Host keeps the save chosen for the next try. The ways
in: the title's newest save with other players reads Host online (it was a muted Continue), Open a saved file sends
such a file to Multiplayer instead of refusing it (`legatum_save_humans`), and a synced game with other players has
Host turn N on Account (`host` on its row, where it was blocked; it is downloaded, not opened, so the account is not
told it was). The host's game menu has Save to file again: the web's online save (`onlineSaveFile`, marked `online`,
`legatum_online_save`), which is hosted again later; a host that only watches has it in the watch screen's menu, which keeps
what the top bar's menu offers a seat out of the game. Headless in `crates/native/tests/online.rs`. Not yet: an
autosave of a hosted game (the web keeps none either: the host saves to a file).

As built (2026-12-21): signing in and synced games (`crates/client/src/account.rs` for the words and the checks on
every reply, `crates/native/src/cloud.rs` for what to send and what an answer means, `NativeAccount.swift` for the
Keychain and HTTPS, `NativeAccountPage.swift`), against the website's accounts server, unchanged, in builds with
`LEGATUM_ACCOUNTS_URL` (`accountsUrl` in `public/app-config.json`). Settings has the web's Account section; its page is
the email, then the 6-digit code, then the synced games, Sync for a game only this phone has, Refresh, Sign
out, and Delete account and each game's × on a second tap. A game started, or opened from a saved file, while signed in goes up after it starts,
after each End turn and after going back to an earlier turn; the title's Continue opens a synced game newer than the
phone's. On the Account page, opening a synced game takes two steps, as Load an earlier turn does: a tap chooses it, and the dock says which
turns are played again, and whether orders kept on this phone for this turn are lost (opening Settings during a game autosaves first, so this turn's count), before "Continue turn N". Unlike the web, Continue never offers a synced copy of a game that has
turns here the server refused or has not had yet, or orders for a turn not ended yet: only the Account page does,
with that cost. Nor does it offer
another game while the phone's newest one holds such orders or could not be opened again from the Account page. The autosaves
(`saves.rs`) keep the newest turn of every synced game with turns still to send, however many games follow, also when
the classic screens write them; a game never synced is kept only while it is one of the two newest. Removing a synced
game leaves its unsent turns here, with a Sync button. Sync never replaces a copy on the server that this phone has not
seen in the list it has just read: it is refused like any other conflict. As on the web, synced games are listed and offered last played first, and a
game that failed to download stays in Continue; after a second failure Continue opens this phone's own game. An online game is not
synced: its host keeps it. An upload is kept on
the phone until it is answered and sent again byte for byte if it was not, so a lost answer never looks like another
device's save. Headless in `crates/native/tests/cloud.rs`; signing in has worked in an iPhone simulator against a
local server (`mobile/ios/screens/AccountTour.swift`), and has not been tried on an iPhone. A game the server refuses
because it was removed on another device stops syncing and stays here with its Sync button (#2441). Not yet: until the
accounts Worker is deployed with that refusal (#2447), a removed game still comes back if it is removed between this phone's list and its
next upload, or if the account lists 10 games again; even then, one comes
back if its first upload was never answered, or if this phone uploads it more than 90 days after it was removed;
the leader's portrait on a synced game's row; hiding Refresh;
"On this phone" on rows that look alike; ignoring a tap on the title's Continue in its first 400 ms; dropping the game uploaded longest ago from the list past ten,
before the next Refresh (#2496); one sign-in for the native and the classic screens (each keeps
its own); the game menu's own Account row (it is in Settings).

As built: game moments (`crates/native/src/moments.rs`, `NativeMoments.swift`). The session finds them in each
resolved turn's events and queues them, one on screen at a time over everything: your new era (what it brings, the
era's film, Choose research when nothing is queued), a new Age's score check (your VP as the target's boxes, where
you stand, the Age card, its price on the filled button when it can be paid now (a Triumph says Choose veterans
and opens its Pay page), then a row in This turn
with a × until the turn ends), a world wonder you built (its film), a wonder race
lost (the refund, Choose production when the city is left idle), a wonder or city taken or razed, any team reaching
its victory target (the web alarm's words, See the race), your empire's fall, and the end (Victory, the winner, or Draw, the reason, the first three, the victory or defeat film). Each is a
plate on the era painting (greyed for a loss) with at most three lines, closed by its filled button bottom right or
the quiet one beside it; your fall offers View the map, with Back to title (Leave game online) as the quiet button,
the end offers the Game report (below), and Final standings (the filled turn button once the game is over) shows the
end again, without its film or haptic. While connected, an online game's turn timer stays on screen over a plate or film (`MomentClock`). A finished game selects no unit and takes no order from any page (`edit_plan`: "The game is over."). Nothing opens under a moment (`ClientSession::call`), and a guest whose empire
fell while its phone was away is told when it comes back, without the turn or its place. Films play once a session,
letterboxed, with Skip; a film that fails ends at once, and live feedback stops listening while one plays.

As built (#2710): the alarms (`moments/alarms.rs`: War declared on you, with both armies' points and where their nearest
units are; a War on your ally; a broken treaty; an Alliance that ended; each with that people's own painting across the
top and a button to Diplomacy), first contact (`moments/meetings.rs`: the people's portrait on the era's painting, film,
greeting, strength and price; their words come from the web's own files through `app/src/nativeMeetings.test.ts`) and the
technologies discovered (`moments/unlocks.rs`: one alone has its first unlock standing on the era's painting and up to
three rows with their paintings and where each is built soonest, then Show it there or Choose research; several share one
plate, a row each, with the first one's figure).
Several empires share one war plate when a coalition launches on you together, or when an ally joins the declarer's War
the same turn; two separate Wars are two plates. Show on map is there when their units are in sight, or a city of theirs is
known. Online, a turn this phone missed still raises the alarm of a War on you, and first contacts, from the new view
alone.
One turn shows the alarms first (a War on you, then a team at its victory target), then every point
scored and the wonder you built, the Age, what you met or found, the wonders lost and the technologies. A new alarm goes ahead of plates left from an earlier turn, behind the one on screen. Every
wonder won or lost shows; the technologies' plate gives way when they fill the turn, and the turn report has them. While
more wait, the filled button counts them and opens nothing under the next one (it reads Continue, with no Diplomacy
or Later beside it; a War, a lost city or a captured wonder, which lead with Show on map when alone, still leaves the map on the danger, and a first contact behind it does not move it), and a × puts the rest away except alarms and the end. A dismissal names its plate, and a plate takes
no taps for 0.4 s after it appears, nor does the game for 0.4 s after the last one goes, so a double tap never puts away one nobody has read. Plates are not saved: one still
waiting when iOS closes the app is only in the turn report.
Not ported yet: a veteran's name, a wonder's history and Read more, One more turn, the technology plate's Research link,
the web's alarms for a team close to victory, a War you declared, a call to arms answered, and Peace refused or running
out.

As built (#2710, #2433): every VP your team scores (`moments/points.rs`: what scored it, whether it can be lost, the new
boxes edged in ink, the next point within reach), and what is shown once (`moments/reveals.rs`): your first unit of a kind
(film, miniature, numbers, How to Play over the plate; its words come from `app/src/nativeUnitWords.test.ts`), a natural
wonder found (film, painting, reward or who came first; one still unclaimed is a strip), and the first barbarian raid on
one of your cities (a film with no plate, skipped under Reduce Motion, then a strip of what it took). The save keeps what
was shown (`unitIntros` as on the web, `raidFilmSeen`); an online game remembers it until the phone leaves. The Age card
that can be paid says what paying it leaves you with, a rival's win shows its leader, the podium has portraits, and the
plates stand on the 1920 px era paintings.

As built (#2710): the short strips (`moments/strips.rs`, `NativeStrips.swift`), the turn's small news with a picture under the top
bar: a city founded, taken, bought, sold or grown into something new, a camp cleared, a ruin explored, a treaty signed, a
resource revealed, a tile another empire got first, and a teammate's technology. One at a time for 3.5 or 5 seconds; a tap
shows the place, × puts it away, and nothing waits for them but the advisor's tip. Plates and strips together tell
three things a turn (two beside a new Age) and the last strip says how many more the turn report has. The turn's lines
leave out what a strip tells. Not yet: the web's amounts that fly to the counters.

As built (2026-12-22, #2369): the game report (`crates/client/src/postgame.rs`, `NativeGameReport.swift`), the web
phone's Game report as a native page. The end plate's filled button is Game report, with View the map beside it; Back
returns to the plate, and the dock holds View the map and Back to title (the web's plate also keeps a Back to title link; this one does
not). Summary is the final standings (the winning team's total above them when it is more than one empire) and your story;
Over time is one measure at a time, picked from a menu, with a line per empire told apart by ink and dash pattern;
Battles is each empire's wars and cities taken and lost, then the list. A finished game without a record keeps the old
plate. Parity: `app/src/postgame.wasm.test.ts`, from every seat of two finished games, plus staged team, score and
Age card cases. The target line is drawn only when every team is one empire (the web's charts too). What the web phone's
page does otherwise: it says "Still standing" and names the target in the chart's caption, does not give a team's total,
has no ▲ and ▼, names the measures by icon alone, puts no numbers beside the chart (nor its hairline at the top value) and tells battles in its chart markers' words. Not yet: tabs that stay put while the page scrolls, a score-by-turn chart
for Blitz (the history has no score series; the report gives the final scores and says the score decided it), and the
desktop report's extras (map replay, eras, the statistics table). The plate says turn 203 where the chart ends at 202
(#2466).
After an online game the report opens the same way, from the finished view the host sends; its dock says Leave game, and
a host is asked before that closes the game, because the other players lose the result and the report.
Since 2026-12-23 (#2480) the standings and tallies have each people's portrait,
the story and the battles the web's emblems, and the chosen measure its icon. The rows carry the people, since an empire
that fought no war has no tally and a row's place says nothing. The measure menu's own list is the system's, words only.

As built (2026-12-21): the unit orders beyond moving (`crates/native/src/unit_orders.rs`,
`crates/client/src/unit_orders.rs`, `UnitOrders.swift`). The unit tray is one row of orbs (spec §4): at most four
orders and More. Found city (when the founder can found here) or Ranged Attack (with a target in reach) is the first orb, filled
(except the Keshig's Ranged Attack) until the game is over (a soldier's blocked Found city ranks last); then
Upgrade and Siege with their Gold, Heal with its turns, Pillage with what it pays, Explore, Auto-fire in a city, Add a
stop on a route, Fortify or Sleep, Skip turn, and Cancel order. Disband (asked first; with another order queued, the question names the order it replaces; once ordered it stays pressed
in the tray) and orders that cannot be given now, with the reason, are on the unit page that More opens (below). A waiting promotion takes the tray's
place (two perk cards, Choose bottom right; × "Decide later" puts it off for the turn, Promote brings it back). It is
also a decision (`Decision::Promotion`), before the units' orders as on the web: the turn button reads "Promote Spearman",
and it or the row in This turn opens the choice, for a unit held in a captured city too, which a tap on the map skips. A
unit that needs orders as well counts once. The advisor teaches it once. A
unit that fights only at range fires on a tap at a target in range, or from its Ranged Attack orb (the strip's
Ranged Attack confirms). Attacking an empire at Peace opens a Declare War page: the attack, its fight when War starts
now, what else the declaration brings (`rivals::action_lines`) and what it replaces, then Keep the Peace or Declare
War. War needs no contact, so the page calls an empire not met "an unknown empire".
It queues through the diplomacy path (`war_declaration`, `queue_diplomacy`), so the race shows "Declaring War";
the attack goes with it only when War starts this turn. A captured city's page has a Raze row, asked first (above
Defence when taken this turn; none for an original capital). Every refusal is the core's (`validate`), and exploring
units take their `explore_step` at End turn. The orbs show the web's own icons (`UnitAction::icon`, after
`trays/unitOrbs.ts`; #2469), and the tray and the promotion choice open with the unit's miniature, inside the tray
where the web's stands half out of its top, so it covers nothing above.
- A queued Upgrade, Siege, Disband, Pillage, Heal, Explore or Auto-fire has a row in This turn
  (`economy.rs::unit_trace`): a tap selects the unit, its × cancels the order; so do a promotion and a name
  (`veteran_trace`). The unit's counter also wears the web's order badge (#2618,
  `legatum_client::marks::order_marks`; none for a promotion or a name, as on the web).

Not yet (unit orders, UI review of #2360):
- Spec §4 parity: an occupation-locked unit's tray (the web's lock line and its one order), Promote as a filled orb
  when a promotion waits, the doomed unit's Upgrade as its filled orb, and Disband offered first while bankrupt.

As built (2026-12-21): the unit page (`crates/native/src/unit_page.rs`, `crates/client/src/unit_facts.rs`,
`NativeUnitPage.swift`), which the unit tray's More now opens in place of its pop-up. Strength, ranged strength, moves,
health and sight as figures, each with its rule and what adds up to it on a tap (the level's bonus, a missing supply, a
road's extra moves); the level and what the next one needs, the battle record, the promotions held and the ones on
offer; the next form with what it gains, its price step by step, the supply it uses, and why it can't upgrade now; the
class rule and what holds where the unit stands; its city; and the orders that did not fit the tray, with an Upgrade the
dock does not answer and a Found city it cannot give yet. The dock's button is Choose for a waiting promotion (picked
on the page's two perk cards, as in the tray), else Upgrade with its price, else Back to the map. An order given from the page is the tray's own
(`unit_order`) and puts the page away: Upgrade, Siege, Pillage and Disband show pressed in the tray; Heal, Explore and
Auto-fire move on to the next unit waiting; each keeps its row in This turn. The
figures' rules, the class, the level, the record and the notes are the web's words, checked against its TypeScript for every unit in sight but barbarians on the fixture saves (`app/src/client.wasm.test.ts`). Its miniature stands
beside its name (`unit_orders::unit_art`: its people's own figure, by kind and owner, never by a veteran's name), and
each figure, order row and its city's row has the web's icon (#2469). The upgrade says the health a
Roman unit's Castrum restores (`unit_facts::upgrade_after`). Why an upgrade or Siege is refused is the core's reason
said under that order's name (`plain_reason`: "Needs Mathematics."), not compared with the web, whose phone page puts it
in a sentence naming the order ("Upgrades to Phalangite: needs Mathematics."). Native also words its own for Gold
("Upgrade costs 60 Gold, you have 10.", web: "needs 60 Gold (…)"), for Siege's territory ("Siege can be added only in
your territory.", web: "equipped only in your own territory") and for supply (the deposit step only, without the Mine,
when you have none; no counts when all of it is in use).

As built (2026-12-22, #2560): veterans and the Keshig. A level 3 veteran of yours, a unit or an aircraft, is named on
its page (`{"m": "rename"}`, `RenameUnit`, a free action: the page stays and shows the name at once; the core's
`sanitize_unit_name` cleans it and `unit_orders::clean_unit_name` says a refusal in a sentence). The air wing page lists
the air perks held, offers a waiting promotion on the same perk cards (Choose takes the dock while one is picked; the
page stays; the held perks and the name row sit below the orders) and Disband (red, asked
first, "Keep it" the safe choice; hidden while another order is given, and refused then (a strike or rebase is chosen on purpose); once ordered Cancel order
takes it back); an aircraft with a promotion waiting is a
decision. A queued promotion, name or aircraft Disband has its row in This turn with its ×
(`economy::veteran_trace`). The Keshig's tray has Ranged Attack while a target is in reach (`unit_orders::shot_at`; never
the filled orb, since a tap on an enemy charges); once it aims, a tap on another target in reach moves the aim and a
second tap fires.

Not yet (unit page): its one-line description, the tally marks beside
the record, "No battles yet", a campaign member's section (#2362), Sparta's Retire reason, the occupation-lock line, the
open-road (Yam Relay Station) and Colonia Victrix lines, the resting-heal forecast, the sentence that a unit short of
supply fights weaker (the strength figure's tip and parts say what it loses), the Iron that a bought Siege frees on an
upgrade to a unit with Siege built in, and the page for another empire's unit.

As built (2026-12-23, #2728): the forecast (`crates/client/src/fight.rs`, `crates/native/src/fight.rs`,
`ForecastStrip.swift`, `NativeForecastWhy.swift`). An aimed attack shows what happens in the web's words, and both sides
with their picture, name and health bar with the expected loss, a city's Walls first under its owner's name for them.
"Why?" opens every number: each side's health and what took it, both strengths line by line, the whole fight when your
other attacks share a city, the lines that change the decision, and the rules. The Declare War page shows the same
card, the walled city's shot included. All of it is the core's forecast in one Rust module, which Rust tests add up
line by line and `app/src/fight.wasm.test.ts` compares with the web phone's on the fixture saves. A charge that arrives
on a later turn claims no fight. Not yet: your other attacks on a unit in the field counted together (a line says the
numbers are for this attack alone; online, at a city too), what waits on the tile after a win, what a capture does to a
rival's victory hold, and a mounted archer's shot beside its charge. Air strikes keep their own page. A War declared this
turn counts at once for taps, routes, shots and target tags (`ClientSession::planning_view`). Online, "Working out the
fight…" holds the attack until the host answers. When an aimed attack's unit or target is hidden, the map glides to them
(`ClientSession::subject`, `NativeMap::show_subject`). A target at Peace that the unit can't reach offers War alone.

As built (2026-12-21): the economy and empire orders (`crates/native/src/economy.rs`, `crates/client/src/goals.rs`
and `purchase.rs`, `NativeEconomy.swift`). The city page has Buy beside the build (its price, or why not: the
city's one purchase, the Gold after the turn's other spending, the core's own reason) and an Automate switch;
automated cities choose their builds at End turn through the web's chooser (`city_automation_orders`). The faction
goal's action is a row over the turn button (the Aztecs' New Fire, Egypt's Royal Tomb, Athens'
Share the Learning, Sparta's retiring veterans, the Celts' warbands, Russia's Scorched Earth, Sakoku), opening a
plate with what it gains and costs and the one filled button; ordered, it is a row in This turn with a ×. Pausing the
tomb and reopening the country are in the game menu. A broadcast's free
technologies are a decision ("Choose free technologies") with their own page. The Research page carries the
research goal (a later era's technology, its own list) and, once every technology is known, the Science
conversion. Byzantium buys a rival city from its tray (below). Not yet: buying items other than the current
build (the web's catalogue Buy).

As built (2026-12-23, #2729): places that are not yours to order (`crates/client/src/look.rs`, `crates/native/src/look.rs`,
`NativeLook.swift`). A tap on a rival's or teammate's city or unit opens its tray, and the next tap on the tile goes on to
what else stands there; a long press on any explored tile opens its card, with the move or attack the unit in hand
would make, and never gives an order. A rival's city shows what is seen of it and its Attack, Ranged Attack, Declare War,
Diplomacy or Byzantium's price; out of sight, only its owner and its Walls. An empire not met is "an unknown empire". The words are checked against the web's
helpers in `app/src/client.wasm.test.ts`. Not yet: a Royal Tomb still being built, what Byzantium is buying in public,
a unit's one-line description, aircraft in the taps on a tile, these trays for a seat that only watches, and a
mark for the relation.

As built (2026-12-23, #2705): the web phone's paintings on the city page and its builds (`crates/native/src/art.rs`,
`NativeArt.swift`). A production row shows its unit, building, improvement, wonder or project and its cost with the
yield's icon; the research goal's list shows the painting and headline, and the free technologies' list the painting and
everything each one gives, both without the cost. The city page pictures the build in hand, the builds after it and the
buildings standing, and writes its yields, its tiles' yields and its Gold prices as figures with icons. Rust names every
file; `crates/native/tests/fixtures/native-art.json` holds the answers for every people and is checked from both sides
(`art.rs`, `app/src/nativeArt.test.ts`). The effect, improvement and project paintings are copied at 128 px, those
something draws, and at 256 px for a technology's details. `GamePicture` is the view for any painting by its path. Not
yet (city page, against the web phone): the natural wonders a city holds.

As built (2026-12-23): the Production page (`crates/native/src/production_page.rs`, `NativeProduction.swift`), after the
web phone's city tray and build detail; it replaces the picker everywhere. What the city makes with its bar, the queue
after it (an arrow moves a build up, × removes it), then every build by kind with its cost and turns, or why it can't
start. A tap opens a build over the list: its painting, cost, turns, strength, upkeep, what it does and its tiles, with
Build filled while no build has started (idle, or a queue that has not started), or + Queue filled beside a quiet Build now. What a build does comes from the web's
words (`build_lines.json`, checked by `app/src/nativeBuilds.test.ts`). Every button offered is one the core takes: the
page checks each queue against its rules first (`Ctx::fits`). Not yet, against the web phone: Buy in a build's details,
choosing a tile on the map, comparing cities, builds kept for later, Undo, the web's short reasons, Queue all (every free
tile of an improvement, every Walls upgrade), older and newer units folded under their line, and a locked captured city's queue, which is hidden here.

As built (2026-12-23): the Research page (`crates/native/src/research_page.rs`, `NativeResearch.swift`), after the web
phone's. It replaces the research picker wherever that opened. The technology in progress with its bar (or, with nothing
queued, the research goal and what comes first), the queue in order, then the eras still to finish as lists of
technologies, the goal's row, the finished eras folded under Finished eras, and Science per turn, which unfolds to where
it comes from. A tap opens a technology over the list: its price, its date, what it needs and everything it gives, with
Research filled (first, the queue kept behind it) and + Queue; a queued one has Research first and Remove. Under a
unit are its strength, its class, the unit it upgrades from and its own notes; under a shortened rule, the whole rule
(`Benefit::notes` in `art.rs`, held to the web's words by `native-art.json`). The advisor rings the technology, then
Research. Not yet, against the web phone: a free technology chosen on this page.

As built (2026-12-21): aircraft and campaigns (`crates/client/src/air.rs`, `campaigns.rs`; `crates/native/src/air.rs`;
`NativeAir.swift`, `NativeCampaign.swift`). The city page lists its aircraft; one opens its air wing page: its
painting (also on the list rows and the aim bar), what it is doing, the targets in reach with each strike's result (a Peace target says "Declare War first"), Scout, Move to
another city (hangar room shown), Upgrade (the Biplane's Fighter or Bomber choice, Gold and supply checked), and the
filled button bottom right gives the chosen order (the best target is pre-chosen, `AirPage::best`: "Strike Surat"
beside a quiet Wait, never a target whose Air Defence stops the strike; a Fighter's is "Stay on guard", with nothing
pre-chosen; online, nothing is pre-chosen and the rows keep the map's order while the host still owes a forecast), or once it has an order "Back to the map" beside a
quiet Cancel order. Choose on the map rings the aiming
aircraft's strike range (`Marks::air`, drawn in `crates/render/src/overlay.rs` as the web's `airOverlay.ts`) and marks the
candidates; a first tap on a target shows the strike's forecast and a second (or Strike) orders it, back on the map.
Every base's banner wears the web's wing badge (`crates/render/src/pieces/`, held to the web by
`crates/render/tests/pieces.rs`), and every queued strike, recon or rebase draws a line from its base. An aircraft with a
target in reach is a decision ("Aircraft ready"). Campaigns: a unit sent at an enemy city gets Start campaign (or
Join campaign) in its tray; each running campaign rings its target city with two round rings, or zoomed out one ring hugging its seal (a native-only mark:
the web draws a campaign arrow and label instead), and a tap there selects its first unit; a member's card replaces the tray (stage track, army, the
city's health, Call off, Leave campaign); three units sent at one city from turn 100 or the Medieval era are offered
a campaign, as the one bottom surface (Start campaign, or × for Not now); at End turn (online, at Ready) the session adds the AI's orders for each campaign's members.
Not yet: aircraft Sleep and Heal (so an aircraft is a decision only while a target is in reach or a promotion waits), the ring labels and off-screen rebase pointer on the map, the campaign dispatches after a turn (city taken, stalled) and This Turn's campaign rows; the
wing's turn-answer badge on the wing badge's other shoulder (web `render.ts`, `wingMarks`); the campaign arrow and
label (web `drawCampaignArrow`); a golden case for the air rings and aim tiles (`tools/render-golden/web-marks.cjs`
into `crates/render/tests/fixtures/marks-web.txt`); `tools/render-golden/web-map.cjs` waiting for the web land to finish
painting before its dump, then every banner crop in `pieces-web-blocks.txt` regenerated (art re-check of #2362).

As built: Settings, Load an earlier turn, Save to file and Open a saved file (`NativeSettings.swift`,
`NativeSound.swift`, `NativeSaveFiles.swift`; `crates/client/src/savefile.rs`, `session.rs` `open_file`,
`earlier_turns`, `load_earlier`). Settings (title and game menu) is the web phone page less Full screen, Install,
campaigns and map animations: Sound, Effects and Music volumes, Vibration, Show the advisor and Show every step
again, in the one `NativeSettingsStore` (UserDefaults; the advisor rows act on the advisor's own memory,
`legatum.native.advisor.v1`, and tell an open game through `onAdvisor` / `onAdvisorReset`); the version line at the
foot. The native screens now play the web's sounds and music from the bundled `public/audio` and its manifest
(effects through `Feel`, battle and land sounds from `sound.rs`; the music is described below). Load an earlier turn opens a kept turn at its start, without the orders kept with it, and lists this game's kept turns (radio rows, the forecast, with a line when orders given this turn would be lost, and "Go back to turn N" in the
dock); going back opens that turn on the same campaign, so its autosave drops the turns after it, and records the
rewind in the save as the web does. Save to file writes the web's envelope as `legatum-turn-N.legatum.json` to the
share sheet; Open a saved file (the title only: it replaces a game) takes a `.json` or `.legatum` file from the document picker,
refused in the web's words when it is not a save, is damaged or has older rules; one with other human players opens
Multiplayer with it chosen to host (see the online games above). Fields of a
web save the phone does not use (rewinds, unit intros, live feedback) ride through its saves unchanged. The test
switch and Turn times stay until native is the default.

As built (2026-12-21): screenshots of the native screens (issue 2374). `mobile/ios/screens/run.sh` opens each page of `Pages.swift` and the page files beside it from a saved game in the iOS Simulator, at 320x568 and 390x844, on a Mac and in the "Screenshots of the
native screens" job of a pull request labelled `screens` (every pull request until 2026-12-23); UI reviewers judge those pictures (`mobile/README.md`). Every new native page
adds its line there. Not yet: the game menu, content below the fold on pages with no scrolled picture, larger text sizes, the goal plate, other pages without a `TourPage` line, and pages the
saved games cannot reach.

As built (2026-12-21): the turn's fights on the map. After End turn the map plays them as the web does: shots,
clashes, damage, falling units, Walls breaking, cities taken, razed and looted, air strikes and interceptions, on
the web's timings and in its order (moves and other teams' fights first, then your team's one at a time, losses first).
- What is where at each moment is a pure function of the turn's events in Rust (`crates/client/src/combat_fx/`, a
  port of `map/combatFx.ts` and `cues.ts`; parity: `app/src/combatFx.wasm.test.ts`, hand-built and real turns).
- `crates/render/src/effects/` draws it (one mesh and the lettering and aircraft as sprites) over the units and
  banners, which move, lunge, lose health and topple with it (`pieces/fx.rs`). `crates/render/tests/effects.rs`
  holds 14 moments against the web's own drawing (`tools/render-golden/effects/`). The damage figures go by where the
  frame put the units and banners (`Pieces::place_cues`), and none is drawn behind the top bar.
- `crates/native/src/playback.rs` plays it from the player's own report of the turn, so nothing out of sight is drawn.
  In an online game that is the report the host sends the seat; after a reconnect that skipped turns nothing plays.
  The camera glides only to a fight outside the middle of the part of the map the panels leave clear (Swift measures
  the top bar, the summary, the foot, the Lens sheet and the Settle key: `legatum_map_cover`; the medallions stand
  beside that middle), and arrives before its first blow. A tap or drag plays
  the rest at once and still does what it does. A pinch takes the camera, and usually plays the rest too, because its
  two fingers also drag. The first unit's focus waits for the fights; after a tap the map still goes to that unit, once
  the fights have played, if it is out of sight and still selected; a second tap before then keeps the map still.
  A fight the camera goes to is placed half a tile below that middle (less when zoomed in close), which leaves its
  figures more room under the top bar. A city, unit or Settle site the player asks to see goes to that same middle, not
  the screen's; a tap or drag on the World map still centres the point on the screen. The turn's summary, game moments, and the advisor's tip and rings wait until the fights are over or the player
  touches the map (`legatum_map_fights`); an order given while a moment waits opens it. The Lens and World map buttons
  do not end the fights; going somewhere from their sheets does, as a drag does. Reduce Motion shows the end at once, with the damage figures still and the camera jumping rather than
  gliding; the map takes the setting when it starts and whenever it changes, and turned on during the fights it ends the wait too (`NativeGame.reduceMotion`); figures not yet shown then appear only within 5 s of the fights' start. A turn that resolves before the map has shown its first units plays no fights, and its report does not wait (`Stage::set_blank`). With nothing to play, a frame does no
  effect work. A turn's lettering and aircraft are painted on their own thread as its playback starts. So are the units
  and banners around every fight the camera will go to (`Pieces::warm`), on two threads the land never uses
  (`work::spawn_first`), so a shot does not fly from a unit still being painted.
- A game opens at the web's zoom, 0.9 (a tile 32 points from middle to corner), on every screen. Before, the opening
  zoom shrank with the screen, and on phones under about 430 points wide the fights showed only as far marks (dots and
  rings). Pinching out still gives those.
- A pinch goes as close as on the web, 2.4, and as far out as 0.28, or until the whole map fits on a smaller screen
  (`ZoomLimits`). Both count points, so 2x and 3x phones zoom equally far. The land's finest paintings are 4.8 pixels
  per world pixel, so on a 3x phone the closest zoom stretches them by half, as the web does there.
- The map can't be dragged off the screen: each frame keeps the camera on it, by the web's rule
  (`Camera::keep_on_map`), whatever moved it. An edge tile can still be brought to the middle of the clear part.
- The turn's haptics and sounds (at most four, 0.12 s apart), its battle sounds on the fights' own clock, each order's
  sound and the land or sea under the map come from `crates/native/src/sound.rs`; `docs/design/haptics.md` has the
  events and what differs from the web. None of it has been heard on an iPhone yet.
- Different from the web on purpose: Cormorant 700 for the "Intercepted" slip (the web's 600 and 500) and "Razed",
  Libre Franklin 700 for looted Gold (the web uses the browser's serif for both); a draining health bar moves in steps
  of 4, since each is a painted sprite.
- Not yet: moves on a turn with no fight in it (units stand where they ended, as before), the strip that names your
  losses with "n of m" and Skip (`FightStrip.tsx`), replaying a fight from the turn report, the painted
  attack and march sprite sheets, march dust, a siege's idle smoke, the moments between fights (founding, growth,
  borders, victory points), the capture celebration (`celebrate/mapEffect.ts`) and the Map animations setting.

As built: the peoples' paintings (`NativePortraits.swift`). `PeoplePortrait` is the web phone's round portrait (40 pt in
a row, 56 pt in the people picker, 28 pt beside a deal heading; a dashed "?" for an empire not met, a random people, or
an open or closed online seat); `PeopleBanner` is the wide
strip over the New game page's "You play" card and a rival's page (the painting's top half, at most 430 pt wide,
or 260 on a phone on its side, where the web cuts 18% down, so both faces are whole in every painting). The race rows show the portrait where the rank was, and the rank moves
under the name ("2nd · War"). The pictures are the repository's 512 px paintings as JPEGs, copied by
`tools/release/native-portraits.sh` (run by `app-dist.sh`; 1.1 MB) and scaled to their place off the main thread;
`crates/native/tests/people_art.rs` fails when a people has no painting or emblem in the app. The web's phone rows show
paintings, never emblems, so these rows have none. The portrait also stands beside the deal table's two headings, the
Score ledger's name and every online seat (the room, a game's free seats and the Players page; #2463). The end's
podium and the plates that name a people have it too. Not yet: the web's portraits on the game menu, the faction
goal's plate and the free technologies page.

As built: choosing a people (#2713; `NativePeople.swift`). The picker is the web phone's roster grid (portrait, name, identity,
three across at 390 pt and two at 320; Random first, for your own seat too), and a tile opens the people's card: the large
painting, motto, two strengths, the price, the goal with its VP and Full rules in How to Play, which opens the peoples'
chapter at that people and comes back to the card. A swipe looks at the next people; only the filled button (Play as
Sparta, or Choose Sparta) chooses. The New game page's hero card carries the identity. The words are the web's:
`app/src/mobile/pregame/peopleCard.ts` serves both web screens, and `peopleCardExport.test.ts` writes it to
`app/public/guide/peoples.json`, which the app reads (refresh with `PEOPLES_WRITE=1`). Not yet: seen on a phone or
simulator; the paid lock (paid peoples are switched off everywhere today).

As built (2026-12-23): the web's icons (`crates/native/src/icons.rs`, `NativeIcons.swift`). `GameIcon(name:size:)` shows an
icon of `app/src/assets/icons`, or a people's glyph, by its web name in the text's colour. iOS 15 can't draw an SVG, so
the map's rasteriser draws the file the app already carries for the map; nothing ships twice. New native pages use it,
never an SF Symbol, for anything the web has an icon for.

As built (2026-12-21): map lenses, the world map and city alarms (`NativeMapTools.swift`; `crates/client/src/lens.rs`,
`alarms.rs`; `crates/native/src/lens.rs`, `worldmap.rs`; `crates/render/src/minimap.rs`). Two medallions on the right
edge above the turn button, hidden while a surface is at the foot (`Foot.hasSurface`: the forecast strip
or a unit's tray; the goal strip is not one, so the tools stay above it): the Lens (marked while Settle is on) and the
world map (a dot while a city of yours is under attack, red, or only has an army closing, amber, counted in its VoiceOver
value). Once the game is over the tools go and the lens is Default, so a Settle lens left on goes too. The Lens opens a short sheet in the foot's place with Default and Settle as radio rows; a
selected Settler (or a Roman veteran that can found) brings Settle by itself, unless the player chose another lens for
it, as `resolveLens`. Under Settle the map shows each scored site's wash in its band's green with a rim, the top three
ringed in ink and named by badges ("Best spot", "#2", "#3"; gilt "Best Colonia site"), Rome's Colonia sites in gilt
(`overlay.rs` `SettleMark`, the web's `drawLens` tint and labels passes, golden in `crates/render/tests/marks.rs`), and
the key (the five bands) stays on a slip above the medallions; every foot surface that leaves the sites on screen
(unit tray, campaign card, campaign offer, promotion chooser, forecast strip and look cards) carries a one-line key
instead. Aiming an aircraft hides the sites until the aim is put away; the lens stays on.
Choosing Settle keeps the sheet open; it grows to the top three as rows that move the map there, scored for the selected founder or, with none, for a stand-in Settler at
the capital, in the web's words. The world map is the web's minimap (`minimapView.ts`) painted by the renderer on the
CPU: terrain, fog, borders, units, cities and capitals, goal cities, your scouts, the map's view framed, and your
cities under attack (red ring) or with an army closing (amber, dashed), as `citiesUnderAttack` sorts them, drawn last
with a dark keyline so a ring reads by shape as well as hue, and wider round a capital's frame or a gilt goal ring so
both show (the web's `minimapView.ts` changed with it); the key names a ring's colour while one is drawn; a tap moves the
map there and closes the sheet, a drag pans under the finger (golden in `crates/render/tests/minimap.rs`). VoiceOver
offers each alarmed city and the capital as actions on the image. The badges sit where the web's would on an unbounded
screen with no units (divergence: the web also keeps them clear of tokens, the HUD and the screen's edges, and draws
them over the units; the native badges are in the overlay, under the units).

Not yet (map tools):
- The Yields overlay (the Lens's third choice on the web: yield icons per tile, from the web's yield icon art, and
  the terrain art faded a little under it).
- The terrain art fading under Settle (`terrain.ts` `setArtFade`): the native land keeps its full art under the
  lens's washes, so the washes read a little weaker on woods and hills than on the web. It needs a repaint of the
  chunks with the art faded.
- The badges' placement round tokens, the HUD and the screen's edges, and drawing them over the units (`drawLens`'s
  `unitBottoms`, `avoid` and clamps).
- Tapping a tile under Settle for why it scores as it does (the web's site card).
- Ping and a teammate's pings (only with a human teammate, in online games).
- The city alarm's plate and capture forecast (`app/src/mobile/pages/race/AlarmPlate.tsx`), the HUD's alarm chip and
  This turn's alarm row: the native screens ring the city on the world map, badge its button and draw it alarmed on
  the game map (#2618); no words there say how long it holds.
- The amber approach ring beside the gilt goal ring and orange empires: check its hue in the next minimap pass.
- An in-context check of the overlay (Settle washes, badges) over painted terrain, once composite screenshots exist.

As built (2026-12-21): the music (`crates/client/src/music.rs`, `NativeSound.swift`; parity with `feel/sound.ts` in
`app/src/music.wasm.test.ts`). The snapshot says what the music is for (War or Peace, your people, your era), and Rust
names the track, as on the web: a game opens on your people's own track, War music plays while you are at War with a
living empire (3 s crossfade each way), and a new era turns the shelf for the next track without cutting this one. A
track that ends is followed by another after 4 s of silence, never the same one while there is a choice, and a track
left for another goes on from where it was. While two tracks cross, a new choice waits and only the last one asked for is
taken, so quick turns of War and Peace never pile up tracks (the web starts a new crossfade each time). Not yet: another
people's music while you meet them, and the music giving way to a film; both come with the moments that show them.
The native playback (fades, resuming, silences, interruptions, volume) has never been run in a simulator or on a phone,
and nobody has listened to it; the above is what the code is written to do (the choice of track is tested).

As built (2026-12-22, #2584): watching a game in which every empire is AI (`crates/client/src/observer.rs` for the
playback's rules, after `observer.ts` and the web phone's `PlaybackBar.tsx`; `crates/native/src/observer.rs`,
`legatum_observer_*`; `NativeObserver.swift`). The New game page's More options has First empire: Play or Watch, as on
the web's phone; with Watch, the page says "An AI plays this empire" and "Other empires", and Start game reads "Watch AI
vs AI". The observer session has no seat and no orders. The map shows Everything (`observer_view_for`, the whole map with
no fog) or one empire's own view, published for the map under a handle of its own per perspective (a new perspective
opens on that empire's capital, with no fights carried over from another view); each turn's fights play from the events
that perspective saw. The top plaque has a leave control (asking "Stop watching?" while the game goes on: it is not
saved), the turn (on a finished game's last turn, the end line instead) and the four empires with the most VP, two to a
line, a name cut before its number; the playback bar at the foot has step back and step forward (each hidden when it
cannot act), the speed (½× to 8×, a tap steps to the next), whose eyes (a portrait, or a globe for God view, opening
Seen by) and Play or Pause, the one filled button, which becomes Back to title at the end (the top leave control then
goes). Watching, the setup lines say no team or empire is yours ("Each team plays to its own VP target.", "this game
has 8"), on the web too. Swift keeps the clock: while playing, the snapshot says how long the turn stays
(the speed's interval, or longer while its fights play; at 8× no fights are drawn), and the session plans the AI's next
turn on another thread meanwhile. The last 40 turn states are kept (the one on screen and up to 39 to step back through; each
a save in memory, where the web keeps every turn) and forward shows them again before new turns are played. Headless in `crates/native/tests/observer.rs`: the
Watch setup, the engine's own game while playing with the AI planned ahead, back and forward through the same turns,
Everything and one empire's view, and the stop at the game's end. Not yet: the fights drawn faster at 2× and 4× (the web
speeds its animations up; native turns at those speeds wait for the fights), tapping a city or unit while watching, the
turn report and game moments while watching, the clean HUD toggle and Fit world, timelapse recording, and keeping a
watched game (it is not autosaved; leaving ends it).

As built (2026-12-22, #2638, #2646): watching an online game once your empire is out of it, as the web's spectator mode does
("Watch the rest of the game"). The session stays the online game's; the seat (`ClientSession::me`) is kept apart from
the view's anchor, which is another empire's while watching through its eyes. The seat reads the host's `observer` and
`perspective` on each view and its `observer_perspectives` welcome (`seat::Watch`); `RemoteTurn::watch_status` gives
the snapshot's `online.watch`. A fallen empire's plate says Watch the rest of the game (Leave game beside it); then the game screen
is a watch screen (`NativeOnlineWatch.swift`): the turn (or the end line), the four leaders and the menu on top; the
menu is the one way out (Leave the game, or for a host, End the game for everyone) and opens the Players page; the foot
says who the turn waits for, and once the whole team, AI teammates included, is out, a globe or
portrait opens Seen by (the AI observer's page): the whole map, or one empire's view. The host answers with that
empire's view, published under a new map handle (the map opens on its capital). Watching, the map is only looked at
(a tap does nothing), the plan is empty, and only the game's end is told as a moment (read as the seat's own, whoever's
eyes). Ready goes by itself (the web's `readyObserver`) unless this phone moves the game on: once every human empire
has fallen, the first connected seat (`observerController`) has Next turn and Play or Pause, the one filled button;
playing, Ready goes once a turn has had the observer's 1x time or its fights. After One more turn past a victory nobody paces: every seat is Ready by itself, as on the web. Once the game is over the filled button
is Final standings. Headless in `crates/native/tests/online.rs`: a guest whose team is out watching through a rival's
eyes and back, a fallen guest whose teammate plays on (no choice of eyes), and every human out with the host moving
the game on. Not yet: the turn report and game moments while watching (the web's report follows the perspective),
Resolve to the end as a separate control (Play does it a turn at a time), joining a game under way only to watch (the
web has no such seat either), and the speed of Play.

As built (2026-12-22, #2556): Supply (`crates/client/src/supply.rs`, a port of `SupplyChips.tsx` and the supply half
of `resources.ts`, parity in `app/src/client.wasm.test.ts`; `crates/native/src/supply.rs`, `NativeSupply.swift`;
headless in `crates/native/tests/client_supply.rs` and `online.rs`). Under the top bar, a coin for each revealed
strategic resource (the web phone's supply rail): its painting, its spare, and the alert mark when short or missing;
VoiceOver reads the web's one line. A tap opens that supply's page, the web's supply tip: what is at work, where the
supply goes (a tap on a row shows its unit or city on the map, the next one each time), what builds in progress hold,
the shortage, the spare and what it still pays for, and each deposit by its place. With nothing supplying or using it, the page is "No Iron yet", the no-deposit line and the deposit rule (#2630). For a supply you have none of while
something waits on it (a building, unit, build or upgrade), the page says who needs it, lists what uses it, and says who holds the deposits you
have seen (or that a Levy or a lease takes it all); when there is a deposit you could take, the dock's filled Show on map goes to the
nearest one. Nothing here is an order, so online it reads the seat's own view the same way.

**The shared look (issue #2711).** All text is set in the game's own faces through `Atlas` (`Feel.swift`,
`NativeFonts.swift`), unpacked from the map's `.woff` files by `crates/native/src/fonts.rs`; Apple's font stands in only
when a file is missing. Sizes stay fixed, and the Bold Text setting takes each face but the italic a weight heavier.
Plaques, trays and buttons take the web phone's surfaces, hairline and shadow. Not yet, still in Apple's font: the saved
game's line under the title's Continue buttons and the old map test screen (after #2622); the city page's growth line, its
build's name, "Building nothing", Walls, Health and each breakdown's total (`NativeCity.swift`), and the names on
the goal plate's city rows and the Buy rows (`NativeEconomy.swift`), all
after #2706; and the system's own menus and dialogs, which always use it.

## Phase 3. Web and desktop use the Rust map

- The renderer compiled to WebAssembly (WebGPU, WebGL2 fallback) replaces the TypeScript map; React panels stay.
- Exit: the TypeScript map (`app/src/map/`) is deleted, the UI reviewer passes, frame times no worse than today.

### First step: the painted map behind `?rustmap=1` (issue 2375)

As built:

- `crates/painted-map-web` puts `crates/render` on an `OffscreenCanvas` with WebGPU, or WebGL2 where there is none
  (`?rustmap=webgl2` forces it). `app/src/rustmap/` runs it in a worker in place of `MapCanvas`: it draws the seat's
  filtered `PlayerView`, follows new views, pans and zooms. A new seat, game or observer perspective gets a new
  worker, so nothing painted for one player can show to the next. If it cannot run, the ordinary map comes back: its
  program files do not arrive, its worker goes silent for 20 seconds before the first whole picture, the canvas keeps
  refusing frames, or the browser takes the graphics device away. (While the program itself downloads, the limit is two
  minutes.)
- `scripts/build-rustmap.sh` makes the package (`app/src/rustmap-pkg`, git-ignored). It is opt-in: CI and the deploy
  do not build it, and without it the flag shows the ordinary map. Without the flag the page downloads nothing of it
  (`app/e2e/turn-flow.spec.ts`), and Lockdown Mode keeps the TypeScript map.
- In `crates/render`, art is read through `files.rs` and background painting goes through `work.rs`. Natively both are
  the disk and the threads they were. In the browser the worker supplies the files, decoded as they are first painted,
  and paints waiting chunks between frames.
- It takes the map's orders (#2558). A click or tap selects (the ordinary map's cycle through a tile). With a unit in
  hand the worker draws its reach, the route to the hovered tile, to a tapped tile waiting for its second tap, or to
  where its order sends it, and the other units' order lines. A tap previews and a second tap orders; a right-click,
  or a click in move or ranged mode, orders at once; a ranged unit shoots what it can hit. What a tap does and the
  marks come from `legatum_client::map_tap` and `legatum_client::marks`, which the iPhone's session now uses too, so
  the route drawn is the route ordered. The page carries the answer out with the ordinary map's commands (their
  refusals, the War question). Its wrapper carries `data-game-map`, so the advisor's ring finds tiles on it, barbarian camps
  wear their dashed hex, and a city's banner fades over a unit behind it
  (`bannerUnitOverlapAlpha`, now in `crates/render`). On the iPhone, as on any touch screen, it fades only over the
  selected unit: the session publishes what is in hand beside its marks (`session::focus`).
- It takes the ordinary map's other inputs (issue 2613): the tile under the mouse is outlined (ringed in the player's
  colour where a click selects) with MapCanvas's cursors, and hovering shows the tile card or, with a unit in hand, the
  forecast card over an enemy; a long press opens the tile's card, a double tap zooms, a route dragged from the unit is drawn and
  ordered on release, Shift+right-click adds a stop and holding Shift plans from the end of the route (the marks come
  from `legatum_client::marks`, `Pointer::drag` and `Pointer::stops`), and the arrow keys and WASD pan. A first tap
  opens the touch card. The cards are MapCanvas's own (`app/src/map/MapCards.tsx`, shared by both maps), and the
  waiting tap and open card live in one store (`app/src/map/mapTouch.ts`). The wrapper takes keyboard focus
  (`tabIndex={0}`, `role="application"`), so the game's keys work on it.
- Tile pickers, aircraft and campaigns (#2616). A tap or click takes a picker's pick first (`tilePickers.ts`
  `pickerClick`, as the ordinary map's `clickHex`): a wonder's site, a terrain improvement's tile, a tile to buy, a
  selected city's improvable tile, an aircraft's strike, recon or rebase target. The page works the pickers' tiles out
  with the ordinary map's own functions (`improveOverlayFor`, `placeSitesFor` and `placeOverlayFor`, `queuedBuysFor`)
  and the worker draws them (`legatum_render::overlay::Pickers`): the lit tiles, the hovered one, the dimmed map and
  Gold prices while buying, purchases queued, and the phone's confirm mark. A selected city or aircraft draws its
  hangar's rings with their labels and the open picker's targets, the aircraft's selection mark on its base, and
  queued strikes, recons and rebases a line from the base, strikes and recons also a reticle or ring on the target;
  each running campaign shows as an arrow (below). The iPhone shares the order lines (`legatum_client::air::air_order_line`)
  and rings each campaign's target (`campaigns::campaign_targets`); the web's rings and picker tiles come from `air::{air_overlay, picker_tiles}`, and the
  iPhone keeps its own `air_marks`.
- It draws the turn's marks on the units and banners (#2618), worked out in `legatum_client::marks` for the iPhone
  too: each own unit's order badge (`pendingMarksFor`, a failing order's included), the ▲/▼ strength cue on the
  enemies the selected military unit could attack, the phone's target tags (the page works them out from the
  forecasts and hands them to the worker; the iPhone's session from its own; an online game on the iPhone shows none yet), the selected unit's queued shot as an
  outline on its target (the ordinary map outlines it only in ranged mode, with every other target), lines to the other units' standing destinations and none for an order that will fail, the
  padlock of a unit held in place, and a city under attack drawn alarmed (wide bar, ring, crossed-swords badge; at
  both zooms). A banner faded over a unit keeps its bar and alarm at least 78% opaque: they are pieces of their own.
  The target tags go over the marks above the pieces (next).
- Marks over the pieces (#2671). The renderer has a second overlay layer drawn after the units and banners and before
  the fights (`Overlay::top`, `MapRenderer::set_top_mesh` and `set_top_sprites`): the hovered improvement or placement
  tile, the confirm mark, the Gold prices, queued purchases, the strike and recon reticles and, on the web, the open air
  picker's targets (`AirMarks::raised`; the iPhone draws its own under). The rings' labels are placed on screen each
  frame (`Overlay::ring_labels`, after `airLabelLayout`): the first bearing on screen clear of the base and the banners
  just drawn (`Pieces::banner_covers`) and the page's panels (the worker's `avoid` message, sampled as `MapCanvas`
  samples them, but with the seat bar by its drawn children), else the nearest clear spot. A campaign is the ordinary map's hatched arrow from
  its army to its city, named, with its stage on a tag (`campaigns::campaign_arrows`, `drawCampaignArrow`); the iPhone
  keeps its ring. The hangar's badge wears the wing's answer this turn, as the ordinary map's does (`wingMarksFor`
  works it out on the page, the worker paints its icon); the selected aircraft stands on its base among the tile's
  units (`air::aircraft_as_unit`, `Pieces::set_air`). The hover and forecast cards keep clear of the city banners as
  the worker last drew them (its `banners` message), and a lit picker tile or air target, where a click picks, gets no
  select ring (`Marks::picks`).
- Polish (#2702). The map knows a touch screen before its first touch (`(pointer: coarse)`, as the ordinary map's
  banners do), so the first frame on a phone fades a banner only over the selected unit. A ring's label with no clear
  bearing tries every 15 degrees, on the ring and a half or whole tile inside and outside it, then takes the clear spot
  on screen nearest the ring, never a far corner (`label_spot`). The hover and tile cards keep off the tiles where a
  click picks (the worker's `picks` message, `Marks::pick_tiles`; `placeCard`'s `picks`, each weighing less than a
  banner, and with them the card's distance from its tile counts, so it stays by its tile; at 1000x600, where panels leave no room beside a tile, it can stand 130 to 270 px off). The panels the
  cards and labels keep clear of take the seat bar by its drawn children, not its whole column.
- What stands around the map (#2684): the ordinary map's minimap, lens bar and compass rose, and the Settle lens's
  site card (placed beside the hex as on MapCanvas, `map/settleInspector.ts`) and blocked-site note on hover. Both maps
  take the lens bar and the card's words from one place (`map/MapLensBar.tsx`), and place the compass with
  `map/compass.ts`. The minimap reads and moves the Rust map's camera through
  `map/camera.ts`, as MapCanvas's. The page scores the Settle lens's sites as before (`useMapLens`, for the bar's top
  three and the card) and hands them to the worker as `SettleMark`s, which `crates/render` washes and badges as it does
  on the iPhone. The Yields overlay's icons are `crates/render/src/yields.rs` (`yieldIcons.ts`), over the tiles of
  `legatum_client::lens::yield_tiles` (`buildOverlayTiles`), which the iPhone can take up. The advisor's tile ring
  counts only the map's own surface as the map (`Advisor.tsx` `onMapSurface`), so it no longer lands on a card standing
  in the Rust map's wrapper; its "Lens, then Yields" finds the bar.
- Checked by hand with `app/e2e-hosted/rustmap.spec.ts` under the hosted security headers, on WebGL2 (it covers the
  hover and forecast cards, the touch card on a first tap, long press, double tap, a dragged route, a Shift stop and
  keyboard focus, the lens bar with Settle and Yields, the Settle site card and blocked-site note, and the minimap's
  click and drag; `LEGATUM_SHOTS=<folder>` also saves the cards, and the minimap, lens bar and lenses, on both maps at
  1000x600 and 1440x900, the lenses also in the phone shell at 390x844); the current code
  is not proven on WebGPU. `tools/perf/rustmap-frames.cjs` times it against the TypeScript map on a Mac; there are no
  valid frame times yet.

Not yet:

- The pips at a route's Shift stops, first: the Rust map draws none, and a stop kept on a one-tile move (#2687) is
  hard to see without them.
- Map inputs still the ordinary map's only: the armed Ping's ghost ring, and a Safari trackpad pinch (`gesturestart`).
- The lenses, not yet as the ordinary map: neither Settle nor Yields fades the terrain art (`artFadeFor`), and Settle's
  badges do not
  keep clear of the panels (`lensAvoid`), the yield icons or the units. A yield cluster does not step aside for a
  neighbouring town or banner (`clusterOffset`), draws over the resource medallions and the route lines rather than under
  them, and a natural wonder's "+25%" never folds into it (its pill always shows). The compass keeps clear of the panels
  but not of the map's names, which the worker draws. The iPhone draws no yields yet.
- More from the UI and advisor reviews of #2685: the Rust map's opening camera at 1000x600 sits about 68 px west of
  the ordinary map's; the
  forecast card does not step clear of `.minimap`; the inspected Settle hex has no outline on either map; and the
  advisor's "Click Lens, then turn on Yields." names a Lens button that is not there when the bar is docked on the
  minimap (both maps).
- The cards' words still come from the TypeScript planner (`path.ts`), which now plans exactly as
  `legatum_client::route` does (#2687: enemy reach, friends sure to clear, exact routes and Shift legs; proven on the
  fixture saves by `app/src/client.wasm.test.ts`; a stop added to a one-tile move keeps that tile everywhere). Three
  inputs still differ, so the card can disagree with the route drawn: a War declared this turn (the card plans on the
  view with it in force, and so does the worker with no tap or drag, for a queued or hovered route (#2779); the order,
  and the worker during a tap or drag, plan on the plain view, as `commands.ts::moveSelected` does), a queued
  promotion's extra move (the card splits turns with `turnMaxMoves`), and a tap or drag on a queued route's own
  destination (the card shows the queued tiles; the map draws what confirming would order).
- A hovered rebase city off the screen gets no plate at its edge; buying a tile does not dim beyond the map's edge.
  Rebase targets and the web Rust map's strike and recon reticles do not yet leave out orders the engine refused.
- From the UI and advisor reviews of #2614, before the default flips:
  - The card's turn count comes from `path.ts` and can disagree with the route drawn in the cases above.
- The route planner is one (#2687): the Rust map and the iPhone plan with `legatum_client::route` and the web's
  options (`RouteOptions::player()`, `RouteOptions::leg`), and `path.ts` is kept as its TypeScript twin under the parity
  test until the ordinary map is deleted. A queued attack on a War declared this turn is drawn with the War in force
  (#2779), but hovering a new target of that War still reads it as at Peace (no attack preview; the ordinary map
  shows one).
- Animation (the iPhone's combat and capture effects, #2381, are not played here yet).
- What the native map also lacks: the marks still to port under Phase 1c.
- What the ordinary map draws for a selected unit that this one does not yet: ranged mode's wash on the tiles it can
  shoot, the mark on a tile no route reaches, the route's risk mark, and the faded
  route and red cue of a unit city fire will destroy. The target tags keep clear of city banners but not yet of the
  phone shell's floating chrome (`tagKeepOut`).
- The selection ring is not lifted with a unit drawn raised behind a banner: the token rises, its ring stays on the
  tile (UI review of #2619).
- The siege ring is drawn still, as the ordinary map draws it under reduced motion; its breathing must be ported
  before the Rust map becomes the default.
- Zoomed out, a besieged city's siege badge covers the first letter of its name, on both maps (art review of #2619):
  fix them together.
- Names and resource medallions are painted into the chunks, so between two chunk levels they shrink a little (at zoom
  1.8 a medallion is three quarters of the TypeScript map's size). The TypeScript map keeps their size at every zoom.
- The opening view is centred on the whole window; the TypeScript map allows for the panels around it.
- Painting on a second worker: a chunk painted while the map moves holds up that frame.
- Building it in CI and the deploy, with its crates in the third-party notices.
- One browser adapter: `crates/map-web` (`?map3d=1` in a build with `LEGATUM_WEB_MAP=1`, #2399) opens its own WebGPU
  canvas for the 3D terrain. The two stay apart while both are tests: that one draws on the page's thread under the
  TypeScript map, this one in a worker in its place. Whoever makes either of them the map players get folds the two together.

## Later

Android: Kotlin screens around the same Rust map and engine.
