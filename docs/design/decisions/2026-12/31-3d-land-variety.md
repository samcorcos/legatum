# 3D land changes over regions, so no two hexes look like copies (2026-12-31)

**Decision (lead, from the user's words on Civilization VII at normal zoom: "way higher quality. way more diversity. none of the tiles
feel like they're repeats, way more texture.").** Issue #4468.

- **Colour follows regions.** Grassland and Plains drift inside their own colours over two to seven hexes. No
  pattern has the width of a hex. Water and woods keep the land beside them green.
- **Each terrain keeps its own range.** Grassland runs from green to yellow-green, Plains from straw to ochre, and Desert is pale sand.
  Bare earth in Grassland is small and dull. A player must be able to name any hex's terrain from its colour.
- **Hills are land.** They wear the colour of the ground round them, with stone only in thin streaks on the steepest side. A large rock
  still means a deposit.
- **Woods are mixed and open up.** Thirteen kinds of tree, small clearings, taller groups and a thin low edge. Every tree is still one
  of the 2D map's, on its spot, but up to a fifth are left out.
- **Open land carries small things in groups:** lone trees, thickets of shrubs, dry grass and low stones, with empty ground between.
  None stands on a road, a river, a work, a town or a border line.
- **The shore runs on over the hexes** in headlands and bays, with sand of varying width and rocky stretches. Every hex keeps its land or
  its water round its middle, and river mouths stay where they are.
- **The deep sea has currents:** dark blue beside green blue, with paler banks. The line round each hex is gone from water. This replaces
  that point of `27-3d-sea-and-shore.md`, which kept it at half strength.

**Why paint and small models, and not more height.** Low swells in open land hardly show from the game's camera, and they break the
border lines. The ground's paint is stored in pages, so richer paint costs a still map nothing.
