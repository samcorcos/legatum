## 2026-12-28: Draw a detailed twin into flat pictures, then lay them over a light model

- `tools/art/tabletop/units/bake.py` makes a vehicle three times from the same functions. The detailed one is only drawn, straight on, into one picture for each side. Each pixel takes the colour, shade, relief and edge wear of the place it shows, so bolts, louvres, door seams and tread bars need no triangles, and none of them has to be painted by hand. The two light copies take the same pictures by projection. A part added for the detailed copy alone shows up in the paint of both.
- **A straight-on picture shows only what is in front.** The rear mudguard wore the headlamps, because the picture from ahead has the lamps there; the soldier's brow wore his helmet. Give such a part a picture of its own, or name another one for it.
- Shade a wheel's picture with the wheel lying on its side, and average the corner shade round each ring. Otherwise the mudguard's shadow turns with the wheel.
- **Tyre bars cost nothing.** Let every other corner of the tread's edge step in by a tenth: the outline becomes toothed with no triangle more than a round tyre has.
- Camouflage is a field in space, not on the sheet, so patches run on over edges. Pick its seed by counting how green each third of each side is; one side was almost all green at first and sank into the grass.
- Faces that run the wrong way round look black here, not missing: the renderer draws both sides, but the light uses the stored direction. Black panels mean a reversed outline.
