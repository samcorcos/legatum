## 2026-12-31: What makes a plain canvas map slow

- **Counting time inside the draw call is not enough.** The first plain 2D map took a tenth of the old drawing time, but zooming fell from 37-59 to 4-19 frames a second. Canvas calls only queue work for the graphics card. Measure frames per second as well.
- **A few very large shapes cost far more than many small ones.** One path of a thousand hexes, or a clip made from one, took the graphics card about a quarter of a second. One fill and one ready-made picture for each hex took a small part of that.
- **Never clip to a border.** To draw a line inside an empire's edge, move the line inwards and work out where it turns (`plainMap.ts::borderCorner`).
- **While the zoom changes, stretch the last picture** and paint it sharp once the zoom rests (`PlainGround`). That brought zooming back to the screen's own rate.
- **Hidden downloads:** the terrain paintings (about 4 MB) were fetched behind the title screen for every player. The flat map doesn't need them, so `App.tsx` now asks for them only for a setup screen or the 3D map.
