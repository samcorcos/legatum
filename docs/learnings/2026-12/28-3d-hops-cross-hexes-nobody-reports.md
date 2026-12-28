## 2026-12-28: a hop crosses hexes that its event doesn't name (3D map, #3730)

- **`UnitMoved` holds only the two ends of a hop.** A unit that passes over friends who stay put moves in one step (`path::hop`), and the map draws it as one
  straight line. Code that asks "who shares a hex on the way" from the ends of each step misses the hexes between. In `app/src/map/unitPoses.ts`,
  `groundOf` takes every hex under the drawn line, on both sides of it, since a hop round a corner runs along the edge between two hexes.
- **Making way for one can mean stepping in front of another.** Before the partner of an attacker made way (#3639), a unit hopping through passed him at 16.91. After, 2.21.
  A sweep over what two units do doesn't find this: try a third who passes by too.
- **Still open:** whoever passes two units in one hex goes round them one at a time, and in a fight may brush one of them. Walks do so as well as hops (#3730).
