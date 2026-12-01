## 2026-12-01: The advisor ring kept the previous card's box when a new tile target was off the map

- `ui/Advisor.tsx::AdvisorRing` measures its target every frame and calls `setRect` only when the measured key changes. It started from `last = ''`, the same key as "nothing found". When a new card pointed at a tile that was not on the free map (under the right sidebar at 1000x600, or off screen), the first measure was null, the key matched `''`, and the old card's ring box stayed on screen with nothing under it.
- Found while touring the one-time barbarian guns card (#675): its camp sat under the sidebar at 1000x600, and the ring from the turn-1 card was left floating over empty map.
- Fix: start `last` from `null`, so the first measure for every target is applied. `AdvisorCard.test.tsx` switches the ring from a visible control to an off-map tile and expects no ring.
- For tour fixtures: a tile target must be on the free map at 1000x600 (not under the sidebar), or the shot shows no ring. Stage it west of the unit or city.
