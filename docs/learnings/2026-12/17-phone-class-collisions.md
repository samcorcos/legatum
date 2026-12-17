# A phone surface's class can be reshaped by any stylesheet in the bundle

**Date:** 2026-12-17

Issue 2139 (phone moments and held dialogs) hit two class collisions. Neither showed up in a vitest, and the e2e checks for visible, one primary and nothing under 12 px all passed:

- The VP-scored plate was given `className="vp"`. The old race panel's global `.game .vp { top; width }` and `.vp { position: absolute; max-height; … }` rules (specificity 0,2,0, `styles.css`) beat `.m-plate { position: fixed; inset: 0 }` (0,1,0). The plate rendered as a 374×211 box under the top row. It showed only in the screenshot, and at first it looked like the map still rasterizing.
- `moments.css` styled the game report as `.m-rp-*`, the same prefix the Research page uses. That did nothing while `moments.css` loaded only with the lane's lazy chunk. Once the shell imported the Pay plate, `moments.css` joined the shell's chunk, and the report's `.m-rp-body { margin: 0 -14px }` pushed the free-technology cards to the screen edges. The report's classes are now `.m-gr-*`.

What to do:

- CSS in this app is global no matter which chunk loads it. A lazy import only delays when a collision appears, and moving an import makes it appear.
- Before you name a phone class, grep every stylesheet for `\.<name>[ .:{,]`. Short generic names (`vp`, `pay`, `cost`) are the risky ones. Keep a phone page's prefix (`m-rp`, `m-gr`, `m-ft`) to one page.
- A held plate's test asserts its box is the viewport (`e2e/phone-moments-dialogs.spec.ts`). A "visible" check cannot catch a reshaped plate.
- Read the screenshots. Map tiles that are still rasterizing look blurry, but a cut-off panel with a sharp edge is a layout bug.
