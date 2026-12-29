# 3D map: a plate over a skyline (2026-12-28)

The [fixed banner decision](../../design/decisions/2026-12/29-fixed-city-banners.md) supersedes the moving plate placement described below.

- A late city is wide and low at its edge and high only in the middle. One box of its full height over its full width put its plate
  about 25 units too high at a low view. The page keeps two boxes: `townBox` for the houses, and `townTower` for what rises over them.
- Where the roofs fall off evenly from the tall middle to the houses at the edge, the highest point on the screen is always at one of
  those two ends. So the plate needs only those two. From about 60° up the far houses reach as high as the towers, and the second box
  is gone.
- The towers count as one more piece that stands in the town, like its garrison. The plate, its stem and the plates of the towns beside
  it already kept clear of such a piece.
- The towers are taken to stand within 0.35 of the city's reach. If the layout puts a tall one further out, change `CORE` in
  `tableMarks.ts`.
- The band of light on new Walls ran at a fixed 20 units from the middle, among the houses of a large city. Over every age and size the
  Walls stand at 0.69 to 0.76 of the reach on average.
