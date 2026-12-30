## 2026-12-30: A 3D piece drawn half there needs its depth drawn first

- Cause: the pipeline that fades aircraft in and out blended every surface of a model over the ones behind it. Where a figure, its shield, its ring and its stand overlap, the layers add up. CI's drawing test measured a fallen Spearman at half its fade showing at 90%, not 50%. A jet hardly overlaps itself (55%), so the aircraft test alone never showed it.
- What changed: `Models::draw_fading` draws the depth of everything half there first and its colour second, so only the nearest surface shows. `models.wgsl` marks the position `@invariant`, so that both draws agree to the last bit.
- The shadow has to go too. Cast whole until half the fade, it darkened the ground that showed through the body, and then vanished in one
  frame. The sun's picture now lowers a fading piece into the ground, so its shadow shrinks away.
- `an_aircraft_and_the_fallen_fade_over_the_land` covers a foot soldier, a rider, a tank, a carrier and a jet. Test any new use of a fade on a piece that overlaps itself.
