# Sharing games between the hosted 3D tests is not worth it

For #4426 and #4392. The aim was to take 60 seconds off each `map-3d` job without losing a check. **No test change shipped.** Two versions that shared games between tests failed review. A smaller one, never built, was dropped on the estimate below.

## Running 2D beside 3D would save little

The long match and the two attacks play the same game in 2D and in 3D, one after the other. The smaller version would have run the two halves at once. These are medians of 26 passing hosted runs of each job:

| Test | 3D half | 2D half | The most it could save |
| --- | --- | --- | --- |
| Long match, job 1 | 76 s | 25 s | 25 s |
| Attacks at 1440×900 and 1000×600, job 2 | 36 s and 29 s | 30 s and 24 s | about 27 s, because the two already run side by side |

Those limits need two pages to run at full speed together. On hosted Macs, two workers got only about 1.08 times as much done as one (`30-mac-ci-time-is-3d-test-work.md`). At that rate, and with the title's entrance animation skipped as well, the likely saving is **about 8 seconds in job 1 and 10 to 15 in job 2**. The test part of the jobs takes about 367 and 467 seconds.

**This is unsure.** Nothing was measured on a hosted Mac with the change in place. The browser build also changed between the two days behind the 1.08, so pairing may do somewhat better. The attacks spend part of their time waiting for fights to play, which overlaps more easily. Against that, they would put four pages on a runner with three cores.

**Local timings misled us.** With the processor slowed four times on a local Mac, the first version's offline groups took 14% to 36% less time. That says little about a hosted Mac with far fewer cores.

## Sharing one game weakens checks

The largest group was four tests that open the same turn-203 save, about 128 seconds between them. Sharing one game would have saved only part of that. The two reviews found these kinds of problem:

- **A failed check leaves a bad state behind.** A cancelled import that failed left the module held, and every later check broke with it.
- **A baseline is taken again too late.** Selecting the city again for each trip to 3D would have hidden a slow drift. One comparison also waited a frame longer than before.
- **A failure in the shared setup stops every check.** Reading the side panels there meant that one missing panel stopped checks that have nothing to do with panels.
- **A timed-out step keeps running.** Playwright's `test.step` gives up on a step without cancelling it, so it can wake later and act on the page the next check is using.

Each can be fixed, but every fix adds test code that people then have to trust. A test with its own page has none of these problems.

## Where the time really goes

- **Opening the 3D map:** about 60% of the test time, by the estimate in `30-mac-ci-time-is-3d-test-work.md`. Making each opening cheaper helps every test.
- **The number of CI runs:** it matters most for how long a pull request waits for a Mac.

**Before trying this again,** estimate from hosted test times and the 1.08 above, not from local runs. Reconsider if hosted Macs get more cores, or if a hosted measurement shows that two pages run side by side at much better than 1.08.
