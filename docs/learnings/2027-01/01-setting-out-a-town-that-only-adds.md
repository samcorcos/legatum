# Setting out a town that only ever adds to itself (2027-01-01, #4781)

- **Work out the largest town and show the first part of it.** A plan made afresh for each size moved houses as the town grew. With one
  order for everything, a larger town is the smaller one and more.
- **Everything that can change may only choose from the plan, never make it.** The first version worked places out again for each set of
  roads, shut sides and Walls. Every one of those then moved houses it never touched: a wonder next door rearranged a small village. A test
  of growth without roads did not show it. Test every kind of change against every other. One fixed order also let the board keep the plan.
- **A random number below 1 can round up to 1 as an `f32`.** `list[(roll * len) as usize]` then reads past the end, here on one hex in
  thousands. Keep the index inside the list (`plan::pick`).
- **The order has to go by when a place can be used, not by when it was found.** Walls of the next size reach further out. They took in
  houses with low numbers that had stood outside, and those pushed houses out of the town that the player had already seen. Sorting by
  the first size whose Walls have room for a house fixed it.
- **Keep off all that could still come, not only what stands.** Houses that come in beside a new road must not take ground that a later
  size needs, or they would have to go again.
- **Holding ground free for roads that may never come makes a town look empty.** The first version kept a spare place beside each house.
  Walled towns lost a third of their houses to it. Filling in once a road has come costs nothing until then.
- **The places one building could stand in may overlap,** since it only ever stands in one of them. Keeping them apart left the temple no
  place at all between six roads.
- **Score a layout by the place a building will have, not by the best of its spare ones.** A cheap third place made a layout win whose
  first place put the temple in the way of the garrison.
- **Lay worn ground last and let it move nothing.** Two judges saw the same faults: a temple on bare grass and empty earth inside the Walls.
  More houses would have undone the gain of fewer, larger ones. A path found round the houses that stand, and pens and plots on what is left,
  mended both without moving a house.
- **Check a rebuilt place against everything that may stand beside it.** When Walls moved a temple, it was first kept off the middle only,
  and it then stood in the way of a second unit. The margin matters too: the judged towns clear the garrison by as little as 0.08, so a
  margin of 0.1 moved one of them. Where a side path took the only good place, the path now ends at the temple.
- **Let the building with the fewest places choose first.** The hall and the palace chose before the temple, and in two towns they took the only
  ground where it does not hide the garrison. They have many places that do as well, so the temple now chooses first and they make way.
- **One failing case can hide the next.** The test for this stops at its first failure in each age. Behind the temple in the garrison's way
  there was a second town with no temple at all. Print every failing case before choosing a fix.
- **A path as narrow as the map's own points looks like mist.** A town's ground map has one point every 1.8 units, and a path is 1.9 wide. Keep
  a wider slope in the map and let the shader cut a firm edge out of it. Ground that takes on the colour of the grass round it turns a pale
  path grey-green, so worn earth takes on much less of it.
