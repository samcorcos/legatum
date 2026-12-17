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

## Clamped text and capped lists hide what they cut

The same PR's UI review found two more cuts that the checks missed:

- **Ellipsis on a one-line notice.** "Thun gro…" and "A point for the Swiss: 0 o…" passed every check. A `text-overflow: ellipsis` line is still "visible". The fix lets the line wrap with `-webkit-line-clamp`. A line clamp can cut too, but vertically, so the test checks both directions: `scrollWidth <= clientWidth` and `scrollHeight <= clientHeight + 1` on each text element. Test at 320 px with a real-length line. A treaty with the race's label (`Alliance with Switzerland · AI 2`) needs two lines for the title and three for its effect.
- **A list cut by `.slice(0, n)` keeps whatever came first.** The alarm facts listed rules and battle details before the VP lost and the allies. The facts now carry tags (`rule`, `restates`, `detail`, `act`). The phone filters on them, then ranks before it cuts (`celebrate/alarms.ts::phoneAlarmFacts`). The unit tests check that the top fact of each kind survives. The desktop leader screen still shows every line.
