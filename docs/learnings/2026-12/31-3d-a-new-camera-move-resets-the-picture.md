# The 3D map's camera can be ahead of its picture (2026-12-31)

The app asks for a camera position, and the drawn picture follows a little later. A test or a film that reads the requested position can be ahead of what is on screen. A new move sets the requested position back to what is drawn at that moment, so the rest of the unfinished move is lost.

So wait until the picture has reached the requested position before you compare the two or start the next move.
