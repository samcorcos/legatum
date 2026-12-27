## 2026-12-27: Borrowing one 3D unit's body for another

- A pack does not name its joints, but they can be found: two linked bones agree on where their joint is in every pose. Solving that over all poses gives each joint to a few millionths of a unit (`joints` in `tools/art/carrier/build.py`). With the joints known, arms and legs can be posed again without Blender or the original rig.
- Clothes and kit are separate pieces that hang on different sets of bones, so a pack's 1940s webbing, beret and rifle can be left behind by naming the bones to keep.
- Anything built out behind a vehicle must be checked over every pose, not only at rest. The recoil tips the hull and pushed the toe of the ramp under the stone. The script lifts the hull by that amount in the strike and the fall, and stops if the resting or driving pose needs it.
- A unit's `base.rest` decides which side players normally see. The carrier rested with its nose toward the default camera, so an open rear would have been hidden.
- To compare versions of a model in the running game, lend each one to another unit's pack and stand them side by side in one page. It needs one page load instead of one per version, and every version gets the same light and view.
- A dev server shows the 3D map only when it was started with `VITE_LEGATUM_MAP_PREVIEW=1`. Without it `?map3d=1` is ignored, and `data-map-status` on the map's canvas stays `off`. Look at that before blaming a slow machine: with the flag the map came up in 44 seconds under heavy load.
- A figure on a vehicle must be judged in the running game. The soldier read well in offline renders and vanished in the hull's own shadow at 1.25x. Lighter cloth, a darker ramp and a rear turned further toward the player fixed it.
