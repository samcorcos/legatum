## 2026-12-31: Two passing steps per hex for foot soldiers (Refs #3745)

- **Keep the arms at their old pace.** Each foot swings twice in the two hexes it takes the arms to complete
  a round. The trailing foot passes the planted foot, which slides back under the body. At 1.25× both blind
  judges preferred this walk in seven of eight comparisons. They saw the old figures glide. At close zoom
  the supporting foot still slides across the moving stone.
- **Close the stride before a blow.** In 130 views of 32 recorded turns, 11 hits and eight strikes interrupted a
  march. A Scout's foot could jump nearly 18 px back to rest in one frame. Ease toward the standing pose
  over the last 210 ms and keep the blow on its original frame. Check the preceding frames too, since a
  short blend can simply move the jump earlier.
- **Give the knee a measurable position.** With a pure hinge, any point along its axis fits the same rotations.
  In `tools/art/tabletop/steps.py` the shin turns one degree farther outward than the thigh. That lets the
  joint test recover the knee from the poses and check that both bones still meet.
