# Desert ground painting, pass 3 round 4

Image generation prompt (verbatim):

> Create one square 1024px image: TOP-DOWN seamless-style ground texture for warm sand in a premium historical 4X game, intended to be sampled continuously across many 36px-radius hexes. The attached desert atlas, forest and hill sprites are STYLE REFERENCES ONLY, not objects to copy. Use hand-painted gouache/opaque watercolor marks: subtle broad dune shading shaped by visible dry-brush sweeps, long fine wind ripples and small brush drag marks at low contrast. Warm muted sand palette around RGB 232,211,162, with no large light/dark blobs. Every 72px region should contain discernible brushwork at game scale. Even visual energy to corners and edges. No isolated dunes, rocks, plants, tracks, hex outlines, vignette, text or discrete objects. Flat top-down orthographic surface, low contrast overall but tangible paint texture; no airbrushed noise.

Style inputs: `.progress/terrain2d/desert-source-atlas.png`, `app/public/terrain/forests/256/forest-mixed-01.png`, `app/public/terrain/hills/256/downs-01.png` (both deleted 2026-12-20; in Git history). Raw output: `.progress/terrain2d-pass3/round4/raw/desert.png`. The 1024 px shipped texture is mean-graded to (232, 211, 162), contrast-scaled, and its opposing 96 px border strips blended by `tools/art/ground_assets.py`; opposite edge pixels match exactly. The map samples it in world space.

Terrain variety derives `texture-variety-1024.png` with `tools/art/ground_variety.py`: a 1.25 contrast adjustment recovers the fine ripples at 1x, then the mean is matched back to the original and opposite edge pixels are sealed. No new image-generation prompt was used for this derivative.
