## 2026-12-30: Bringing a fading piece's depth down brings its high parts within reach of the contact shade

- Symptom: CI's `the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him` failed for the Horseman with a second fall. For about four frames of
  his fade, 6 to 7% of the places on him and his stone were darker than they should be (the limit is 5%). It was in the game too, facing W and NW.
- Cause: contact shade reaches 11 units (`contact` in finish.wgsl). `bending` in models.wgsl brought all of a fading piece's depth down in
  proportion, so a part 25 units up came within reach on its way down and shaded the ground beside it. Drawn without contact shade, W fell from .059 to
  .039 and NW from .074 to .015. Doing it faster only moved the dark frames earlier.
- Fix, for the Horseman (`lean::RIDES`): the depth goes down evenly, as if he sank into the ground, so the low parts are gone
  first and the high ones have less to shade. His cast shadow goes a little slower. For everyone who fades, contact shade is paler where he is half there: the pipeline
  now writes the picture's alpha, which `laid` in finish.wgsl reads.
- Not for everyone: the same curve made the Spearman's shadow go by .349 in one frame, against a limit of .35, and .205 before. The five other riders have the same fault in their own falls. Measured with it, 6 of their 30 facings were over a limit against 20
  without, but two got worse (Cataphract W, Cavalry SE). They get new rest poses first, so they are measured again after that.
- Dead end: multiplying the alpha by what shows also wipes out the shade that the land had under him. The ground was up to 62 levels too bright until he
  was gone, and then jumped back. Written as alpha = s² + (1 - s) × alpha, it ends within 3 levels.
- The test drew him facing south, which no unit does. It now draws all six facings, each with the fall that the page asks for. Measure
  a new fall in each of them before filming it.
