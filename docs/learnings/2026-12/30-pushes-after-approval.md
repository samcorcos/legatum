# Why authors pushed again after a peer PASS

**2026-12-30, [#4398](https://github.com/samcorcos/legatum/issues/4398).** In the 48 hours to 21:00 UTC, 43 commits with a peer PASS and no FAIL were replaced by the author's own commits, with no merge.

- **13: a check of how it looks was not finished when the reviewer passed the code.** Blind comparisons and the author's own screen checks came back later and changed the commit.
- **11: CI failed.** 7 in app tests or type checks, 2 in browser tests, 1 in a Rust AI test, 1 in Rust lint.
- **7: the maintainer decided something new.**
- **5: the author acted on an optional remark in the review.**
- **7: other.** 4 further improvements, 2 new results to record, and 1 broken test the author found before CI did.

No case was a specialist reviewer's FAIL.

**What to do:** finish screen checks and blind comparisons before asking for a review. This costs nothing extra, because the checks are done anyway.

**Do not run CI's steps on our own machines before every review.** With merges and rebases included, 25 approved commits had a real CI failure. We worked out what catching them earlier would cost, at 336 reviewed commits a day. Machine hours use CI's job times on 4 processors. Hours saved are the most possible: all the time from the approval to the next one, including the fix itself.

| Run before review | Of the 25, caught | Machine hours a day, every round | Machine hours a day, first round only | Hours saved a day, at most |
| --- | --- | --- | --- | --- |
| Type check, lint and format | 4 | 12 | 4 | 1.6 |
| Those and app tests | 11 | 61 | 24 | 5.8 |
| Those and Rust AI library tests | 12 | 69 | 27 | 6.0 |
| Every step the change can affect, except browser tests | 20 | 136 | 49 | 10.3 |

App tests ran twice as fast on our own machine (4.8 minutes, one run) as in CI, which still leaves 37, 46 and 112 machine hours for the last three rows. Most commits pass, so most of that time finds nothing. CI is free and runs its jobs side by side. Running the tests beside the review instead of before it uses the same machine time.

Authors still run the tests for what they changed. The failing test was often outside that part: a core change broke AI, WASM or simulator tests, and a new 3D model broke app tests.
