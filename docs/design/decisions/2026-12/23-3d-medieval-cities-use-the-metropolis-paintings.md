## 2026-12-23: 3D medieval cities use the metropolis paintings at city size

- **Decision (lead):** on the 3D map a medieval city-size town is drawn with `medieval-metropolis`, `-v2` or `-v3` at city size. `medieval-city`, `-v2` and `-v3` are not used in 3D. The 2D map is unchanged.
- **Why:** those three paintings carry a town wall of their own. A city with Walls showed two walls, and one without Walls looked defended. Walls must tell a player at a glance whether a city is defended.
- **Rejected:** no modelled ring round them (a city with Walls looks the same as one without), and cutting the painted wall away (an open city is left with cut-off houses).
- **Growth:** a town keeps the same painting number from city to metropolis, so it grows instead of changing into another town.
- **Cost:** a medieval city and metropolis differ only in size in 3D, and a medieval city does not match its 2D painting.
