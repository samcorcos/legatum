## 2026-12-31: the slowest 3D test group runs on two runners

- `render-3d (rest)` took 21.5 minutes on average and up to 29.9 (12 green runs) against a limit of 30. On a slow runner it was cancelled at the limit (#4813), which looks like a failed check although no test failed.
- Splitting it by program would not have helped: the library tests take about 2 minutes, the board tests 15 to 20.
- `tools/ci/render_3d_tests.sh` now lists the group's tests and deals them in turn to `rest-1` and `rest-2`. A new test needs no entry anywhere, and each half fails if it saw fewer tests than it was dealt.
