# Desktop UI gets a zero-base design review

**Date:** 2026-12-15 (issue 2018)

**Decision:** After the phone redesign (issue 2008), the desktop UI is redesigned from a blank sheet too, as its own design for mouse, keyboard and a 1000×600 laptop window, not a mirror of the phone. Design only first: every screen, with variants to compare, before any code.

**The maintainer's words:** "can you also do a zero base of the desktop UI? you nailed the mobile ui update. i suspect the desktop ui will be distinct and optimized for desktop, and i want you to zero base each screen and create something fresh based on what you now know about how the game works at each stage."

**Bounds he set:**
- "go as far as you want, though I wouldn't stray too far from civ or humankind or other ui patterns that people of the genre would be familiar with. feel free to experiment with blank sheet -- you can do multiple variants -- and see which ones feel right. i suspect civ positions for core controls will be the right answer though."
- Least refined today, in his words: "the popout menus, the faction selection menu, and a few other places that feel like we've built on top of things that maybe aren't the right thing anymore."
- Tablet and touch-on-desktop: "leave it out."

**Why:** the desktop UI grew by accretion the same way the phone UI did; the phone review showed a blank-sheet pass finds a cleaner answer than another round of patches.

**Not decided on this date:** the direction itself. This records the mandate and its bounds only. The direction was chosen on 2026-12-16: `16-desktop-console-with-build-rail.md`.
