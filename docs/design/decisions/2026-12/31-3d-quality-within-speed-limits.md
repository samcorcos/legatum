# Better 3D graphics may cost speed, inside fixed limits (2026-12-31)

**Decision (user).** After looking at Civilization VII again he found our map far behind it, and asked for a loop that would get us
there. Three things follow.

1. **The rule against added cost is gone.** Loop 5 said graphics time, draw calls and download may not rise. He replaced it: "only
   added cost if it is worth it and stays within performance SLAs that work on my computer", with a fixed limit of 60 frames a second
   on his Mac.
2. **The loop covers the whole map, not only units:** "whatever else is required to give the same feeling of quality". Units and the
   rest of the map share the work ("let's do some of both").
3. **Players get a visible graphics quality setting,** because built-in graphics chips are already too slow at full detail.

**Cities.** He is content with them at play zoom. Zoomed in, they should look more like a Civilization VII city. He suggested showing
different detail at different zoom levels. They reach no further into neighbouring hexes than they do today
(`28-3d-houses-are-one-size.md`).

**Chosen by the lead, open to change.** The exact limits beyond 60 frames a second: 14 ms of graphics time a frame on the Mac, so there
is room to spare, and 30 frames a second on Intel UHD 770 graphics at 1440x900 on the Low setting. Which changes are timed on the Mac
before they merge (close-up detail, or more than 5% added graphics time). The two-thirds split of the drawing queue between units and
the map. The 12 fixed views and the 8/10 finish line for map quality.

**Why the old rule had to go.** It allowed only changes that were free, so a richer city could not pass, however good it looked. The
distinct models of a whole town style come to about 4,000 to 12,000 triangles at their finest, so there is little detail to see close
up.

**Unchanged.** The painted-miniature style (`24-3d-units-are-painted-miniatures.md`): Civilization VII sets the level of finish, not the
look. A readable map still wins over a beautiful one. The limits and the method are in `docs/ops/loops/3d-units.md`. Issues #4454 (cities) and #4455 (setting).
