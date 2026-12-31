# The 2D map becomes plain and fast (2026-12-31)

**Decided by the maintainer.** The game has two kinds of map: "There's like highly detailed mode, and then there's like extremely performant, but low detail mode, much more like the tactical view, or the strategic view, whatever it's called, in civilization."

- **3D is the beautiful one.** It is the default.
- **2D is the functional one.** It is "more like a game and like a board game, but not like a detailed board game": flat hexes, "no units, just icons of units, just the icon like we have on the flags". It no longer tries to look realistic.
- **Strip detail from it.** The detail was added "to try to make up for the fact that it was two dimensions". Now it is "a compromise in between that I don't really like anymore."
- **It should look much like the far end of the [Empire view](31-zoom-out-to-the-empire-view.md).** "We should really try to match those 2 concepts to some degree, so we don't have to reinvent the wheel on the UI there."

**Chosen by the agent, open to his correction:**

- **One set of symbols, colours and sizes** for units, cities, borders and land, used by both the 2D map and the Empire view.
- **Only the look gets simpler.** Everything a player can see or do on the 2D map today stays possible: yields, resources, improvements, damage, roads, borders, routes, forecasts, lenses and fog.
- **It must be measurably faster** and download less. Compare drawing time and download size before and after.
- **The desktop app needs 3D first,** or it would lose its only detailed view. It [has it since 2026-12-31](31-desktop-app-3d-map.md).

**Replaces** the lines in the [December 27 decision](27-2d-map-stays-as-the-strategy-view.md) that keep the 2D picture as it was, including "Anything the 2D map draws or loads stays". The 2D map is still permanent, for slower computers and for players who prefer it.
