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

## Four even jobs instead of three

| | Slowest `render-3d` job of a run | All its jobs together |
| --- | --- | --- |
| Three jobs, 16 passing CI runs on 31 December (11 pull requests, 5 pushes to `master`) | 19.2 min (15.6 to 26.7) | about 50 min |
| Four jobs, two rounds ([run](https://github.com/samcorcos/legatum/actions/runs/53029076202)) | 14.5 and 16.6 min | about 50 min a round |

The four jobs average 12 to 13 minutes. Two rounds are few, and this only shortens a pull request when `render-3d` finishes last, which is mostly in quiet hours (`31-ci-last-job-depends-on-load.md`).

## When you even the jobs out again

- **Machines differ by almost twice.** The same tests took 327 seconds on one and 619 on another. Compare two ways on one machine, or take many runs.
- **The time between two finished tests is not a test's length** when four run at once. Run with `RUST_TEST_THREADS=1` for real lengths. `a_game_that_grew_looks_like_the_same_game_opened_afresh` alone took 363 seconds.
- **Even lengths do not make even jobs.** Many small tests share a machine better than a few long ones, so `rest` can hold more. Time the jobs themselves before settling.
- `render_3d_tests.sh build` fails if a test is in no part or in two.
