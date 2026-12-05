# Mountains drew as hard-edged boxes: one destination-in per range (2026-12-04)

- Symptom: a mountain on the 2D map showed a straight-edged box of smooth, untextured rock beside textured rock,
  often cut along a chunk edge (a vertical or horizontal line through a range), and sometimes a flat patch of
  bare ground beside it.
- Cause: `TerrainCache.paintChunk` multiplies a crisp rock texture over the relief, cut to the rock with
  `destination-in`. It drew each range's rock mask with its own `destination-in`. Each call keeps only what lies
  under that mask and clears everything outside the image's box, so with two ranges in reach of one chunk the
  texture survived only where both overlapped: none of it in most places, a box of it in others. Neighbouring
  chunks reached by one range kept the texture, which is why the break ran along chunk edges.
- Fix: draw every range's rock mask into one scratch canvas (`source-over`, a union), then cut once.
- Rule: never apply `destination-in` once per piece to build a union. Each call is an intersection, and it also
  clears outside the drawn box. Composite the pieces first, then cut once. (Two masks cut in turn on purpose, as
  the painted ground does with its biome mask and extent, are an intersection, and that is fine.)
- Also fixed: relief that lands from the worker now drops the chunk in flight (`cancelJob`), as the chunk-stages
  gotcha in `2026-11/26-terrain-chunks-in-stages.md` requires; otherwise that chunk landed without the new relief
  and was marked fresh.
- How it was found: a lone mountain in a forest on `mapArtFixture`, chunk canvases dumped from the page and
  layers switched off one at a time (forest, underlay, relief, rock detail). Only the rock detail moved the seam.
