# Three browser tests that failed at random (2027-01-02)

The first full run after #5332 had three new failures. Each test also passes some of the time. Refs #5354, #5355, #5356, #5256.

- **What the game does by itself must not undo what the player just did.** A tenth of a second after an order the game goes on to the next unit, and choosing a unit closes the side panel. So a panel opened in that moment closed again. Every such move now asks `panelOpened()` first (`app/src/map/empirePanelShown.ts`).
- **A test that places cities needs a fixed map.** On a random map another empire's city can stand too close, and the engine rightly refuses the new one. Use `setMapSeed`.
- **Count frames as well as time when the game waits and then draws.** The advisor's card stays where it is for 400 ms after the map rests, and the test looked after 500 ms. With frames of 70 to 100 ms the card had not moved yet. Slowing the processor did not show this. Long frames did: a `requestAnimationFrame` loop that keeps the page busy for 50 to 100 ms failed 9 of 15 times, as on the hosted runner. Count only the few frames after the 400 ms: 30 frames from the start would let a card that is seconds late pass.
