## 2026-12-31: caravans that change their plans on the road (#4465)

- **A caravan's timetable belongs to its whole road.** Someone on a road that was dropped may join another road only if
  every hex still ahead is the same on both, and only if there is room. Matching the hex they stand on is not enough: they
  then follow the other road's times and jump, or walk to the wrong town.
- **On a busy road, a gap has to be made.** Loads at a full gate leave no gap long enough to turn round in, so a caravan
  that waits for one never turns. Stop sending new ones while somebody waits (`held` in `caravans.rs`).
- **Test for jumps on random networks, not on one road.** A test that follows every caravan from frame to frame over 40
  random networks with fights that come and go found faults that the tests with one road missed.
- **A road without goods is not empty at once.** Those on it finish their trip, so a drawing test that expects no more
  frames must first let the last one arrive.
