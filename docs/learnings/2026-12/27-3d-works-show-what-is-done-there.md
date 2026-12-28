## 2026-12-27: A land work reads at normal zoom by what is worked there, not by its building

- **Seen:** at zoom 1.25 a 3D Pasture was a brown shed and two loose pieces of fence, and a Lumber Mill a dark roof. Every shed looks alike at 80 pixels a hex.
- **What made them readable:** the thing the work is for, large and pale against the ground. A herd in a closed pen; a pile of trunks with fresh cut ends beside sawn planks; a mouth in a hillside with a track out of it.
- **Dark speckled timber turns to clutter.** So the paint `timber` is the painting's own boards made about twice as pale and greyer (`PALE` in `kit.py`).
- **Before a long bake, do a dry one.** Without its light (`kit.openness` returning ones) the whole pack builds in a minute or two, and shows whether the sheet is full and whether a work leaves the middle free. `Feet::distance` takes off 2.1, so no covered square's middle may lie nearer than 12.1.
- **`mesh.v` may not pass 2 MB** (`tools/gates/hygiene.py`), and this pack is close to it. `kit.bake` drops the sides nobody can see: those that face the ground, and those with no sky at all, buried between blocks. That is about a tenth of the corners.
- **A work is seen from every side.** A road or a river turns it, up to half round. A hill with a cut in it then shows its bare back. Low ends let the view in over them, and the ground is worn only before the cut, so that the back keeps the land's grass.
- **Animals this small may be scripted** (`docs/design/decisions/2026-12/28-tiny-still-animals-may-be-scripted.md`); larger ones need a source model.
- **What lives goes when a work is pillaged.** The whole model is only blackened, which left burnt cattle in the pen. `Work.gone` marks faces that `still` in `models.wgsl` leaves out then.
- **A dark mouth needs a pale face round it.** The Mine's shape was right, but at zoom 1.25 its brown rock, brown timber, brown spoil and brown yard ran into one heap. Pale rock and a lighter yard, with the same shapes, made the mouth the first thing seen.
- **A side was drawn twice when its plane fell on a rounding edge.** `Work.hull` found the sides of a solid by their planes, rounded to two places, so one side could come out as two equal ones: 1,700 triangles over the pack. It now tells sides apart by the corners that lie on them.
- **Before scripts go public, cut what didn't ship.** The ruins' script came over with its rejected designs, which `docs/design/decisions/2026-12/24-3d-art-may-be-public.md` leaves out. The review caught it.
