## 2026-12-27: On the 3D map a Quarry and a Mine are dug into a rise, not stood on the land

- **A work that is dug needs land to be dug out of.** The board's ground is too coarse to cut (its yards level a hex, they can't
  give it a face), so `tools/art/tabletop/digs.py` brings the rise with the model. Its skin takes the land's own paint through the
  corner's third extra byte, more of it towards the foot, so it stands on any ground without an edge.
- **An even arc of even blocks reads as a theatre, then as masonry.** What made it a quarry: faces in a few straight stretches that
  meet at corners, each bench following its own line, blocks set back or missing, and beds and cracks instead of brick joints.
- **Rock is sharp where a few broad faces meet.** Points thrown on a ball and wrapped give a potato. Wrapping a foot and a smaller,
  tilted top gives a slab of bedrock.
- `kit.openness` leaves out rays below a face and triangles behind it. Neither can change the result, so the other works' pictures
  must stay the same: compare a pack built before and after any change to the kit.
