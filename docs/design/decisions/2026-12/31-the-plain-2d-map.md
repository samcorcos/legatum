# How the plain 2D map looks (2026-12-31)

**Chosen by the agent, open to the maintainer's correction.** It carries out his decision that [the 2D map becomes plain and fast](31-2d-map-is-plain-and-fast.md) (#4843).

- **Land:** each hex has one flat colour for its terrain. An empire's land is tinted in the empire's colour with a line inside its edge. Land out of sight is paler. Trees, hills, peaks, sand and frost are small symbols.
- **Units:** a counter in the owner's colour with the unit's own icon and era. Soldiers are square and civilians are round. The edge is dashed for an empire you haven't met.
- **Cities:** a disc in the owner's colour, inside a stone ring once the city has Walls. The ring is dashed while Walls are being built.
- **Improvements, camps, ruins and wonders:** a round badge with an icon. A pillaged improvement is crossed out.
- **Nothing on the land moves by itself.** Water glints, smoke, marching dust and animated figures are gone from the 2D map. Moves, attacks, damage figures and alarms still play, and so do the light on finished Walls and the wash over newly claimed land.

**One definition.** The colours, symbols and sizes are in `app/src/map/mapLook.json`. It is plain data, so the 3D renderer's Empire view (Rust) can read the same file.

**Looks compared** on late saves at 1000x600 and 1440x900:

- **Country colours on paper**, like the Empire view prototype. Rejected: Grassland and Plains looked the same, and a player settles and improves by terrain.
- **Terrain colours with a light tint.** Rejected: it was hard to see who owned what.
- **Terrain colours with a stronger tint.** Chosen.

**The paintings stay in the repository for now.** The setup screens, panels and Guide use many of them. Deleting the unused ones is step 3 of #4843. (Done 2027-01-01: the animated unit sheets, the coast, sea, field and rock textures, the log stacks and two accents are gone. What the 3D map, panels, Guide and films use stays.)
