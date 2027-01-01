## 2027-01-01: What a late game's 3D map waits for while it opens

Measured on High, 1440x900, Intel UHD 770, two saves (issue 3820). "The sign" below is "Starting the 3D map", which goes once the map is whole.

- **Measure the map as players get it.** `LEGATUM_CI_PROFILE=1` builds skip link-time optimization and `wasm-opt`, and made the late save look about 1 s slower. Build
  the map itself with the `wasm-release` profile. Adding `-g` to its `wasm-opt` options keeps function names, and a browser CPU profile then names each one.
- **Work that is right for one change can be wasteful for a whole new map.** `get_ready` lays a late save in over a hundred steps. The caravans' roads follow the land, so they
  were laid again in every step that moved some of it. They now wait for the last one.
- **One step must not hold all the towns.** Planning every town of a late game in one call was most of a 1.2 s freeze. `lay_out` now plans every town one a step, as it already did early ones.
- **A limit that suits a moving view does not suit an opening one.** The limit of 14 pages of ground a picture (issue 3820, panning) also applied while the map opened and
  cost the late save about 0.6 s between the map appearing and the sign going. The whole start varied too much to show it.
  Until all the ground in sight has been painted once, a picture may take three batches of 32.
- **Two views of one town can differ though nothing is wrong.** Above zoom 1.6 a town's finer copy comes in a step for each picture drawn, so a comparison of two builds there needs
  several runs of each, and views in more than one order.
- **A new browser profile is not a first visit.** The graphics driver keeps its own store of built shaders outside the browser, filled by every earlier run on the machine. A true first
  start needs that store empty too (issue 5058).
