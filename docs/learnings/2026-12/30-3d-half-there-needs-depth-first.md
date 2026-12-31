## 2026-12-30: A 3D piece drawn half there needs its depth drawn first

- Cause: the pipeline that fades aircraft in and out blended every surface of a model over the ones behind it. Where a figure, its shield, its ring and its stand overlap, the layers add up. CI's drawing test measured a fallen Spearman at half its fade showing at 90%, not 50%. A jet hardly overlaps itself (55%), so the aircraft test alone never showed it.
- What changed: `Models::draw_fading` draws the depth of everything half there first and its colour second, so only the nearest surface shows. `models.wgsl` marks the position `@invariant`, so that both draws agree to the last bit.
- The shadow has to go too. Cast whole until half the fade, it darkened the ground that showed through the body, and then vanished in one
  frame. The sun's picture now lowers a fading piece into the ground, so its shadow shrinks away.
- And its contact shade. That pass reads only depth, so a piece at 1% still left a dark print of itself, gone in the next frame.
  `bending` in models.wgsl moves a fading piece's depth back to the ground along each line of sight, which leaves its picture as it is.
- `an_aircraft_and_the_fallen_fade_over_the_land` covers a foot soldier, a rider, a tank, a carrier and a jet. Test any new use of a fade on a piece that overlaps itself.
- A shadow shrinks but never pales. Lowered in step with the fade, the top of a tank still cast a hard, dark patch on the ground that showed
  through its hull at 70% gone. So the shadow sinks most of the way as the fade begins (cubed), and what is left of it is small before the hull lets
  the ground through. `the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him` draws every frame of a fade.
- Contact shade does the same: under a horse's raised legs it is as dark over a small gap as over a wide one, so the depth is all but flat on the ground
  by the time the piece is half gone (not so for the Horseman: `30-3d-flattened-depth-comes-within-reach-of-the-shade.md`). Never quite: on one plane no surface hides another, and the layers add up again. A reviewer saw it, the evenness test did not.
  `what_fades_still_hides_its_own_parts` draws a piece for two owners and looks for colour where the solid piece hides it.
- A figure's own shade goes before he does, so his picture at half gone is not half-way between the first and the last. His picture at nine tenths
  gone, times ten, gives the colour he began with, and the test measures him only where no shadow fell. That sum also makes ten of every level
  of contact shade still there: a trace of 1.3 levels made a fifth of a Spearman's places look uneven. Drawn without contact shade, the same
  figure showed 0.497 at half gone, with over 99% of places alike. So the test measures the body with that shade left out
  (`Board::without_contact_shade`), and what goes out in the last frame with it.
- That patch first showed as a drawing test that failed for the tank alone. Moving the point it measures hid the cause. Compare a figure only with
  one from the same branch: #4240 paints a lost tank black, and there the same patch counted for less.
