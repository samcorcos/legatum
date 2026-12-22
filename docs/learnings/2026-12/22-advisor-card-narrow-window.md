# 2026-12-22: below 960 px, layout rules outlived the race strip they were written for

Issue 2481. From 700 to 960 px wide with a mouse, the advisor's card spanned the window and pushed the open city panel
down to a line. Both rules, and the city panel's low start (168 px, against 72 px in a wider window), made room for a
race strip across the top that the Victory race sidebar has since replaced. Deleting them was the fix.

- **The free column between the panels is about 312 px at 960.** The card is 280 px there and 320 px at 1000
  (`Advisor.css`). Below about 950 px no column is wide enough for the card, so it still overlaps a panel.
- **`scrollIntoView` ignores a sticky header** unless told about it. The city panel's head is
  sticky, so the build the advisor named could be scrolled underneath it and lose its ring, at 1000x600 too. The build
  cards now carry a `scroll-margin-top` of the head's measured height (`--cp-head-h`). `scroll-padding-top` on the panel
  also worked, but focusing a control inside the head then scrolled the list.
- **Removing a `max-width: 960px` rule also changes phones.** The phone's card took `transform: none` from it. That now
  sits with the phone card's own rule in `mobile/shell/shared.css`.
- **A taller side panel hides more map.** With the panel starting higher, a unit or tile the advisor named could sit under
  it with no ring, from 760 to 860 px. The map now moves once, as the step arrives, to bring such a tile out. And when no
  place clears every panel, the card keeps clear of the control it rings and covers a panel instead.
