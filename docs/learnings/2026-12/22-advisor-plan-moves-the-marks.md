# A native session test that compares marks must wait for the advisor (2026-12-22)

`taps_move_the_marks_and_never_the_game` failed now and then in CI (seen on #2584 and #2598) and never on an idle
machine. The advisor's plan is worked out on its own thread, and any request, a `snapshot` included, takes it once it is
ready. Its advised tile is one of the map's marks, so a plan that landed between two calls moved the marks' version. The
game was right and the test was not.

- A native test that compares marks, or anything the advisor feeds, calls `wait_for_advice()` first.
- Finding it took load: 0 failures in 200 runs one after another, 2 in 600 with 12 at a time on 4 cores.
