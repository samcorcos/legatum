## 2026-12-31: Moving a rider's resting pose: read joints from true turns, and blend a hold about the grip

- The march legs of the packs without a `gait` in their manifest (Horseman, Cataphract, Knight) are written for `march::prepare` to undo. They are not true rotations. Joints fitted to those rows were wrong (a shoulder far outside the horse), and the horses stood on bent forelegs. `rests/riders.py` fits the joints of those packs to the strike and fall rows instead.
- When a hand and its weapon are blended from one pose to another, the blend has to turn about the grip. Turning about the wrist let the grip drift 0.28 out of the fist while he still held it. `riderFall.test.ts` stopped at an earlier failure in the same test, so it did not name this one.
- A fall that starts from a lowered weapon needs a longer, softer start. The jump limit in `riderFall.test.ts` (0.5 units of change per row) was kept, and the poses were changed to meet it.
