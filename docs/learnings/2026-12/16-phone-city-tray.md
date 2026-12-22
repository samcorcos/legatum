# The phone city tray: what tripped it up

**Date:** 2026-12-16 (issue 2060)

- `touch.css` gives every `button` under a coarse pointer a 44 px minimum (`:root :is(button, …)`, specificity 0,3,1). A compact control in a tray (the queue row's ×, the City link, a card) grows to 44 px unless its own rule beats that selector; such a rule needs `:root:root .m-… .m-…` (two classes, 0,4,0; with one class it is 0,3,0 and loses). Keep the 44 px tap area with a `::before`. Measure the tray in Playwright with `isMobile: true`: a desktop viewport never applies the rule.
- The kit's `.m-st::before` (the stat's tap area, `inset: -10px -4px`) is positioned from the nearest positioned ancestor. `.m-tray .m-st` is `position: relative`, but a stat outside a tray (the city page's yields row) is not, so its `::before` covered the whole sheet and every tap opened the yield tip. A stat reused outside a tray needs its own `position: relative` (`city.css`, `.m-cstat`).
- A wonder's tile pick on the map (`map/tilePickers.ts::pickerClick`) only sets `place.pick`; the city's panel turns it into an order. The shell's city surface has to do the same (`trays/useCityOrders.ts`), and only once: `CitySurface` owns the hook and hands it to the tray, the detail and the page, because two mounted copies would each order the pick.
- Build after a choice moves to the next decision, as the old panel did; on turn 1 that is Research, which opens over the map. Tests that build and then look at the city again close Research first.
- The old layout (web without `?mobile=1`) still uses `PhoneNextBuild`, `phoneCitySheet.css` and `phoneBuildTray.css`, so they stay until that layout goes; the advisor's pick moved to `app/src/cityBuildPick.ts` so both layouts ring the same card.
- Two desktop-size failures here are not this branch's: `e2e/build-card-summary.spec.ts` (modern list, 1000×600) fails the same on the base commit (it wants 40% of the 39 summaries on one line and gets 15), and the desktop `yield-icons` tests fail where the network blocks `cinematics.playlegatum.com` (a first-contact video's failed load is a console error).

## Review round 1 (PR 2061)

- An older sheet rendered inside a phone host is not styled by rules written for `.m-shell > .phone-sheet`: the city page's Full city sheet mounts in `.m-city-host` (`display: contents`), so it lost its foot placement and docked under the top bar, where its grip opened the Score ledger. Every such selector (`legacy.css`, `MobileShell` tops, `MapCanvas` hud obstacles) needs the host's child too.
- Escape while the Full city sheet is up reached the map's Escape (`gameKeyHandler.ts`, which deselects): the page it replaced carried `data-game-overlay`, the sheet does not, so `gameplayKeyAllowed` let the map handle it. A sheet that takes Escape listens in the capture phase and stops it.
- A tray's height has to be checked with the advisor on: its line sits in the tray's foot (`--m-hint`), adding about 40 px. Tests with the advisor off measured 223 px where players saw 267 px. The tallest states are turn 1 with a build, a queue and the advisor's line, and a late city with a two-line card name.
- The `sideways()` text check has to look at vertical clipping too: a `-webkit-line-clamp` name ("Upgrade Alpine…") overflows in height, not width.
- A save from before Castle became Walls upgrades can hold `Castle` in a city's queue. Adding to that queue sends the whole queue, which the core refuses ("can't build Castle: build Upgrade Walls instead"), and the error toast covers the tray's head. Not fixed here.
