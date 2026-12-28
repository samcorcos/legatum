## 2026-12-28: Cattle small enough for a land work still start from a source model

- **Judge a small animal at the closest zoom, 4.8.** A cow in the pen is about 8 pixels long at zoom 1.25, 17 at 2.6 and 31 at 4.8, and twice that on a dense screen. Scripted cattle passed at the first two and failed at the third (#3571, #3614).
- **Share corners on a round animal.** `kit.bake` gives every face of a building its own corners and its own piece of the sheet. A sculpt put through that would get 160 triangles for 480 corners. With shared corners, smooth directions and one coat picture, fewer than 480 corners carry 624 triangles. `Work.beast` in `tools/art/tabletop/kit.py` does this.
- **One shape, several animals.** Reduce the standing cow once for each level, then bend the neck of the reduced mesh. The poses share one set of triangles and coat places, so three poses and four coats cost four 256-pixel pictures.
- **Coats come from the source's own marks.** Sorting its picture into patch and ground by how red it is, then dyeing the two apart, gives natural brown, pale and dark coats with the same ragged edges. Patches drawn from noise looked cut out.
- **What lives goes when a work is pillaged.** The rest of the model is only blackened. `Work.herd` marks its corners in `extra.w`, and `driven_off` in `models.wgsl` leaves them out.
