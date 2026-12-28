## 2026-12-28: New hands, sleeves and weapons on an old 3D figure (#3745)

- **A finished pack can take new parts without its source model.** `tools/art/tabletop/units/figure.py` splits a pack into its joined pieces, drops the bad ones and hangs new skins on the same bones. Hands, sleeves, boots, straps and rifles cost about 3,000 triangles; thinning the old coat and pack paid for them.
- **Set the new standing pose in the joints, not in the clips.** Row zero is always the rest pose, so moving `pack.J` (wrist, elbow) before the new parts are built is all that a new stance needs.
- **Make the hand from what it holds.** A `Hand` is placed by its grip, so its fist closes on the staff, strap or stock by construction. The wrist and elbow follow from it.
- **Piece numbers change when the stance does.** `Pack.near` numbers pieces by place, so list them after `Pack.stand` has run. A list taken from another stance left an old hand inside the new one.
- **Dark angular spots on cloth are cast shadows**, not paint or bad triangles. They were on the old packs too. Check with a false colour before repainting.
- **Painted straps look torn close up**, because their edge follows the texels. A thin strip of its own laid over the coat (`Figure.over`) is clean and takes under 120 triangles.
- **A second hand on a weapon needs its own check.** The first hand carries the rifle and the second arm is only drawn in to its reach, so it can miss without any error. Measure the grip's distance from the stock, and the forearm's, in every row while both hands hold it. A palm from below keeps the wrist clear.
