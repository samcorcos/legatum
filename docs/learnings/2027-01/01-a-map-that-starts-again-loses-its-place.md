## 2027-01-01: A 3D map that starts again must be told where it stood

- Looking through another empire's eyes closes the 3D map and starts a new one. The Empire map came back with the old place and zoom, or at the other empire's capital, so a third of the world lay under the panel. `wasWhole` in `MapCanvas.tsx` remembers that the whole land was up.
- A test that puts a player out of the game must not set `spectator.watching` itself. The button "Watch the rest of the game" then changes only the view, the 3D map doesn't start again, and its last frame stays up for about a second while the new land is prepared. A picture taken then shows the old map under the words "God view". Mark the player out, press the button, and wait for the map.
