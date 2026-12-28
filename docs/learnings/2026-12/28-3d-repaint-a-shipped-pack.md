## 2026-12-28: A shipped 3D pack can be repainted without its source

- **Ask each texel where it lies on the figure.** A pack's paint is cut into hundreds of scattered patches, so its sheet can't be painted by hand.
  Rasterising the triangles over the sheet gives every texel a place, a direction and a bone. Paint is then a formula of those (strips
  round a thigh, rows of plates by height), and all three levels get the same picture. `tools/art/tabletop/units/pikes.py` does it.
- **Give the patches' edges the colour of the nearest point of the triangle.** Clipping the shares to 0 and 1 isn't the nearest point on a long
  thin triangle, and a hairline of old paint stayed along the pike.
- **Old colours still sort leather from metal**, but only after a blur of a few texels. Otherwise dark stains on steel count as leather.
- **A face under a brim needs three things together:** a narrower brim, a head tipped back 10 to 15 degrees, and lighter skin. The board
  looks down at 40 degrees, so paint alone changes nothing.
- **To change a stance, keep every bone's turn and move the joints.** Clips then still begin and end in the new stance. Hands and feet go
  where they went, and the elbows and knees take up the rest. Leaning the Pikeman's chest back by 4 degrees put his front hand out of reach of his thrust.
- **A torn coarse skirt is cheaper to make again than to mend.** Two plain bells took 1,176 triangles and 3,150 corners off the Tagmatic Soldier's close copy.
