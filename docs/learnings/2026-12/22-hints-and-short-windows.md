# A scroll hint that caused the scrolling, and what 1000x600 leaves for a faction sheet

2026-12-22, issue 2462.

- **"Scroll for more unit actions and details" could keep itself up.** The hint sits under the scrolling box and shrinks
  it by its own height. Once shown, content that fitted without it no longer fitted, so it stayed, and the panel
  scrolled by about the hint's own height. `useScrollHint` now counts the hint's height as room. Any affordance that takes space
  from the box it describes needs the same check, with exact heights: a
  rounded `clientHeight` plus an exact hint height was still wrong by 0.16 px.
- **At 1000x600 a faction sheet has about 550 px.** The hero is the same height on every sheet. The tallest traits
  (Mongols), piece cards (Inca) and goal block (Aztecs) come from different peoples, and with the hero and gaps they add
  up to about 600 px, so those blocks can't all start at the same height on every sheet there. The name and the traits
  do; the cards follow the traits' height, and the goal follows the traits' and the cards'.
- **Measured again on 2026-12-24, all 13 sheets.** Starting every section at one height needs 605 px of 555 at 1000x600
  and 874 of 845 at 1440x900. `layout.spec.ts` therefore checks one height for the name and the traits, and even gaps
  below them.
