## 2026-12-22: a sticky offset counts from inside the scroller's padding

- **Cause:** the phone tip's × is `position: sticky` in a tip with 12 px of padding, and the offset is measured from inside that padding.
- **Evidence:** with `top: 0` it sat 12 px too low, level with the second line. A sticky × without a margin of its own hid the figures of the first two rows (#2528).
- **What changed:** `top: -12px` puts it in the corner. It has a right margin of its own (`padding-right` on the tip) and a negative bottom margin, so it covers no figures while the text scrolls and adds no height to a one-line tip.
