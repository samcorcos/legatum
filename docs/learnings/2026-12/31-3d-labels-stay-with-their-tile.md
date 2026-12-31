## 2026-12-31: a mark's offset on the 3D map must fit its tile as the camera shows it

- **A Stone medallion lay on the Iron Mine next door (#4497).** `resourceIcons.ts` offsets a medallion from the middle of its hex by shares of
  the hex on a flat screen. On the leaned map a tile is shorter, and smaller the farther up the screen it goes, while the medallion keeps its
  place as the view moves. `onOwnTile` brings the slot in, each frame, until the whole medallion is on its own tile. At
  the normal zoom a tile is hardly larger than the medallion, so only its middle is kept well inside: any nearer and it would cover the
  work or unit there.
- **Bukhara's sign hid a remembered farm (#4495).** Just over the roofs, a sign lies across the middle of the tile behind the town, and the
  wheat beside it does not say that anyone farms there. `render.ts::offWorks` moves the sign up, never sideways (see
  [fixed city banners](../../design/decisions/2026-12/29-fixed-city-banners.md)), until its lower edge is at the middle of a worked tile. It
  eases up and back down as the tile passes behind the sign: a plain "if they overlap" made the sign jump by its own height between two
  frames of a zoom. It reads only the player's view, so a farm that was lost out of sight looks the same.
