## 2027-01-01: Measured mountains did not beat the drawn ones on the 3D map

- Tried for the bare ranges and the lone peaks: pieces of public-domain USGS elevation data, one for each mountain hex, beside master at 1.25x and 2.4x (#4468).
- Ranges: smooth lumps with 7 to 11 km of land to a hex, thin spikes on a low wall with 8 to 18 km. Measured shapes fail there because only about 40 units lie between summit and foot: the foot and the passes decide the outline, not the measured shape.
- Lone peaks: seven mountains, as high and wide as master's, with uneven spurs. They differed more from each other, but of eight places at 1.25x two were better, three about the same and three worse: too thin, or blunt. A third of all mountains stand alone (87 of 274 on eight known maps of real games), so these are worth care.
- The lone mountain that looked like a cut-out block was one of the four drawn forms (`FORMS` in `crates/render/src/board/lone.rs`), a horseshoe: a hollow that faced the viewer under a level crest, on one tile in four. It is now one summit with ridges that run down to the front. Draw each form by itself before blaming the method.
- Draw such a test on rows outside the top and bottom fifth of the map. Otherwise ranges of three or more turn into high ones, and the picture shows no change.
- A drawing from saved packets has no border lines, because the page draws those. Hand them in with `install_page`.
