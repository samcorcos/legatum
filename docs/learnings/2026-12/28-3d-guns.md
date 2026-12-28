## 2026-12-28: guns on the 3D board (#3707)

- **A gun's shield faces away from the sun in the normal view.** The sky alone lights it, so paint that matches the barrel in the picture comes out much darker and bluer on the board. `guns.py` paints the front of both shields about a third brighter and a little warmer.
- **A face lost under a peak is a matter of shape, not paint.** Lifting the Field Cannon crewman's chin 12 degrees and halving the shako's peak showed his face; brightening his skin as well turned it chalky, so the paint stayed as it was. The head hangs on one bone, so changing its standing corners carries through every clip.
- **A barrel on its own bone makes the shot read.** The Artillery and Howitzer have a fourth bone that slides back along the barrel in `strike`. The renderer needs no change for it: only packs of 20 or more bones get special treatment.
- **Give each side of a box the whole of a picture with a worn border.** Every edge then shows as a pale line, with no bevels and no extra triangles.
