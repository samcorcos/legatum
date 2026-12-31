## 2026-12-30: Bringing a fading piece's depth down brings its high parts within reach of the contact shade

- Symptom: CI's `the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him` failed for the Horseman's new fall to his left. For about four
  frames of his fade, 8.46% of the places on him and his stone were darker than they should be (the limit is 5%). The test drew him facing south.
  It was in the game too: 5.9% facing W and 7.4% facing NW.
- Cause: contact shade reaches 11 units (`contact` in finish.wgsl). `bending` in models.wgsl brought all of a fading piece's depth down in
  proportion, so a part 25 units up came within reach on its way down and shaded the ground beside it. Drawn without contact shade, W fell from .059 to
  .039 and NW from .074 to .015. Doing it faster only moved the dark frames earlier.
- Fix, for the Horseman (`lean::RIDES`): the depth goes down evenly, as if he sank into the ground, so the low parts are gone
  first and the high ones have less to shade. His cast shadow goes a little slower. For everyone who fades, contact shade is paler where he is half there: the pipeline
  now writes the picture's alpha, which `laid` in finish.wgsl reads.
- That was not enough for his fall to the left. CI measured 5.04% facing W and 6.18% from the front, where our own graphics chip had 4.8% and
  6.1%: aim well below a limit that two renderers share. Facing W, 3.6% is the cast shadow moving over his stone, so the contact shade has to be gone by
  the third frame. In that fall alone everything higher than a unit now comes down to one as the fade begins: 3.8% and 3.3%.
- The same for all his falls takes half of the shadow away in one frame facing E (.48 to .53). Curves that take two or three frames shade one part
  of him with another on the way: a dark patch on the horse, a light line on the blanket. The test saw neither, the pictures did.
- Not for everyone: the same curve made the Spearman's shadow go by .349 in one frame, against a limit of .35, and .205 before. The five other riders have the same fault in their own falls. Measured with it, 6 of their 30 facings were over a limit against 20
  without, but two got worse (Cataphract W, Cavalry SE). They get new rest poses first, so they are measured again after that.
- Dead end: multiplying the alpha by what shows also wipes out the shade that the land had under him. The ground was up to 62 levels too bright until he
  was gone, and then jumped back. Written as alpha = s² + (1 - s) × alpha, it ends within 3 levels.
- No unit faces south. The test now draws all six facings too, each with the fall that the page asks for. Measure
  a new fall in each of them before filming it.
