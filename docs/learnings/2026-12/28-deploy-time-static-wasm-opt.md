# 2026-12-28: where a web deploy's 17 minutes went

- **wasm-pack's `wasm-opt` is slow on Linux because of how it is built.** It downloads Binaryen's static program. Version 117 built from source on the same runner gave byte-for-byte the same engine and 3D map, in 118 s instead of 220 to 445 s for the engine (issue 3623, run 52233388525). The static program spends much of its time in the kernel, probably on memory allocation across threads. `tools/release/build-wasm-opt.sh` builds the faster one. Version 133 crashed on our engine.
- **Count engine reuse per deploy, not per commit.** 65% of commits that deploy leave the engine alone, but one deploy carries several commits: only 14 of 56 deploys in a row could have reused the last engine.
- **`carry-assets.mjs` spent its time fetching old builds' scripts one at a time.** In batches of 16 it took 50 s instead of 212 s, each run alone from the same machine, and gave the same files. Two runs at once from one machine slow each other down and hide the difference.
- **`LEGATUM_HOSTED_WORKERS` alone does not split a spec file.** `hosted.spec.ts` also needed `test.describe.configure({ mode: 'parallel' })`.
