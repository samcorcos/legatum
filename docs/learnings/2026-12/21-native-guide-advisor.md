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
- **The web phone wording names web controls.** Some Guide lines mention This Turn, the Victory race and Next; the
  native app's names differ in places. Fix that in `GuideContent.tsx` (its phone branch), never in the JSON.
- **The advisor's choice is Rust; the wording is for taps.** `crates/client/src/advisor.rs` ports the core of
  `advisorSuggestion` (lessons, build, research, moves, Found, Sleep, End turn, three turns of practice) against
  native controls. Each step names a target (a tile, or a control such as `turn`, `changeProduction`, `research`,
  `menu`, `found`, `sleep`, `confirm`, or a picker row by item). The session turns that into a gilt ring on the map
  and a row index; Swift rings the matching control. Strategy tips, discovery lessons, the new-era card, ranged
  attacks, pillage, promotions and automation are not ported.
- **Plan off the main thread, keep the brain.** The advisor follows a Hard AI plan for the player's seat
  (`legatum_wasm::advisor_brain`, shared with the web). The native session runs it on a background thread that
  takes the boxed `Brain` (it is `Send`) and returns it, so the brain's memory carries across turns. Snapshots say
  `advisor_pending` and Swift polls once while a plan is still running.
- **A tap on the selected unit's own tile must cycle.** "Tap Bern." did nothing while Bern's garrison was selected,
  because a tap with no pointer intent on the selected tile was ignored. `select_at` now cycles units, then the
  city, like the web's tile cycle.
- **Some moves can't be taught by taps.** A plan that moves onto a tile holding your own unit has no Move intent
  there, so the advisor gives the plain "Give your X an order" step instead of a two-tap move.
- **Swift must not reuse a top-level type name across files.** All the new types carry `Guide` or `Advisor`
  prefixes; check with the duplicate-name grep before each push, because Linux cannot compile Swift.
