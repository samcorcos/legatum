## 2027-01-01: A late city model can leave an empty square (#4933)

The model of a city has two jobs during an era change. It keeps the browser from
painting its flat substitute, then stands in for the new model until construction
dust hides the swap. Removing the old layout when the new pack is missing breaks both.

To reproduce this, open the Rome turn 208 media save, look at (22, 24), and hold
the requests for `town-future` through the end of the turn's fighting. Release them
while filming. Check the wait and the first few frames after release. With everything
already downloaded the same turn can look fine.

Keep the new city row pending and include its pack in the list of downloads.
On arrival, give the ordinary city update the latest rows. It already saves the old
mesh and frees it when the dust is thick enough. A rewind must keep the wait because
the browser skips sending an identical city packet twice. Mark that change as
already built so that its arrival after another frame starts no dust. Compare
the two boards in the settling integration tests as well as the library tests.

When testing two towns, let one leave sight during the wait. Change the other
town and load its pack first. Both events rebuild the list of pending changes.
The first town must keep its old buildings in the fog.
