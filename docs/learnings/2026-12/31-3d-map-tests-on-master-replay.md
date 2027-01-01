## 2026-12-31: How often the 3D map tests need to run on master (#4908)

- **Few Mac jobs can cause a long wait.** From 04:00 to 10:00 UTC on 31 December, `master` used only 9% of the Mac minutes (158 of 1,812, counting only the part of each job inside those hours), but at least five Macs were busy for 330 of 360 minutes. In a replay, without those jobs a pull request's typical wait falls from 19.8 to 13.0 minutes. In a quiet period (21:50 to 01:25 UTC) `master` used 29% of them (256 of 882, counting jobs still running; 235 of 830, or 28%, for finished jobs only), and the wait was under two minutes anyway.
- **Most `map-3d` failures on `master` were probably chance.** Of 7 failures in 269 runs from 26 December to 1 January, 6 were a single test, and the next run passed. The seventh was an app that did not compile, which four other kinds of job also caught.
- **Running them only for merges whose pull request skipped them saves little:** 17.2 minutes instead of 19.8. Each run on `master` covers several merges, and one of them had often skipped the tests.
- **A rule tied to merges leaves the last merges untested** when merging stops, so it would need a schedule as well. A schedule alone covers both.
- **A scheduled run in `ci.yml` needs its own concurrency group.** In `master`'s group, the next merge would replace it while it waited.
- **GitHub's schedule was dependable here:** 14 nightly runs in a row started within 8 minutes of their time.
- **The limit of five Macs is not exact.** For about 34 of those 360 minutes GitHub's job times show six or seven Mac jobs running at once, which is why the total is above 5 × 360. The replay allows only five.
- **How to replay the Mac queue:** in GitHub's job list, `created_at` is when a job joined the queue and `started_at` is when it got a machine. Replaying those first come first served on five Macs gave 19.8 minutes where the real wait was 17.4.
