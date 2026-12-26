## 2026-12-25: on the 3D board a larger town stands larger

- Closer and taller houses didn't show size: at the usual height a town of 16 looked like a town of 2, as both filled the same part of the hex. The board draws the same models at 0.9, 1.05, 1.19 or 1.32 of their size (`scale` in `crates/render/src/board/towns.rs`).
- 1.32 is the limit. The outermost Walls of Constantinople then reach 30.1 units, and the side of the hex is 31.2 away.
- The woods' clearing, the road at the gate and the place of the garrison go by the town's size. The level ground under it and the river's distance (`TOWN_CLEAR` in `app/src/map/shoreField.ts`) fit the largest from the start, so a town that grows moves no land and no river.
- The page has its own copy of the four sizes (`TOWN_SCALE` in `app/src/map/tableMarks.ts`), because it places the plates. A test holds it to the renderer's.
