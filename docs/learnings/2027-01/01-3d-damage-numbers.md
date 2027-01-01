# A new label can move a damage number between frames (2027-01-01)

In the guns turn 148 recording, the number −24 moved above a different unit between frames 72 and 73 at 15 frames per second. The city had gained an “Occupied” strip. Scoring the label boxes again gave a different answer even with the camera still.

In the 3D map, `cuesAt` copies each result on every frame. Keep the chosen offset in an object shared by those copies. Create it in `battleCues` so a new turn or a replay chooses afresh. Check the same frames at more than one zoom. The jump was clear at 1.25× and absent at 2.4× even before the fix.
