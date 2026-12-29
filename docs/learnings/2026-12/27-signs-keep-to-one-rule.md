## 2026-12-27: A sign on the 3D map that leaves its place needs a reason to come back

The [fixed banner decision](../../design/decisions/2026-12/29-fixed-city-banners.md) supersedes the moving plate placement described below.

- `placePlates` kept a city's sign wherever it last had to go, as long as nothing lay under it. A panel or a unit that sent it below its town
  was long gone, and the sign stayed below while its neighbours' stood above. The first frame of rest after a move now puts it back over its
  town if there is room. Nothing changes side while the view moves or lies still, so no sign leaves from under the pointer.
- A line to a mark starts at the edge of what it names. From the middle of a town it lay across the houses.
- What stands on a hex can be taller than the hex: a badge "over" Mount Fuji's hex lay on its face. `WONDER_HIGH` holds each wonder's height,
  and a test reads the wonders' own shapes to keep it true. The app's hex is 36 units, so heights in the pack are shares of 36.
- That height is over level ground (`LEVEL_GROUND`), and `worldToScreen(…, rise)` adds to the ground at the place, which in a wonder's hex is
  the wonder. The badge stood a whole Mount Fuji above Mount Fuji, over the next hex. For a height of its own use `Board.at`. No test
  saw it: the stand-in for the renderer had level ground there. One now lays the wonders' real shapes under the camera.
- Zoomed out, the names were placed clear of each other and not of the units' flags, which are drawn over them.
- Anything that picks its place afresh in every frame hops while the view moves, because what lies over it changes with each step: plates, names,
  the wonders' badges, medallions, yield icons, the Settle lens's badges and a bomber's range label all did. `hold.ts` keeps a mark's place through a movement, as a share of the hex. A mark with
  two ways to be drawn is worse: a wonder's bonus moved between its own badge and the yield icons, so on the 3D table it is always the badge.
- A plate that slides to its new place counts as movement for everything that keeps clear of it. Fed the plate's place in each frame of its slide,
  a badge on its way hopped aside and back with the camera still.
- On the table a town is smaller than its painting on the 2D map. The badge of Mount Fuji kept clear of the painting of the town next to it, found
  no room over the peak, and stood at the foot in every view. A mark that must keep clear of a town asks `tableMarks.ts::townCore`.
- Four letters on a crowded plate in place of one ("Naga." for "N") were tried and left out. In place of the letter, they left three cities of
  a crowded front with no plate. Laid out with the letter first and grown into free space after, they stand well at rest, but each change
  on the way needs its own rule: a city that comes into view, a plate that slides while it grows, and one that grows across another's slide.
  A plate with the people's mark and no letter looks broken, and three cities of one people look alike.
