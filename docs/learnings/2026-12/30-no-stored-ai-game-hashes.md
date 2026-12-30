## 2026-12-30: AI games are compared between builds, not with a stored hash

- **Problem.** `crates/sim/tests/pins.json` held four hashes of whole AI games. Of its 164 changes since 22 November, 158 moved the Hard hash. Each one conflicted with every other open PR that also moved it, and forced a new head, new verdicts and a full CI run (#4373).
- **What the hashes caught that nothing else did.** An AI change nobody intended, and two builds that play differently. The second was luck: authors stored a number from `release` on x86 and CI compared it with its own `ci-test` build on arm64. That is how #4317 came to light. Playing a game twice in one build cannot find that kind of fault. The Apple M-series sums (#4168, #4247) were found another way; no CI build contains that fault.
- **Now.** `crates/sim/tests/builds_agree.rs` plays the games in both builds in CI and compares every order and hash. `app/src/test/tapes.wasm.test.ts` replays the pinned fixtures in WebAssembly. Nothing is stored, so nothing conflicts.
- **No longer compared.** An x86 result with an arm64 one: both builds now run on CI's arm64 machine. The WebAssembly test replays recorded orders, so it does not run the AI.
- **No longer caught automatically.** An unintended change to how the AI plays. `tools/sim/compare_games.py --base origin/master` shows it; post its table on a PR that touches `crates/core` or `crates/ai`.
- **Rule.** Don't store a result that most PRs change on purpose. Compute both sides and compare them.
