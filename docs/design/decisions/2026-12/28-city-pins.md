# City pins: plan your next cities on the map

2026-12-28, user. He asked for the pins that serious Civ 6 players add with the Detailed Map Tacks mod, placed above the minimap or somewhere quiet, "because most people wont use it, but serious players will". Asked how he uses them: "honeslty i use it pretty much entirely for city placements".

- One Pins button (N) on the lens bar above the minimap; on a phone, in the Lens sheet. It turns on the Settle shading. Click a green tile to pin a city, click a pin to remove it.
- Pins count each other. While pinning, a pinned site counts as taken: tiles too close to it lose their shading and the top three move on. This is what Civ's mod can't do by itself, and it is the point of planning several cities at once.
- Pins stay on the map in every lens. A pin turns red when the engine's founding rule says a city can't go there, and goes away once a city stands there.
- While pinning, a right-click or a drag gives no orders and the advisor's lessons wait, because every map click belongs to the pins.
- A pin is a private note in the browser, kept for each game and player. It is never an order and never in the game state or a save file, so it does not follow a save to another computer.

Left out on purpose: pins for wonders, improvements, attacks and notes, a pin list, sharing with a teammate (Ping does that), and a show/hide switch. He does not use them, and each adds a choice to every click.

The engine's `reserved` list for `settlement_sites` changes only the top three, not which sites are scored, so the app removes the sites too close to a pin itself (`map/useMapLens.ts`). (#3858)
