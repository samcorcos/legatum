# CI skips the 3D map tests when nothing they use has changed

**Date:** 2026-12-31 (#4426, #4392)

**Decision:** A pull request skips the two `map-3d` jobs when every file it changes is on a short list of paths that the website and its 3D map tests are not built from. The maintainer was asked "May we skip them when a change leaves the built site identical?" and answered: "For 3D map tests, yes, definitely. Feel free to skip them if the build site is identical."

**How this meets "identical":** it compares the changed files with the list. It does not build two sites and compare them. If the list is right, nothing the site or its 3D tests are built from has changed, so the site is the same apart from the commit id and build time that every build carries.

- **The list** is in `tools/ci/map_3d_decision.py`. Each entry has a reason and names the file types it allows, so a settings file such as `package.json` or `tsconfig.json` always runs the tests.
- **A test checks the list on every pull request.** `scripts/test_map_3d_decision.py` starts from the site build, the 3D tests, the relay and the two WASM packages, follows the paths written in those files, and fails if it reaches a listed file.
- **What that test can't see:** a path put together while the code runs, code that reads a whole folder holding both listed and other files, and a tool that finds a file without any file naming it. The fixed file types cover the usual cases of the last kind. Review has to catch the rest.
- **When in doubt, the tests run:** on a change that touches code, any other path, a deleted or renamed file, a symbolic link, an empty list or an error runs them. So does every merge group that changes code. On `master` they run every two hours (`31-3d-map-tests-on-master-every-two-hours.md`).
- **Changes to documents only are separate.** The older rule in `ci.yml` comes first: if a change touches only Markdown in `docs/`, `plans/`, `.claude/` or the top folder, CI skips all builds and tests, `map-3d` included. That holds for pushes, merge groups and deleted files too, and did not change. A scheduled run on `master` skips the tests in the same way, but always builds the two WASM packages.
- **`ci-ok` fails** if `map-3d` was skipped on a code change for any other reason.

**Why:** the jobs wait for one of five Macs, typically 17 to 19 minutes in 12 sampled runs. When nothing they use has changed, that wait can't tell us anything about the change.

## Still open: changes that are "not that significant"

The maintainer also said the tests could be skipped if "the change is not that significant". What counts was not settled, so nothing was built for it. Two possible rules, counted over 246 pull request runs that started `map-3d`:

| Rule | More runs skipped | Past `map-3d` failures found |
| --- | --- | --- |
| 1. Only `crates/ai/` and harmless paths | 25 (10.2%) | 2 of 46 finished jobs |
| 2. Rule 1, plus `crates/core/` and `crates/client/` | 39 (15.9%), counting rule 1's 25 | no others, in 10 more jobs |

- **The two failures:** a comparison of tile edges and lenses in 2D and 3D (27 December), and a camera position after the graphics device was lost (29 December). Both branches passed after later commits. Neither was shown to be chance.
- **The history is partial:** it covers only CI runs that failed, mostly since 27 December.
- **The risk:** the 3D tests play real turns with the AI and the rules, so such a change can break them.
