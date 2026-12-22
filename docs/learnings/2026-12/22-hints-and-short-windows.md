# A scroll hint that caused the scrolling, and what 1000x600 leaves for a faction sheet

2026-12-22, issue 2462.

- **"Scroll for more unit actions and details" could keep itself up.** The hint sits under the scrolling box and shrinks
  it by its own height. Once shown, content that fitted without it no longer fitted, so it stayed, and the panel
  scrolled by about the hint's own height. `useScrollHint` now counts the hint's height as room. Any affordance that takes space
  from the box it describes needs the same check.
- **At 1000x600 a faction sheet has about 550 px.** The tallest hero, traits, piece cards and goal block come from
  different peoples and add up to about 600 px, so those blocks can't all start at the same height on every sheet there.
  The name and the traits do; the cards and the goal follow the traits' height.
