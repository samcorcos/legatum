## 2026-12-31: caravans that wait at the side of the road (#4465)

- **Look for the smallest movement that tells the player the same thing.** Turning caravans round took about 400 lines, most
  of them to find a gap on a busy road. Pulling over and waiting took about 160. Set a size for decoration before building it.
- **Someone who waits leaves the timetable, and needs a free place in it to go on.** `clear` in `caravans.rs` answers that
  for one on the road as it does for one about to set off. Skip those who wait when it looks at the others.
- **Pull over far enough that nobody has to go round.** At 3.2 from the middle of the road, the lane at 0.6 stays free. The
  others need one rule: beside one that waits, they do not make way for one coming towards them (`beside` in `go`).
- **Choose the place to stop before braking.** The first version checked for bridges, gateways and others where a wagon
  decided to stop. It then rolled on for up to 8 units and stood on a bridge, or in one that had decided in the same frame.
  Now each chooses a place once (`Caravans::spot`), the first on the road before those behind it, and rolls to it.
- **A test that leaves out a case hides its faults.** The test for heaps skipped pairs where one waits, and those were the
  pairs that stood in each other.
- **During playback the board shows towns as they were a turn ago.** A rule that holds for the whole turn reads the view the
  turn ends in (`RenderInput.settled`), or it changes in the middle of the playback.
- **Test on random networks, not on one road.** A test with fights that come and go on 40 random networks finds what tests
  with one road miss.
- **A road without goods is not empty at once.** Those on it finish their trip, so a drawing test that expects no more
  frames must first let the last one arrive.
