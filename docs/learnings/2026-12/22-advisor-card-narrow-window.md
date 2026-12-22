# 2026-12-22: below 960 px, layout rules outlived the race strip they were written for

Issue 2481. From 700 to 960 px wide with a mouse, the advisor's card spanned the window and pushed the open city panel
down to a line. Both rules, and the city panel's low start (168 px, against 72 px in a wider window), made room for a
race strip across the top that the Victory race sidebar has since replaced. Deleting them was the fix.

- **The free column between the panels is about 312 px at 960.** The card is 280 px there and 320 px at 1000
  (`Advisor.css`). Below about 940 px no column is wide enough for the card, so it still overlaps a panel.
- **`scrollIntoView` ignores a sticky header** unless the scroller has `scroll-padding-top`. The city panel's head is
  sticky, so the build the advisor named could be scrolled underneath it and lose its ring, at 1000x600 too. The panel
  now uses the head's measured height (`--cp-head-h`).
- **Removing a `max-width: 960px` rule also changes phones.** The phone's card took `transform: none` from it. That now
  sits with the phone card's own rule in `mobile/shell/shared.css`.
