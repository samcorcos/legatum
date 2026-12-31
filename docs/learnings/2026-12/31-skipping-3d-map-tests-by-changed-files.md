# About 1 pull request run in 15 can skip the 3D map tests

For #4426 and #4392. `tools/ci/map_3d_decision.py` skips `map-3d` when a pull request changes only files that the site and its 3D tests are not built from. The decision is in `docs/design/decisions/2026-12/31-skip-3d-map-tests-when-nothing-they-use-changed.md`.

**Counts,** replayed on 30 and 31 December's history:

- **Merged pull requests:** 10 of the last 160 that were not docs-only (6.3%).
- **Runs:** 16 of 246 pull request runs that started `map-3d` (6.5%). None of the 16 had a failing `map-3d` job; one was cancelled. The base of each run was worked out from merge times.
- **Saving:** about 17 Mac minutes for each skipped run.

**Skipping when the same site has already passed adds nothing.** It would have matched none of the 246 runs. Only 43 of 199 pushes to `master` had a passing run, because newer merges cancel waiting ones. A merge lands about every 6 minutes, so a pull request's base had no finished pass yet. In the same pull request, 53 runs followed an earlier pass, but `master` had always moved on.

**Building and comparing adds little.** Two more merged pull requests changed only Rust tests inside `src` and gave the same WASM apart from the commit id. Finding them would mean building the base commit too. A change to a comment in `crates/core` or `crates/wasm` never gives the same engine, because `crates/wasm/build.rs` puts a hash of that source in it.

**A list of harmless paths goes wrong in three ways:**

- **A forgotten helper.** The first list missed `app/src/test/fixtureState.ts`, which the 3D tests use through three other helpers. The test that follows imports found it.
- **A file nobody imports.** Adding a `package.json` to a test folder changes how Playwright loads the files beside it. Each entry now names its file types.
- **An import by another name.** `./x.js` can mean `x.ts`. Also, an apostrophe earlier on a line hid the path after it from the first version of the test.

**Prediction:** of the first 100 pull request runs that change code after this merges, 3 to 12 skip `map-3d`. Count the runs whose `changes` job says "skipped".

**Undo it if** any `map-3d` failure on `master` traces to a pull request that skipped it. Reconsider it if fewer than 3 of those 100 runs skip.
