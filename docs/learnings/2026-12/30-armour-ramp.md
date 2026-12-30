## 2026-12-30 — Keeping a carrier ramp on the ground during recoil

The carrier's rear ramp stayed attached at the hinge while the free end sank 0.28 map units into the stone. The old calculation added the hull pitch twice. When the nose rises, the hull already tips the ramp down. Subtract that pitch from the desired angle before applying the hull transform.

Changing the sign alone left a smaller error. As the hinge drops, contact switches between the two corners of the bevel at the end of the ramp. Solve the angle for each corner and use the smaller angle, where the first corner touches. In `tools/art/carrier/hinge.py`, measure the lowest point of the finished ramp against the stone in every firing pose at both detail levels. A test of the hinge alone missed both errors.
