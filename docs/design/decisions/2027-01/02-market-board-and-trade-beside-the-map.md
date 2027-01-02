# Live market board and Trade beside the map

2027-01-02, [#5361](https://github.com/samcorcos/legatum/issues/5361). Updates [the sections beside the map](../2027-01/01-empire-sections-beside-the-map.md).

**Decided by the maintainer:**

- **Trade opens without moving the camera.** *(Updated 2027-01-02 by [02-empire-management-workspace.md](02-empire-management-workspace.md), [#5377](https://github.com/samcorcos/legatum/issues/5377): clicking Trade or a top-bar material's Buy/Sell now opens Trade inside the full-screen Empire Management workspace instead of a 352 px side panel, still without zooming out or moving the camera; there is no separate side ticker for Trade.)*
- **No price floors, ceilings or market manipulation.** The underlying world market rules and price curve stay untouched and purely driven by trades.
- **Make price swings, purchases and price history visible:**
  - Coloured green (`▲`) and red (`▼`) arrows and numeric deltas showing how much each material's price rose or fell last turn, plus `% vs normal` against its starting price so players can judge whether a price is high or low.
  - A 20-turn sparkline in each row of the Trade list.
  - On each material's page: Buy, Sell and any last-turn delta sit in the material header (adding no height above the trade form so the Buy/Sell button stays in view at 1000×600), and an interactive 20-turn price and buy/sell volume chart with the full Buy, Sell, Normal and `% vs normal` price strip sits directly below the trade form, showing who traded on each turn on hover, tap or arrow keys.
- **Clarify direct diplomatic offers beside the world market.** Frame empire-to-empire offers under **Direct trade offers** (*"Send a diplomatic offer over a road. Empires answer in 1–3 turns."*) and fold willing lump-sum offers worse than the world market into a collapsed disclosure unless already queued or refused.
