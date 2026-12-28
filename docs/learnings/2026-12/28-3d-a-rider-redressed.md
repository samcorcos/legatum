# 2026-12-28: 3D: giving a finished rider new clothes and a new head

From turning the 3D Horseman into a plain levy (#3776). Builder: `tools/art/tabletop/units/riders-early.py`.

- **The sun draws the next coarser copy, so a coarser copy that stands proud stains the finer one.** Dark specks and a dark patch on the blanket looked like bad paint, bad normals or holes. They were shadow: `board.rs` gives the shadow pass one copy coarser than the eye sees, and wherever that copy bulged past the visible skin it shaded it. Draw the middle and far copies' large round parts in along their normals (0.17 and 0.30 units were enough here).
- **Borrow a head by direction.** The Spearman's face is scattered over his own sheet, in different places for each copy. Take his nearest copy, look at it from the middle of the head in every direction, and store that as one patch. Every copy then finds its place in the patch by direction, so all three wear the same face. Give the front more room in the patch than the back.
- **Take off kit, and look for holes.** Under a stud, a strap or an old thigh the mesh had no skin, or a dent. `closed` fills small holes and `smoothed` mends the light.
- **Old paint is no guide where an old part has gone.** The coat takes mane and tail from the old drawing, but near the poll and on the tail it kept pale or brown bits. There, choose the colour by place.
- **A shield on the back is carried by the chest's bone.** It then clears his arms in every blow, and only the fall needs a change: the rider had to be thrown farther, or the rim cut into the horse's head.
- **Another builder may read your pack from the working tree.** `tools/art/caravans/horse.py` takes the packhorse from `unit-horseman`, so building the caravans again needs that path pinned to an older commit first, as `chariot.py` does. The shipped caravans are not touched. Search `tools/` for a pack's name before reworking it.
