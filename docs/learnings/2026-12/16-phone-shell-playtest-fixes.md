# Phone shell: what the first playtest broke, and why

**Date:** 2026-12-16 (issue 2016, pull request 2017)

- **A bridged sheet must not outrank a held card.** The old phone layout drew This Turn's sheet at z-index 7, under a held card (a new technology's card is 12). The shell draws it at 21, so the turn report covered the card's Choose research. `useCelebration().holding` is true only for the first card of a turn's story; a held card that comes second needs `heldMoment(active)` as well (`mobile/legacy.tsx`).
- **Anything that floats over the map is an obstacle for the map's glide.** After a tap preview the map glides so the tapped tile clears its card and every `hudObstacles` box (`MapCanvas.tsx`). The advisor's line stood just above the tile card, so a tile well clear of the card still moved, and a second tap at the same place hit its neighbour. Two parts: the line hides while the tile card is up, and in the shell a second tap within 16 px of the first confirms the preview when the map has moved since (`map/tapOrders.ts::retapsPreview`).
- **The advisor's tile jump and the map's selection reveal fight.** `AdvisorRing` jumps the map to a marked tile that is off screen or covered; 420 ms after a selection `MapCanvas` nudges the selected unit until it is a tile and 20 px from every edge. A jump that leaves the unit closer to an edge than that is undone. `ui/Advisor.tsx::tileJump` frames the unit and the tile together only when both get that room; at 320 px a move of four tiles does not fit (224 px between centres, 215 allowed), so there the unit still leaves the screen.
- **`[data-tip-static]` is 44 px tall on touch.** The global coarse-pointer rule gives every static tip a 44 px minimum, which made the unit tray's stat row 44 px instead of 24 and the tray 176 px instead of the spec's 156. A stat keeps its tap height with a `::before`, like the plaques.
- **Clear map with a unit selected** (Switzerland, seed 424242, turn 1, Scout; union of chrome boxes): 62.5% → 65.7% at 390×664 and 54.7% → 58.7% at 320×568, from the 156 px tray and from carrying the advisor's line inside the tray. The map tools now stand above the advisor's line by its measured height (`--m-hint`, published by `MobileShell`), so a two-line lesson no longer runs under the Map button.
- **Still open:** the map's tile card with a combat forecast leaves 51% clear map at both sizes (floor 65%) and scrolls its list above the button; the shell only fades the cut edge. Increment 3 replaces that card with the forecast strip.

## Second playtest (Egypt) and the shell's e2e

- A `<dialog>` opened with `showModal()` scrolls its own first focus into view, so a confirm taller than the phone opened at its buttons, under the question. `focus({ preventScroll: true })` afterwards does not undo that; set the dialog's `scrollTop` to 0 after `showModal()` (`GoalActions.tsx`).
- A confirm that lists what each city is building must read this turn's orders (`effectiveProduction`), not `detail.producing`: the view only changes when the turn resolves, so a build picked this turn was missing and a cleared one still showed.
- `app/e2e/mobile-shell.spec.ts` measures clear map as the union of the chrome's boxes on a 2 px grid. The game opens turn 1 with the city selected, so wait on the store's turn, not on a shell control that the city sheet hides. While the map's tile card is up the advisor's line is hidden by design, so the advisor walk confirms on the card.
- This container's Playwright does not match the one `app/package.json` pins: run e2e with `launchOptions.executablePath` set to `/opt/pw-browsers/chromium` (a local config that spreads `playwright.config.ts`), and build the bindings with `cargo build --target wasm32-unknown-unknown --profile wasm-playtest` plus `wasm-bindgen --target web` when `wasm-pack` is not installed.

## Advisor review of the shell

- The advisor's scroll-to-target ran on two timers (150 and 600 ms). On a slow load the city sheet had not slid in yet, so a build card further along its sideways row never got a ring. The ring's frame loop now tries again (at most six times, 500 ms apart) while a control has no ring.
- The shell measured the bottom surface on DOM mutations only. A sheet slides in by transform, which reports no mutation, so the height was read mid-slide and the advisor's line sat 14 px under the sheet. It is measured again on `transitionend` and `animationend`.
- An e2e that closes any step without a ring with "Not now" hides a missing ring. A step whose text says "highlighted" or "marked" must have one.
- Tray orbs are found by `data-advisor-action`, not by label; what has no orb falls back to More, and `stepInstruction` rewrites the line to match.
- The story lane (`--story-top`) and the supply rail start at the same height, and the rail's z-index is higher: a moment card's art was under the Reserve plaque. The rail hides while the lane holds a card.

## Peer review of the shell

- Two things that float from the same corner need one owner for the corner. The alarm chip and a faction's readout (the Swiss Reserve, Egypt's Tomb) both started at the rail's top left, and the alarm, drawn later, took the readout's taps. The alarm now drops a row when the rail has a readout (`mobile.css`, `:has(.m-extras > *)`), and `mobile-shell.spec.ts` hit-tests both.
- A clear-map measure counts only what its selector lists. The faction readout (`.m-extras .stat` has no `.m-fl`) and the tray's miniature, which stands 30 px above the tray, were missing; with them a selected Scout leaves about 2 to 3 points less clear map.
- An advisor instruction is checked against the surface that is mounted, by the words on its buttons. The tray says Shoot and Skip turn where the old card says Ranged Attack and Skip this turn, and it has no Move button at all (the tiles are the control), so "Tap Move or attack, then tap the city" named nothing a player could see. The test mounts the real `UnitTray` and reads its orbs.
- An order from a unit's full card that waits for a tile (Move, Ranged Attack) left the card up over the map. The shell puts the card away when the map starts aiming, so the tray's one aiming line is the bottom surface.
- A canonical verdict comment must not carry the word FAIL in its findings: `check.py --pr-comments` reads it as the verdict. Keep the history of earlier failed heads in a separate comment.
- The old unit card drops its Move button when an upgrade or Siege leads it (`movePrimary`), because a mouse right-clicks and the old phone layout taps the tile. The shell's tray has no Move orb, so there the full card keeps Move whenever the unit may move; otherwise "Tap More, then Move or attack" led to a card without the button.
