## 2026-12-30: A 3D piece drawn half there needs its depth drawn first

- Cause: the pipeline that fades aircraft in and out blended every surface of a model over the ones behind it. Where a figure, its shield, its ring and its stand overlap, the layers add up. CI's drawing test measured a fallen Spearman at half its fade showing at 90%, not 50%. A jet hardly overlaps itself (55%), so the aircraft test alone never showed it.
- What changed: `Models::draw_fading` draws the depth of everything half there first and its colour second, so only the nearest surface shows. `models.wgsl` marks the position `@invariant`, so that both draws agree to the last bit.
- The shadow has to go too. Cast whole until half the fade, it darkened the ground that showed through the body, and then vanished in one
  frame. The sun's picture now lowers a fading piece into the ground, so its shadow shrinks away.
- And its contact shade. That pass reads only depth, so a piece at 1% still left a dark print of itself, gone in the next frame.
  `bending` in models.wgsl moves a fading piece's depth back to the ground along each line of sight, which leaves its picture as it is.
- `an_aircraft_and_the_fallen_fade_over_the_land` covers a foot soldier, a rider, a tank, a carrier and a jet. Test any new use of a fade on a piece that overlaps itself.
- Measure a fade late, at three quarters gone. At half gone the land that shows through a tank still lies in what is left of its shadow, and the tank measures 72% there on an Intel chip and 78% on CI's software one. Without the shadow it measures 51%.
