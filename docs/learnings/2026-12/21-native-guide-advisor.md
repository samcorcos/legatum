# Native How to Play and advisor: one Guide source, the advisor's choice in Rust

Date: 2026-12-21 (`app/src/ui/guideExport.ts`, `app/public/guide/phone.json`, `crates/client/src/advisor.rs`,
`crates/native/src/session.rs`, `crates/render/src/overlay.rs`, `NativeGuide.swift`, `NativeAdvisor.swift`; tests in
`app/src/ui/guideExport.test.tsx`, `crates/client/src/tests/advisor.rs`, `crates/native/tests/advisor.rs`).

- **Share the Guide as rendered text, not as a second copy.** The Guide's prose lives in JSX (`GuideContent.tsx`,
  with phone and touch branches). Rendering it to static markup with `phone` set and `matchMedia` mocked to a coarse
  pointer, then walking the DOM into plain blocks (heading, paragraph, list item, term, quote, table row; bold as
  `**`), gives SwiftUI the exact web phone wording. The file is checked in so the app needs no JS at run time, and
  a vitest test fails when it drifts (`GUIDE_WRITE=1 npx vitest run src/ui/guideExport.test.tsx` refreshes it).
  Anyone editing the Guide must refresh it in the same change. The vitest run needs the wasm package
  (`setupWasm.ts`); a worktree without one can copy `app/src/wasm-pkg` from a checkout that has it.
- **Native wording goes through a `native` flag, never the JSON.** The web phone layout reads the same `phone`
  lines, so where the native screens differ (the turn button instead of Next and This Turn, research as a list, a
  city's page from the map) `GuideContent.tsx` takes `native` (only the export passes it) and branches there.
  Lines about screens native has not built (This Turn, queues, supply) are replaced by
  a line that points at the classic screens, or left out. The guard test bans UI nouns as well as control names
  (key hints, "panel", "chip", "tooltip", "side card", "unit rotation", "Hangar line"): wrong facts hid behind words
  the first guard did not list.
- **The advisor's choice is Rust; the wording is for taps.** `crates/client/src/advisor.rs` ports the core of
  `advisorSuggestion` (lessons, build, research, moves and shots, the tray's Found city, Fortify or Sleep, Skip turn,
  Heal, Upgrade and Explore, End turn, three turns of practice) against native controls. Each step names a target (a
  tile, or a control such as `turn`, `changeProduction`, `research`, `menu`, a tray orb's key, `confirm`, or a
  picker row by item). The session turns that into a gilt ring on the map and a row index, and rewrites a step whose
  orb is under More ("Tap More, then Explore."); Swift rings the matching control. Strategy tips, discovery lessons,
  the new-era card and the economy orders are not ported (`docs/design/advisor-discovery.md`, Native screens).
- **Plan off the main thread, keep the brain.** The advisor follows a Hard AI plan for the player's seat
  (`legatum_wasm::advisor_brain`, shared with the web). The native session runs it on a background thread that
  takes the boxed `Brain` (it is `Send`) and returns it, so the brain's memory carries across turns. Snapshots say
  `advisor_pending` and Swift polls once while a plan is still running.
- **A tap on the selected unit's own tile must cycle, and the advisor counts the taps.** "Tap Bern." did nothing
  while Bern's garrison was selected, because a tap with no pointer intent on the selected tile was ignored. The
  cycle now lives in `legatum_client::cycle` (the web's `tileCycle`: military units first, then the rest, then the
  city; a lone unit stays selected), and both the session's taps and the advisor's "Tap Bern twice." / "Tap Bern
  again." read it.
- **A poll must not clear what the player was told.** Swift polls with `snapshot` while the advisor's plan runs; the
  session cleared its refusal notice on every request, so a refusal flashed and vanished. `snapshot` now leaves it.
- **A one-line tip needs short steps.** Spec §6 caps the tip at 8 words, so every step instruction is written to fit
  ("Tap the menu, then Turn report.", "Get 10 VP and hold them 10 turns.") and the 12-turn walk asserts it; the
  reason goes to VoiceOver's hint (the line has no body: a tap on it does nothing).
- **SwiftUI cannot draw the heraldry SVGs.** The seal comes from Rust: `legatum_client_seal` rasterises
  `heraldry/glyph-<people>.svg` (as the map's banners do) into a white PNG that Swift tints. Where the ringed tile
  sits on screen comes from `legatum_map_place`, checked on each display refresh, so the tip moves under the top bar
  when the tile is in the lower third.
- **Some moves can't be taught by taps.** A plan that moves onto a tile holding your own unit has no Move intent
  there, so the advisor gives the plain "Give your X an order" step instead of a two-tap move.
- **Swift must not reuse a top-level type name across files.** All the new types carry `Guide` or `Advisor`
  prefixes; check with the duplicate-name grep before each push, because Linux cannot compile Swift.

- CI runs the Rust tests with nextest on fast runners: a test that reads `advisor_pending` right after
  `advisor_on` failed there because the background plan had already finished (local `cargo test` always saw it
  pending). Assert "pending or present", or `wait_for_advice` first; never assert the plan is still running.
- Settings (#2352) and the session share one stored memory (`legatum.native.advisor.v1`); Settings may write a
  partial object (`{"enabled": false}`), which `AdvisorMemory`'s `#[serde(default)]` fills in.
- When a lane lands a native control the advisor names (#2360's tray: Explore, "Fortify" for military units,
  "Skip turn"), the advisor's step wording and its ring follow in the same change: the ring is keyed by the orb's
  key (`found`, `sleep`, `explore`), so a renamed or new orb needs a matching `Control`.
- The tray's Fortify/Sleep label follows the web's `canUnitFortify` (`legatum_client::advisor::can_fortify`), not
  `unit.military`: a Scout or a unit at sea only sleeps. The docs review caught the Guide and the tray disagreeing;
  the label, the advisor's cards and the Guide now share the one rule (`a_scout_and_a_unit_at_sea_sleep_as_their_tray_says`).
- Each review round found more false native Guide lines because the guard only caught words someone had listed. What
  worked: a read of every native sentence holding breakdown, card, alarm, fills, lists, shows or opens, checked against
  the Swift and session code (a world wonder's tile, for example, could not be chosen on native
  until #2538). A parity PR (deals #2389, moments #2355, the build list #2538) also turns "is in the classic
  screens" lines false; recheck them at each merge. Check the web Guide stays byte-identical by rendering master's
  `GuideContent.tsx` beside the branch's for every `phone`/touch combination.
- The phone saves `advisor_memory` from every snapshot, so a new session must get the kept memory before its first one, or its blank memory wipes what the player learned: `NativeGame.swift::adopt` and `adoptOnline` both send it first. (2026-12-22, #2354, #2498)
- Online the advisor differs from a solo game: the turn button reads Ready, not End turn (`AdvisorInput::online`); once Ready it reads Keep planning, so nothing may ring it (`session.rs::advice_now`); a seat that joins mid-turn needs a plan at once (`ClientSession::remote`) and has no Turn report in its menu yet (`AdvisorInput::has_report`); and a turn can end on the timer, so only a tapped Ready counts as practice (`RemoteTurn::readied`). (2026-12-22, advisor reviews of #2354 and #2593; done in #2498)
- Since #2378 the native turn report has the web's line for every event, but `crates/native/src/report.rs` still leaves some out: moves, a teammate's lines, most of a rival's own news, and the separate battles of a siege. Check a Guide line that says "the turn report says" against what that file keeps. The bombardment population notches and siege gear are web-only marks. (2026-12-22, #2354)
- With the Settle lens on, the top three sites are ringed too, and a Roman veteran brings gold Colonia rings: the advisor's step names its own mark by what it is, "the tile the advisor rings", never by a colour (`crates/client/src/advisor.rs`). One mark, one colour word. (2026-12-22, #2354)
- A public fact in the player view is not proof the native screens show it: the web's "every empire is told who paid" and "every empire sees the tomb's work" rest on web notices that the native report and moments lack. Walk the native Guide one block at a time with a file:line for each claim, and cut what has none. (2026-12-22, UI review of #2354 r7)
- The Settle lens's strategic count is within `WORK_RADIUS` (3) tiles and skips deposits a rival owns (`crates/core/src/settlement.rs::site_strategic`); the web Guide had said "within two tiles". (2026-12-22, #2354)
