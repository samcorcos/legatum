## 2026-12-28: Redressing a 3D soldier

The 3D Pikeman went from the plate of 1500 to the mail and surcoat of about 1300 (#3808) on the same body, hands and strike.

- **A new skirt changes what the old fall may do.** The short plate skirt had room for his right heel as he folded up. The knee-length
  surcoat did not: heel and shin came out through its back for a few rows. His foot now starts to slide earlier. Count the legs against
  every layer of cloth again after any change of dress, also in the two far copies.
- **A sleeve with a bare shoulder wants one piece.** A cap over the shoulder, which plate or lamellar needs, looked like a stump in mail.
  `sleeve` in `pikes.py` starts level inside the body, turns at the joint and follows the arm.
- **A slit needs its own weights.** `shell(..., slit=True)` in `pike_figure.py` gives each edge at the front to its own leg, so the surcoat
  opens as he steps. With weights by place alone both edges moved together.
- **An old face can keep its shape and lose its paint.** The first packs' faces are cut in sixty scraps on the sheet, so their edges were
  jagged close up. `keep(..., anew=)` in `pike_figure.py` makes one skin of them, wrapped round the head, and `face` in `pikes.py` paints it.
- **A straight line on a dome is a part, not paint.** Painted ribs wander where the triangles narrow to the crown. A thin rod does not.
- **A wrist and its elbow must be on the same side of the shaft.** In both pike thrusts the forearm lay through the shaft. Moving the pike
  was not enough: the wrist went round below it while the elbow went over the top, so they had to cross. The key `aim_r` now takes the wrist
  over the top too, `elbow_r` lifts the elbow out behind, and the shaft runs about 1.5 units further from the hip.
