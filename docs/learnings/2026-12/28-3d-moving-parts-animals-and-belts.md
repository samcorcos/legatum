## 2026-12-28: Moving parts on the 3D map: animals, belts and wheels

- A corner's last byte is its part, from 1 to 127. 128 more marks the herd, which is gone once the work is pillaged. So a cow can have
  parts that move.
- A neck needs no skeleton. The grazing and the standing cow share their corners, and one turn about one place takes the grazing head to
  the standing one. Each corner of the neck turns by a third, two thirds or the whole of it, as the two poses say (`stock.necks`).
- A load on a belt goes back unseen by shrinking to almost nothing (0.01, not 0: a direction still needs a length).
- `bake` leaves out sides that face the ground. A wheel turns them up, so it is built with `over=True`, and it must not touch the ground
  where it is built.
- `mesh.v` has a cap of 2,000,000 bytes (`tools/gates/hygiene.py`). Thin rails and posts marked `fine` stay out of the far level, and that
  makes the most room.
