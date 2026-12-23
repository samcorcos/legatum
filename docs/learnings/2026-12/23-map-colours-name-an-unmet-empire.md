# The map's colours and emblems named an empire you hadn't met

Date: 2026-12-23
Issue: #2805.

- **Cause:** the text checked contact, the map didn't. Fogged land shows its current owner, so an unmet empire's borders wore its colour and its cities its emblem.
- **One place per side.** On the web every empire colour comes from `theme.ts::seatColorFaction`, so `setSeatFactions` takes the seats to hide. In Rust the map has three colour tables (`pieces::Seats`, `scene::Owners`, `terrain::border_colors`): change all three together.
- **No mid-neutral is free for "unknown".** Only near-black and near-white greys clear the 10 that `map/seatColors.test.ts` asks between two peoples (`#888888` is 8.5 from Germany's steel, and 7.7 from India with deutan sight). So the sign is a shape: a dashed line and a "?".
- **Meeting changes no tile.** Painted land is cached by what each tile holds, and contact isn't in that signature. Both painters compare the owner's hidden state (or border colour) too, or the land stays grey after you meet.
- **Sprite caches were keyed by player id.** A sprite whose colour can change during a game needs the colour in its key.
- **The setup screens paint a world that isn't a game.** `WorldBackdrop.tsx` casts a cut-down object to `PlayerView`, so reading a new view field in `TerrainCache` compiles, passes the map tests, and crashes Single Player. Open the setup screen, not only a saved game, after changing the painter; `worldBackdrop.test.ts` now covers it.
