# On the 3D map houses are one size, and large cities grow past their hex (2026-12-28)

**Decision (user).** A city of 10 with Walls looked smaller than a small Ancient town, because its houses were drawn at about half
the size. "Keep scale consistent across all cities", and "it's ok if the bigger cities grow beyond the border of the single hex
that they're in". The largest may reach about 40% into the hexes round it, smaller ones in proportion, and Walls go with them.

**What it means (lead).**

- **One house.** An ordinary house has the same bulk in every town, whatever its age, people or size. A larger city shows more
  houses, never smaller ones. Walls and
  their towers are one size too.
- **Four sizes.** A town's room grows at the sizes where its look already changed. A small town keeps well inside its hex; the
  largest open one is about one and a half hexes across at its widest up to the Renaissance, and 1.8 in the Future. Walled towns
  get a little more room, but Walls run straight between their corners.
- **What it gives way to.** A city stays out of land the player has not seen, water, mountains, wonders, landmarks, camps, ruins and
  other cities. On such a side it stops at its own hex. Roads and units in the next hexes keep their places.
- **Next door.** Trees, fields and works in the neighbouring hexes make room. A mine or a camp turns to its far side.
- **The garrison** of a city well past its hex stands in the middle. Two units stand there side by side. Low houses and gardens fill
  the middle while it is empty (`29-3d-city-middles-are-filled.md`) and make way, with whatever else is under a piece, until it leaves. A smaller town's garrison stands outside, before the houses, as before, also when the corners of its Walls pass
  the hex; two units stand beside each other there, and siege gear on its owner's right.
- **A unit on the next hex** never stands among the houses of a large city. Those under its base make way while it belongs to that
  hex, and come back when it leaves, as for the garrison. Only a city that loses or regains a building is put together again.
- **Towers never hide a unit.** Where a building higher than an ordinary house stands between the viewer and a unit, or its siege gear,
  it opens in a soft round window that goes with the unit. Streets, houses and all shadows stay whole. Only a city with a building
  over 16 units high has windows: mostly those from the Industrial Age on. A city opens at most 12 at a time, and one frame 64.
- **Caravans** come out at the gate of such a city, not among its houses.
- **What it costs.** The houses of a walled town came to 21,317 triangles near (an Ancient town) and 7629 far (a Medieval metropolis)
  at the most, over seven hexes and three sets of roads. That is a sample, not a budget the game enforces; the test fails above
  22,000 and 8000.
- **Only the picture.** A city is still one hex for every rule and every click. The 2D map does not change.

**Replaces in part** `27-3d-towns-stand-in-the-land.md` (a town keeps to its hex) and `27-3d-walls-follow-the-town.md` (the Walls
leave room before the next hex, and the counts of houses).

**Changed the same day.** That one house is 25% smaller in every city, so that a city holds more (`28-3d-late-cities-have-a-skyline.md`).

**On 2026-12-31** the user confirmed this rule and made the one house 1.5 times as large, with fewer of them (`31-3d-fewer-larger-houses.md`).
