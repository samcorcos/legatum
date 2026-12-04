# Plains ground painting, pass 3 round 4

Image generation prompt (verbatim):

> Create one square 1024px image: TOP-DOWN seamless-style ground texture for golden-tawny dry grass in a premium historical 4X game, intended to be sampled continuously across many 36px-radius hexes. The attached plains atlas, forest and hill sprites are STYLE REFERENCES ONLY, not objects to copy. Use hand-painted gouache/opaque watercolor marks: long broad wind-direction strokes with visible bristle edges and sparse short dry-grass directional dashes at low contrast; gentle sunlit and shaded undulation. Muted ochre straw palette around RGB 216,202,146, no large light/dark blobs. Every 72px region should contain discernible brushwork at game scale. Even visual energy to corners and edges. No discrete grass clumps, shrubs, trees, fields, paths, hex outlines, vignette, text or isolated objects. Flat top-down orthographic ground, low contrast overall but tangible paint texture; no airbrushed noise.

Style inputs: `.progress/terrain2d/plains-source-atlas.png`, `app/public/terrain/forests/256/forest-mixed-01.png`, `app/public/terrain/hills/256/downs-01.png`. Raw output: `.progress/terrain2d-pass3/round4/raw/plains.png`. The 1024 px shipped texture is mean-graded to (216, 202, 146), contrast-scaled, and its opposing 96 px border strips blended by `tools/art/ground_assets.py`; opposite edge pixels match exactly. The map samples it in world space.

The rare tree's tawny ground patch was removed with this image edit prompt (verbatim):

> Edit target image: the isolated small broadleaf tree sprite from the historical 4X terrain set. Remove only the golden dry-grass ground patch surrounding the trunk; keep the full canopy and branching trunk exactly in the original style, silhouette, colors, and composition. Add no new ground, grass, shadow, border or objects. Return only the canopy and trunk with a genuinely transparent background and a clean base where trunk ends. No text.

Edit target: `app/public/terrain/ground/plains/256/plains-4.png`. Raw output: `.progress/terrain2d-pass3/round4/raw/tree-no-patch.png`. The cropped, transparent 256 px derivative is `256/tree-no-patch.png`.
