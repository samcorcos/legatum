# The "+N more empires" bar covered the row scrolled under it (2026-12-05)

- The bar is `position: sticky; bottom: 0` inside `.sidebar-scroll`, so it sits over the last 26 px of the scroll box. The browser does not know that: `focus()` (Tab) and `scrollIntoView({ block: 'nearest' })` bring a row to the bottom edge of the box, which is under the bar. At 1000x600 a focused race row ended at 495 px with the bar starting at 470 px (#901 item 4).
- Fix: `scroll-padding-bottom` on `.sidebar-scroll` equal to the bar's height, only while the bar is rendered (`:has(> .sidebar-more)`). The height is one variable, `--sidebar-more-h`, used for both the padding and the bar's `min-height`, so the two cannot drift.
- Gotcha: any sticky element inside a scroll box needs matching scroll padding on that box, or keyboard focus lands under it. `app/e2e/sidebar-more-focus.spec.ts` checks every race row and coalition strip button, by focus and by `scrollIntoView`.
