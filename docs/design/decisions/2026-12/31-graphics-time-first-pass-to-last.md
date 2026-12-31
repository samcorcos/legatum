# Graphics time on the Mac runs from the first pass to the last (2026-12-31)

**Decision (lead of the 3D graphics loop).** The 14 ms limit on graphics time in `docs/ops/loops/3d-units.md` stays. What it measures
changes: the time from the earliest recorded pass start to the latest recorded pass end in that frame. Until now it was the sum of all the passes.

**Why.** The Mac's chip works on several passes at once, so the sum counts the same moment more than once. In the timing of the
richer cities (#4454) a new picture came every 8.3 ms, while the passes of one picture added up to 12 to 21 ms in the middle frame. The
chip cannot spend that long on each picture and keep that pace. From first pass to last the same frames took about 6 to 8 ms at p95. The sum also
moved by up to 3 ms between two builds that draw exactly the same view.

The start and end of every pass were then recorded for 1,584 pictures. Passes overlapped in every one of them, and in the middle picture
the time with at least one pass at work was the same as the time from the first pass to the last.

**What this does not change.** The limits on the time between pictures (p95 17 ms, p99 20 ms) are measured as before, and they are what
a player feels. The sum is still reported, because a pass that grows shows there first.

**How it came up.** By the sum, `master` already missed the limit in every city view, and the richer cities made it worse while
zooming (22.0 to 27.1 ms and 22.6 to 30.1 ms at p95). From first pass to last they went from 5.8 to 7.2 ms and from 6.0 to 7.7 ms. The new measure therefore lets
that change pass where the old one did not, so a reviewer from another model family checked the reasoning against the raw
times.
