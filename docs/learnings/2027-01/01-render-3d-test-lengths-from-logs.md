# The 3D drawing tests' lengths can be read from ordinary CI logs (1 January 2027)

For #5050, which split the `render-3d` tests over nine CI jobs instead of four. Measured on 10 full runs (40 jobs, 440 tests) of 1 January.

- **No special run is needed to refresh the list in `tools/ci/render_3d_tests.sh`.** libtest starts tests in order of name, four at a time, and starts the next one when one finishes. So the time each test started follows from the times in the log: the fifth test started when the first one finished, and so on.
- **Count a test's share of the machine, not its time from start to finish.** While four tests run, each gets a quarter of every second. A test that runs alone uses about 0.8 of the machine (`../2026-12/31-only-splitting-speeds-up-the-3d-drawing-tests.md`). Divide by how slow that job's machine was (the time it took for its tests, against the time the middle machine takes for the same tests), then take the median over the jobs. The ten values for a test of a minute or more were mostly within 5% of each other.
- **Machines differ by almost twice** (they took 0.67 to 1.28 times as long as the middle one), so the slowest of several jobs is mostly the one on a slow machine.
- **Three tests limit how far splitting helps:** `caravans_go_only_where_the_seat_sees_the_road` (388 seconds), `new_houses_from_close_by_are_there_when_the_dust_clears` (357) and `a_game_that_grew_looks_like_the_same_game_opened_afresh` (332). They step through an animation or a growing game and check what they draw on the way, so drawing less would check less.

Setup takes about 2.5 minutes of every job. Replay of the split with the new lengths, each part on a random one of the 40 machines. As a check, the same replay of the old four parts, with the old list, gives 23.6 minutes; they really took 22.7 in the median.

With the new list:

| Parts | Slowest job, median (minutes) | Runner minutes a run |
| --- | --- | --- |
| 4 | 23.3 | 78 |
| 6 | 17.0 | 84 |
| 8 | 14.4 | 90 |
| 9 | 12.8 | 93 |
| 10 | 12.1 | 96 |

The other jobs of those runs finished 12.7 minutes after the start in the median.
