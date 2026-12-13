# A barbarian camp kept a dead scout's report (rules 143)

`Camp::scout_report` was cleared only when a scout reached its camp or the city was gone or spared. `prune` forgot a dead scout but kept its report, so the camp's next scout (spawned within two tiles of the camp) read the stale report on its first move and launched the raid on the same city. Killing the scout on its way home only delayed the raid by one spawn interval. The old test passed only because it ran six turns, shorter than the camp's spawn timer.

Fix: `prune` clears `scout_report` whenever the camp has no living scout. The test now forces the camp to respawn its scout right after the kill. Lesson: a test for "X stops Y" should force the next chance for Y to happen instead of running a few turns and hoping it falls inside the window.
