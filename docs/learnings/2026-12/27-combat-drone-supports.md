## 2026-12-27: The Combat Drone's supports stayed behind when it moved

- **Cause.** Every corner of the three supports was weighted to the stone, so the drones moved off them: in a strike the front support came through its hull and a rear drone left its support, and in a fall the poles stood up to 19.2 units above the drones. Weighting only the top ring of each support to the hull bone ties them together. The support then stretches and shortens between a still foot and a moving tip.
- **Check attachment in the hull's own frame.** The hull tips as it falls, so "above" and "below" on the map no longer say whether a tip is inside it. `tools/art/combat-drone/check.py` turns each pose back first, and does so in all 67 poses at both levels.
- **The 3D packs are wound clockwise.** A cross product in the usual order points into the model. Compare with the stored normals before calling a face inside out.
