## 2026-12-28: Standing clips for the 3D map's animals

- **A rider leans about his waist, so a long lance multiplies it.** At the strength chosen for people on foot, the tip of the
  Cataphract's lance went 10 units, and his head 4.5. Half the turn gives his head the 2 units a foot soldier's has, and a lance that
  leans less than his chest, about his grip, stays under 2.6. Measure each part of a figure, not only the farthest corner of the first one tried.
- **A pack without a march froze as it moved.** The renderer dropped the standing clip whenever a unit had a movement, and the War
  Elephant has none for marching. It now stands as it glides (`board.rs`).
- **No licensed horse clip was needed.** The shipped horses have a neck, a head and one or two bones of tail with joints that can be
  worked out from their gallop, so a few sine waves do. The horses of one rig and the older rider's differ in one bone of tail.
