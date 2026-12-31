# Graphics time on the Mac runs from the first pass to the last (2026-12-31)

**Decision (lead of the 3D graphics loop).** The 14 ms limit on graphics time in `docs/ops/loops/3d-units.md` stays. What it measures
changes: the time from the earliest recorded pass start to the latest recorded pass end in that frame. Until now it was the sum of all the passes.

**Why.** The recorded passes overlap, so adding their durations counts some time more than once. In two short tests of the richer cities
(#4454) and the previous build, all 1,584 sampled frames had overlapping passes. The median sum was 16.1 ms. The median time from the
earliest start to the latest end was 4.7 ms. Counting overlaps once and excluding gaps also gave a median of 4.7 ms.

We count gaps because a delay between passes can hold up the frame. In 22 sampled frames the gap exceeded 0.1 ms. The longest gap was
about 530 ms when the finer models first loaded. These short tests show how the passes overlap. They do not establish that either build
meets the speed limits.

**What this does not change.** The limits on the time between pictures remain 17 ms at p95 and 20 ms at p99. Report the sum and the
individual pass durations to help identify which passes got slower. The time from first pass to last includes gaps and excludes work
before and after the recorded passes, such as some uploads and browser compositing. It cannot tell us exactly how much of the chip is
free.

**How it came up.** By the sum, `master` already missed the limit in every city view, and the richer cities made it worse while
zooming (22.0 to 27.1 ms and 22.6 to 30.1 ms at p95). From first pass to last they went from 5.8 to 7.2 ms and from 6.0 to 7.7 ms. The richer cities met the 14 ms limit in these warmed city tests under the new measure
and missed it under the old one. A reviewer from another model family checked the recorded pass times independently. The other speed
limits and the first-load delay still need separate checks.

**Also added.** Every change that brings in finer detail now records its longest single delay on a fresh load. The richer cities froze for
about half a second when their models first loaded, and tests with an untimed warm-up did not show it.
