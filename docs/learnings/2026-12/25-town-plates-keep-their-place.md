## 2026-12-25: A mark that chooses its place anew each frame hops

The [fixed banner decision](../../design/decisions/2026-12/29-fixed-city-banners.md) supersedes the moving plate placement described below.

- On the 3D map a town's plate steps aside for units, wonders, plates and panels. Choosing the best place in every frame gave 44 hops a second while the map moved, because two places are often almost equally good.
- While the map moves, a plate keeps its side as long as the place stays free. At rest it changes only for something clearly better. Now 0 to 1.4 hops a second.
- Whether the map is moving belongs in the key of the cached plates, or the frame that comes to rest is never worked out.
- Weigh what a plate hides by the share of the thing, not of the plate. A city under attack chooses first, and every other plate makes way for it.
- A plate that steps aside must not land nearer to another town than to its own, or it names the wrong one. With no such place it shrinks, then goes.
- Measure it as a hand moves: small steps, 60 a second. A coarse pan shows other numbers.
