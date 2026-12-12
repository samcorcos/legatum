# Map cards: city banners weigh less than panels

2026-12-12, #1620.

`placeCard` used to count city name banners as panels (weight 100 each). At 1000x600, with the target one tile below a unit that stands beside a city, every spot beside the target covered the unit, the unit panel, the minimap or a banner, so all costs tied at 100 and the far left edge won, over the unit panel. Banners now weigh 50 (`BANNER`), and the map's top and bottom strips in the target's column are tried before the side edges, so the card covers a city name above the unit rather than the controls in use.

To reproduce placement bugs, a unit test with guessed boxes is not enough: the real avoid list includes every city banner on screen. Check in the real app (`e2e/walls.spec.ts` lethal case) at 1000x600.
