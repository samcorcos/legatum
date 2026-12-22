# A sticky offset counts from inside the scroller's padding

**2026-12-22.** The phone tip's × is `position: sticky` in a tip with 12 px of padding. With `top: 0` it sat 12 px too low, level with the second line, because Chromium measures the offset from inside the scroller's padding. `top: -12px` puts it in the corner.

The × has a right margin of its own (`padding-right` on the tip) and a negative bottom margin, so it covers no figures while the text scrolls and adds no height to a one-line tip. A sticky × without that margin hid the figures of the first two rows (#2528).
