# The hover follows the map when it moves under a still mouse

Date: 2026-12-24
Issue: #2535.

- **Fault:** the hovered tile changed only on a mouse event. After a glide, a jump, a zoom or a keyboard pan, the hover card and the route preview kept the old tile, while a right-click gave its order on the tile now under the mouse.
- **Fix:** 120 ms after the last frame that moved the camera, the draw loop looks up the tile under the last mouse position again (`mouseAt` in `MapCanvas.tsx`). It covers every camera move in one place. Nothing happens when nothing is hovered, as after a touch or with the mouse off the map. A drag can keep a hover (a route drag from a unit always does), and that one follows too.
- **Watch for:** look it up after the frame is drawn. Raised unit tokens are hit by the boxes the last frame drew.
- **Watch for:** turn playback. When the camera glides from fight to fight, a hover that follows opens a tile card over each fight. `queueCamera.ts` therefore clears the hover before each glide, and a mouse move brings it back.
