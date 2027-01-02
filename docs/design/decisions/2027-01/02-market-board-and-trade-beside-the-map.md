# Live market board and Trade beside the map

2027-01-02, [#5361](https://github.com/samcorcos/legatum/issues/5361). Updates [the sections beside the map](../2027-01/01-empire-sections-beside-the-map.md).

**Decided by the maintainer:**

- **Trade opens beside the close 3D map without zooming out to the Empire view.** Clicking Trade or a top-bar material's Buy/Sell opens the Trade side panel beside the close map, even once the Empire view is unlocked. Clicking Cities, Army or Diplomacy still zooms out to the Empire view, and clicking Trade while already in the Empire view stays in the Empire view.
- **No price floors, ceilings or market manipulation.** The underlying world market rules and price curve stay untouched and purely driven by trades.
- **Make price swings, purchases and price history visible:**
  - Coloured green (`▲`) and red (`▼`) arrows and numeric deltas showing how much each material's price rose or fell last turn, plus `% vs normal` against its starting price so players can judge whether a price is high or low.
  - A 20-turn sparkline in each row of the Trade list and an interactive 20-turn price and buy/sell volume chart at the top of each material's page, showing Buy, Sell and Normal prices and who traded on each turn.
