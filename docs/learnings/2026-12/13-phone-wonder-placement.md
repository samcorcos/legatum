## 2026-12-13: Check placement with a selection sheet and city banners

- At both phone widths the selected city’s sheet triggered the two-row advisor grid during wonder placement (#1804). The hidden title left the seal in a third row. Keep placement and dialog instructions in their own flex row.
- A parent opacity of 0.35 made the map show through even opaque HUD children. Dimming with brightness keeps the city names behind the bars. For a repeatable browser test, offer only the Marib Dam sites in the displayed city view so the WASM advisor guides a real tile choice.
