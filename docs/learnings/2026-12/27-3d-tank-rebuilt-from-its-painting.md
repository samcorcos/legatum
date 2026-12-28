## 2026-12-27: the 3D Tank is rebuilt from its painting, by a script in the repository (#3477)

- `tools/art/tabletop/tank/build.py` makes the whole pack with NumPy and Pillow, and `--check` compares it with the one checked in. The
  same bytes came out with NumPy's newer processor features on and off. Pillow's WebP encoder writes `paint.webp`, so another version of
  it may give another file: compare with Pillow 10.2 (libwebp 1.3.2) and NumPy 1.26.
- **Shared corners pay for the shape.** The old Tank gave almost every triangle its own corners (flat shading), so the pack was heavy
  and still looked faceted. Smooth shading below a chosen angle shares them: the near copy has 3,702 triangles on 4,141 corners,
  where the old one had 3,722 on 7,179. A corner costs 32 bytes and a triangle 6.
- **Set the triangle limit of the near copy before modelling it, not only the pack's bytes.** The first near copy had 12,764 triangles
  and fitted the byte limit. With 96 Tanks in view at 2.4x on a sharp screen it made the whole frame 1.9 ms (13%) slower on a T4 card.
  Its two sets of running gear alone took 7,448. The map stops at 4.8 device pixels a map unit, so much of that was too small to see.
- **Paint the shadows from a detailed shape, and draw a light one.** `build.py` still makes the detailed vehicle (`WHOLE`) but only to
  bake from, so the light near copy (`NEAR`) keeps the soft shadows of parts it doesn't have, and the paint and far copy didn't change
  by a byte. Shoes stay only round the track ends, where they make the outline.
- **Leave out what never shows.** `seen` drops 320 of the near copy's 3,494 triangles: they never cover half a device pixel from any
  angle the camera can take. The map draws both sides of a face and casts the shadow with the far copy, so count either side as seen,
  and never do this to the copy that casts.
- **A box with worn edges needs no more corners than a hard one.** Give each corner the direction of its main face and let the narrow
  bevel between two faces blend them.
- **A small part takes its paint from a plain patch through a slanted projection** (`patch`), so no side is squeezed to a line and
  the bevels don't smear.
- The far copy is what players mostly see at 1.25x. Paint carries its louvres, track shoes and wheel holes; the outline carries the rest.
- **A plain screen never draws the near copy at 2.4x.** It needs 3.4 device pixels a map unit (`PIECES_FINE`), so test pictures and
  timings of it need a device scale of 2, or a zoom above 3.4.
- The tracks stay still: the Tank has no `march` clip, and turning wheels need shared renderer work (#3476).
- **Measure contrast at the size the map draws.** At 1.25x the pixels blend light into dark: the first paint measured 104 when drawn
  large and 89 in the running game, under the pass of 100.5. `measure.py` now draws at map size too. Its estimates for the shipped Tank
  and the first paint came within 1 to 7 of the game's.
- **Make a measuring script fail when its subject leaves the picture.** Drawn finely for the 1.25x estimate, the Tank was wider than the
  canvas, so its ends were cut off unnoticed and the result read 2 too high. `whole` now checks that it fits. The game casts the shadow
  of either copy with the coarser one, so the estimate does too.
- **Paler upper faces and a pale gun fixed it without touching the shape.** A light tone that is too yellow makes the Tank look like the
  sand-coloured Panzer; keep its green close to its red.
- **Check the turned views too.** The camera can turn, and 30 degrees to the left the second paint still fell short (95). Brighter outer
  shoulders with a darker lane behind the gun raised both the contrast and how clearly the gun shows; brighter small parts did little.
