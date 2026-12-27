# On the 3D map a river knows which way it runs (2026-12-27)

A seat's view says which hex sides carry a river, not which way the water goes. `app/src/map/riverFlow.ts` (#3479) works it
out from the curves the seat knows: every one runs toward the nearest known mouth, and a river without a known mouth runs
toward its widest end. So a mouth that comes into view can turn a river about, and those curves have to be sent again even
though they have not moved.

- The shore texture had no free channel. Inland there is no sea to tell the depth of, so in a river's own texels the third
  number is its bearing there (`DRY` in `shoreField.ts`).
- A bearing starts again at the east, so a filtered read gives nonsense. `run_at` in `water.wgsl` reads the four texels
  whole and mixes their ways. It counts a texel only by the same limits as the writer: a looser test took depths near a mouth
  for bearings, and drew a bend where the river runs straight. Taking only the nearest texel drew the glints with square edges.
- Water that slides along a bend cannot simply shift its pattern, or the bend tears it. Two sets take turns, each fading out
  before it has gone far.
- A river lies about 5 units over the sea. When it dropped that far within 8 units of the shore, the drop threw a dark shadow
  over the water at mouths that face east, away from the light. It now takes about 16 (`eased` in `land.rs`).
