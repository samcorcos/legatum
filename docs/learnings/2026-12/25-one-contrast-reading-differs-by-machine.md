## 2026-12-25: one contrast reading fails on a Mac and passes in CI

- `app/e2e/contrast.spec.ts`, "the tech unlock card and city build list", reads 4.45 against 4.5 on the small line of the "1 unmet empire" button. On one Mac it failed in 32 of 32 runs, 16 of them on master. In CI the same test passes on master.
- The audit reads colours from screenshots, so a label close to the limit can fall on either side of it. Before looking for the cause in a branch, run the same test on master on the same machine.
