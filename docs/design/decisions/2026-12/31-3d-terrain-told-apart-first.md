# On the 3D map, telling terrain apart comes before variety (2026-12-31)

**Decision (user).** On several kinds of hills and mountains: "the most important thing is that you can easily distinguish between different types
of" terrain. Every kind needs "some consistency, to make sure that they're visually distinct, and similar in some way. But you can have
some diversity there." He found mountains and hills easy to tell apart in the rough pictures.

**What it means (lead).** Each terrain has fixed marks that all its kinds share. Colour, rock and outline may vary round them.

| Terrain | Every kind has |
| --- | --- |
| Mountain | clearly the highest land, a broken skyline of peaks or domes, bare rock or snow at the top |
| Hills | low, with a flat or rounded top covered by the ground around it, and no peaks |

**Check.** Before a new kind ships, fresh judges name the terrain of marked hexes at normal zoom (1.25x), with all kinds mixed, in sight and
remembered. One Mountain taken for Hills, or the reverse, sends that kind back.

**Issue:** #4468.
