# The 3D drawing tests' list of lengths goes out of date (31 December 2026)

`tools/ci/render_3d_tests.sh` shares the drawing tests over four CI jobs by a hand-kept list of lengths. A test that is
not listed counts as 3 seconds. Within a day of the last measurement, one test had grown from 42 to about 300 seconds and
another of about 250 was not listed. Both were in part 4, which then reached its 30-minute limit on an approved pull
request that changed no drawing code.

- **When a `render-3d` part is cancelled,** look at how long its tests took before you look for a test that hangs. libtest
  prints "has been running for over 60 seconds" and "ok" with times.
- **When you add or lengthen a drawing test that takes 30 seconds or more alone,** update the list in the same change.
- **To estimate a length without a special run,** divide a test's time in a CI log by how much slower the listed tests ran
  in the same job (2.7 to 4.1 times).
