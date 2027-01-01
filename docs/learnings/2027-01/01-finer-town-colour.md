# A finer model needs its colours from the lighter one (#5104, 2027-01-01)

A walled Ancient town turned darker and redder as its finer model took over. The cause was paint alone. The lighter Walls still
wear the pale stone of an older pack, and the finer ones were painted with the houses' brown and red mud: their inner face came out
25 to 40 levels of 255 darker. The houses had one red paint for walls and roofs, and no paint at all for grey mud and old straw.

- **Two lists of paint with the same names are not the same colours.** The finer pack shared `MUD`, `PALE` and `WARM` with the lighter
  one, so it seemed to match. Compare what the eye sees of each model instead: its foremost faces from all sides, paint times light.
  `a_finer_town_has_the_colour_of_the_lighter_one` in `close.rs` does this for every pack in `close::TOWNS`.
- **Averages over the whole mesh mislead.** Much of a house is hidden, and the lighter models have no floors where the finer ones do.
  Count visible faces only, and leave out the ground.
- **Measure paint and light apart.** Giving the finer model the lighter one's average light moved no colour by more than 3 levels,
  so changing how the light is worked out would have been wasted work.
- **Darker light is no way to get darker paint.** Old straw and grey mud were the new ones with less sky light. That hardly shows in
  the sun, so those houses came out much too bright.
- **Take a colour from the other pack, do not copy its number.** The finer Walls read theirs from `rings/ancient.webp`
  (`of_the_ring` in `ancient_close.py`), so another colour for the lighter Walls reaches both with one rebuild.
- **Small details darken a wall in the real picture more than the numbers say.** Beams, buttresses and teeth throw shadows that the
  measure leaves out. The inner face of the Walls matches within 1 level in the picture, and the outer one is still about 10 darker.
- **An average over all changed pixels hides what changed.** It fell by about 10 levels both before and after the fix, because every new shadow
  counts as changed. Average fixed places in both pictures: a stretch of wall, the temple, the whole town.
