# Live market board and Trade beside the map

2027-01-02, [#5361](https://github.com/samcorcos/legatum/issues/5361). Updates [the sections beside the map](../2027-01/01-empire-sections-beside-the-map.md).

**Decided by the maintainer:**

- **Trade opens beside the close 3D map without zooming out to the Empire view.** Clicking Trade or a top-bar material's Buy/Sell opens the Trade side panel beside the close map, even once the Empire view is unlocked. Clicking Cities, Army or Diplomacy from outside the panel (for example via `C`, the Cities button, a rival portrait, or the command bar) still zooms out to the Empire view even while Trade is open beside the map; switching tabs inside an already-open side panel stays beside the map, and opening Trade while already in the Empire view stays in the Empire view.
- **No price floors, ceilings or market manipulation.** The underlying world market rules and price curve stay untouched and purely driven by trades.
- **Make price swings, purchases and price history visible:**
  - Coloured green (`▲`) and red (`▼`) arrows and numeric deltas showing how much each material's price rose or fell last turn, plus `% vs normal` against its starting price so players can judge whether a price is high or low.
  - A 20-turn sparkline in each row of the Trade list.
  - On each material's page: Buy, Sell and any last-turn delta sit in the material header (adding no height above the trade form so the Buy/Sell button stays in view at 1000×600), and an interactive 20-turn price and buy/sell volume chart with the full Buy, Sell, Normal and `% vs normal` price strip sits directly below the trade form, showing who traded on each turn on hover, tap or arrow keys.
- **Clarify direct diplomatic offers beside the world market.** Frame empire-to-empire offers under **Direct trade offers** (*"Send a diplomatic offer over a road. Empires answer in 1–3 turns."*) and fold willing lump-sum offers worse than the world market into a collapsed disclosure unless already queued or refused.
