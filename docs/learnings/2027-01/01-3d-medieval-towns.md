## 2027-01-01: Check the first street as well as the largest town (#4454)

A row of cottages made the roofs easier to count at 1.25×. Filling one row
before starting the next put the whole hamlet on one side of a through road.
Walls made the empty half especially clear. Give both sides of the road a
turn early and check the smallest town with and without walls. Compare the
same site at 2.4× to see whether the lane actually reaches the chapel.

For a comparison scene, supply the owner's colour in the city packet.
The faction name alone can leave a grey flag. Check the first picture for
the expected colour before drawing the rest.

A town that grows can reuse its pack. Medieval towns now do so at every
size. To test a delayed download during growth, use a Renaissance town
growing from the second size to the third. Check that the renderer requests
the new pack before installing it, including after a rewind.

A larger ring on a coast can pull one corner closer to the centre even
when it encloses more ground overall. Check that every earlier building
survives growth with each side closed and each neighbouring pair closed.
Count the chapel and the larger church separately. They use the same
model, so checking the model alone can miss a lost church.

The larger church can still move when a neighbour closes a side and
the wall cuts off its green. The rear green must also clear paired units
and aircraft. Before the planner checked the chapel against the final
wall, we tested tiles 0–39 without roads. At both 8 and 13 people, the
church moved in 80 of 240 single closures on dry land, 40 by a northern
river and 80 on an eastern coast. With adjacent pairs closed the counts
were 120, 80 and 120. The chapel never moved. Neither building moved in
an open town. These figures compare each closure with the same town
before any side closed.

Check the chapel against the wall after neighbouring tiles take their
share of the ground. On tile 0 a straight eastern shore 24 units away
left space for the chapel. At 29 units, closing side 4 pulled a tower
over the same plot. A more distant shore can change which wall fits.

Test a growing town against the old town at the same time of day. The
first frame kept the old buildings but showed new lanes outside the old
wall. In a 720 × 480 view, wind and light changed 13,891 pixels in a
second. Growth changed 74,217 before the dust had time to hide it.
Keep the first ground map until the old buildings go, then upload the
latest map for that town, even if several packets arrived meanwhile.
