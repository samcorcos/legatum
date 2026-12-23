# A sticky button needs an opaque footer, not a shadow

2026-12-22 (#2696). On the touch preview card, scrolled text showed around the sticky Confirm button. A `box-shadow` was meant to hide it, but `.btn.primary` has a `clip-path`, which clips its own shadow, so the shadow never painted. The Settle card had already hit this (#1541). Both now use one opaque sticky footer rule (`.touch-card-foot` and `.settle-preview` in `touch.css`) that also covers the card's bottom padding. The footer's own padding must not push the text after it: cancel it with negative margins, and look at the card unstuck as well as stuck.

In the same change: the phone's Why? sheet chose the Walls icon by looking for the word "Walls", so Switzerland's Alpine Redoubt and Rome's Castrum got the health cross. Faction names replace the standard ones, so pass what a row is (`WhyHealth.walls`), never read it back from its label.

The footer's `z-index: 1` only covers what sits below it. The forecast's "+1 VP" seal kept `.vh-seal`'s `z-index: 2`, which applies to a flex item even with `position: static`, so it scrolled over Confirm. An inline seal sets `z-index: auto`.
