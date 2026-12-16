# The phone map canvas is already full-bleed; only the chrome is in the way

**Date:** 2026-12-15 (issue 2008, phone-native design)

- On a phone the map `<canvas>` already covers the whole viewport: at 390×664 its rectangle is `0,0,390,664`, and at 320×568 it is `0,0,320,568`. The top bar, resource strip, advisor card, sheets and dock are drawn over it. A phone redesign that removes those bars needs no renderer or viewport change; it only has to keep the selection clear of whatever floats.
- A clean, HUD-free capture of the live map takes one injected style: `body *:not(canvas):not(:has(canvas)){visibility:hidden!important}`. City banners, unit roundels and selection rings are all canvas-drawn and stay. `docs/design/phone-native/prototype/maps/` was made this way from `app/e2e/saves/` at 2x.
- How deep the desktop adaptation runs, counted the same day: 73 `max-width: 699px` blocks in 27 CSS files, 11 `phone*.css` files (2,588 lines), and 35 components that branch on `usePhoneLayout()`.
- A static HTML mock that masks the game's `currentColor` SVG icons (`mask: url(...)`) must be served over HTTP. Opened as a `file://` page, Chromium blocks the mask images and every icon is blank.
