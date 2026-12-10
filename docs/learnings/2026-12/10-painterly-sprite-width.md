# Keep wide painterly sprites inside their tile (2026-12-10)

Scaling a packed sprite from height alone made low tanks and prone infantry wider than the hex. The atlas can also be wide because an attack frame extends a weapon, so the cell size alone does not give the standing silhouette.

Measure the widest opaque idle or movement frame around the pivot in both facings. Keep the existing height target for figures that fit, and limit the scale by the measured width for broader figures. Use that one scale for every cycle so a unit does not jump size on attack. The atlas pivot still lands at the same point.
