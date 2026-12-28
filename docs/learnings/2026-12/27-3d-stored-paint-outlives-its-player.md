## 2026-12-27: The 3D map's stored paint outlived the player it was painted for

- Another seat's board forgot which pages were painted, but the store they lay in kept their paint. Where a slope is seen
  nearly edge on, one reading of the store reaches a texel or two past its own page, into a place that may not be painted yet.
  On one pixel the new player then saw a little of the last one's ground. No test showed it until the steeper mountains of
  #3516. Another seat now gets an empty store (`Ground::resize`).
- `another_player_never_sees_the_ground_of_the_last` finds this. The hosted Rust tests leave out the `landscape` feature, so
  they never run it. Run it with `--features landscape` and a working graphics adapter before a push that changes the ground,
  and check that it did not print "skipped".
- Look for the cause of a single differing pixel before calling it rounding. Here an exact comparison of the two frames, before
  and after the change, settled it: with an empty store the difference was gone.
