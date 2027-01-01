# Only splitting speeds up the 3D drawing tests in CI

For #3414. The `render-3d` jobs run Rust drawing tests on Mesa's software graphics chip, on GitHub's 4-core x86 machines.

## Tuning does not help

Twelve drawing tests, run each way one after the other on the same machine, on six machines ([run](https://github.com/samcorcos/legatum/actions/runs/53016929562)):

| Change | Time against today (4 tests at once, `opt-level = 1`) |
| --- | --- |
| 2 tests at once | 0.94 to 1.07 |
| 1 test at a time | 1.18 to 1.29 |
| 4 at once, one Mesa thread each (`LP_NUM_THREADS=1`) | 0.98 to 1.10 |
| `opt-level = 3` | 0.95 to 1.04 |

So neither the number of tests at once nor our own code's optimization holds them back.

## Hand-made groups went out of balance within hours

#4820 split the tests over four jobs in named groups, and every other test, new ones included, ran in `rest`. In two trial rounds the slowest job took 14.5 and 16.6 minutes, against 19.2 typically with three jobs. On [its own pull request](https://github.com/samcorcos/legatum/actions/runs/53032257474) `rest` took 20.0. #4814 had just added five drawing tests there, and the machine was slow as well.

`render_3d_tests.sh` now shares the tests out itself: longest first, each to the job with the least work so far. New tests spread over all four jobs.

All eight parts, old and new, run on each of four machines ([run](https://github.com/samcorcos/legatum/actions/runs/53046974038)). Seconds of testing, excluding setup and compilation:

| Machine | Slowest named group | Slowest shared-out part |
| --- | --- | --- |
| 1 | 845 | 701 |
| 2 | 951 | 766 |
| 3 | 766 | 633 |
| 4 | 629 | 499 |

- **It is 17% to 21% faster on the same machine,** about 2.5 minutes, for 1% more work in total. On a real run the four jobs get different machines, so the slowest machine hides part of that. In [three such rounds](https://github.com/samcorcos/legatum/actions/runs/53042532875) testing in the slowest job took 14.2, 12.8 and 17.6 minutes before, and 11.4, 14.4 and 14.1 after.
- It only shortens a pull request when `render-3d` finishes last, which is mostly in quiet hours (`31-ci-last-job-depends-on-load.md`).

## When you time or balance these jobs again

- **Machines differ by almost twice.** The same tests took 327 seconds on one and 619 on another. To compare two splits, run every part of both on each machine.
- **The time between two finished tests is not a test's length** when four run at once. Run `RUST_TEST_THREADS=1 tools/ci/render_3d_tests.sh all` and measure between consecutive test completions in timestamped Actions logs. [The two runs](https://github.com/samcorcos/legatum/actions/runs/53035611881) took about 39 and 51 minutes, and agreed on the lengths apart from one machine being 1.3 times slower.
- **Refresh the `slowest` list** when one part is often last. Only tests of 30 seconds or more need to be on it.
- **In bash, `set -e` does not reach inside `$(...)`.** A test listing that crashed there passed the check that every test runs, until each one got `|| exit`.
