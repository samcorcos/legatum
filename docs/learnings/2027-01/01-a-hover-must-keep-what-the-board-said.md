## 2027-01-01: A hover on the 3D map must keep everything the board said about its picture

- **What the player saw:** moving the pointer over the map made the resource icons jump between two places and two sizes, several times a second.
- **Cause:** a full frame draws the 3D picture and then the page's marks over it. The board tells the page where its pieces stand, and the marks are placed
  by that. A hover repaints the marks alone over the same picture, so `MapCanvas.tsx` keeps what the board said. It kept it by a list of names typed by hand.
  #5084 added `workSides` (where each mine or farm stands) to the board's answer but not to the list. So each hover put the icons back where they go without
  a mine, and the next tick of the moving water put them beside it again. `dust` was missing too.
- **What changed:** the board's answer has its own type, `Stands`, and one function, `standsOf`, copies it. A new fact left out of `standsOf` does not compile,
  and neither does a board that writes anything else into the frame (`BoardInput`).
- **How to check for more:** hover a tile, copy the canvas, ask for a full redraw, and compare the two. Before the fix most hovers on the 3D map
  differed. After it, none did beyond rounding, with a unit selected, with Yields and with Settle. The 2D map never did. With animations on, a route's moving dashes differ, as they should.
