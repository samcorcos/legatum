# Lumber Mills as managed forest from the air

Farms read well without a disc because their ground looks like farmland seen from a plane. The Lumber Mill follows the same rule: its hex is painted as aerial forestry (stands of different ages, sapling rows, a clear-cut, logging roads) on the shared improvement-ground path in `terrain.ts`, with the hex's own trees removed. A first attempt that kept a small sawmill yard in a clearing of the oblique forest did not land: it reads as a building in the woods, not as worked land.

The texture is procedural (`tools/art/managed_forest_texture.py`, seamless 512 px). Keep its palette in the map forest's warm olive and ochre: cool greens turned grey and murky under a territory tint.
