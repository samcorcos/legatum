## 2026-12-25: Which hexes the 3D ground takes its colour from

- **Borders between lands wander** by up to 13 units, or the edge of a desert traces its hexes. The middle of a hex shows its own ground, so a player can rely on it (since 2026-12-30 the change is wider: `30-3d-how-far-grounds-may-melt.md`). Unexplored land has no say.
- **A river lies on a border,** so that mix swung it wholly to one bank and it changed colour for no reason. `kinds_at` reads the hexes on both banks as they lie.
- **Worn ground under a land work asks only its own hex,** so it has to fade out before the edge (`worn` in `ground.wgsl`), or it ends in a straight line. Its shape comes from the model's own footprint.
- Dark earth that looks right on grass looks burnt on sand, and burnt ground is what a pillaged work shows.
