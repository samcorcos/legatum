# Phone: the selection reveal moved the tapped tile out from under the finger

2026-12-12, #1570. After a map click selects something, `MapCanvas`'s selection reveal waits 420 ms and pans so the tile and a 100 px (about 2.5 hexes) margin clear the HUD. On a phone the unit sheet opens at the bottom, so tapping a garrisoned city mid-map shifted the map about 40 px even though the city itself was in plain view. A second tap at the same spot then hit the neighbouring tile and previewed an order for the garrison, instead of cycling to the city as the advisor's "Tap <city>" step expects.

Fix: at phone width the reveal moves the camera only when the tapped tile itself is covered. Desktop keeps the roomy margin. A unit test that wants to catch this must place the sheet so the tile is clear but its 100 px margin is not (top edge between about 45 and 100 px below the tile centre at zoom 0.9); a sheet far below the tile passes with or without the fix.
