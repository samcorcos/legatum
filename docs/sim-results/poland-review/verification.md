# Local verification and remaining review

These are author-run checks, not GitHub `ci-ok` or peer approvals. Measurement source: `48182461`; later review changes affect build-card copy, tests and evidence, and merge upstream observer views/UI and advisor lessons without changing simulation rules or AI.

| Check | Command / evidence | Result |
| --- | --- | --- |
| Native workspace | `cargo test --workspace --release --lib --bins --tests` | 2,815 passed across 92 suites; 17 opt-in tests ignored; includes six Polish AI tests, core faction tests, saves, scenarios and deterministic runner pins. After the later observer merge, `cargo test -p legatum-core -p legatum-wasm --release observer` passed all seven targeted tests |
| Rust lint | `cargo clippy --workspace --all-targets -- -D warnings` | Passed after correcting one collapsible-match warning in the new telemetry observer |
| Rust formatting | `cargo fmt --all --check` | Passed |
| WASM | `LEGATUM_PLAYTEST_PROFILE=1 LEGATUM_WASM_NO_OPT=1 scripts/build-wasm.sh` with wasm-pack 0.15.0 | Passed; final build includes the teammate-blocked muster correction |
| UI/WASM suite | Node 24, `node --liftoff-only node_modules/vitest/vitest.mjs run --maxWorkers=4 --execArgv=--liftoff-only` from `app` | Final full run: 342 files passed, 3,933 tests passed and two skipped; includes the art-browser tests after installing the missing Chromium |
| Advisor and engine integration | `vitest run src/ui/advisorDiscovery.test.ts src/ui/advisorDiscoveryRing.test.tsx src/test/uniquePieces.wasm.test.ts` with the flags above | 29 passed before the last upstream merge; all these cases also passed in the final full suite |
| Build-card and copy regressions | `vitest run src/buildCardSummary.test.ts src/ui/copySource.test.ts src/ui/textArtifacts.test.tsx` | 21 passed after correcting Cloth Hall +5 and Hussar charge summaries |
| Browser | `POLAND_SHOTS=<folder> playwright test e2e/poland.spec.ts` | All five passed together after the observer/advisor merge: start/play/exact save-reload and city/muster/charge at both sizes, plus terrain/zoom coverage, including visible Cloth Hall +5 assertions |
| Production bundle | `npm run build` | Passed; existing ineffective dynamic-import warnings remain |
| Static gates | `python3 tools/gates/check.py HEAD --base origin/master --checks-only` | Hygiene, public claims, e2e strings, engine invariants and art passed; reviews deliberately not certified by this command |
| Art distinctness | `vitest run src/artDistinct.test.ts` | Both tests passed after installing Chromium |

The first evidence packaging attempt exceeded the static gate’s 2 MB limit for two historical extracts and the portrait contact sheet. The extracts were reduced to the documented outcome projection without changing the recomputed summary, and the contact sheet was compressed.

The local Node runtime needs `--liftoff-only` for the WASM-heavy tests; this is a test invocation, not an application configuration change. Browser fixture iterations corrected a second human seat (Continue correctly rejects multiplayer saves), a tooltip selector, and a screenshot scroll position. They did not require changing the save loader. A run invoked from repository root instead of `app` failed to locate its fixture WASM; the corrected invocation passed.

## Visual inspection

Screenshots were refreshed from merged implementation `2405ac6d`, with capture animations disabled to avoid partial tooltip fades. The committed [screenshots](screenshots/) show faction selection, continued play, the city production card, Gold breakdown, General Muster and the Hussar combat forecast at both desktop sizes. The forecast and its charge breakdown fit inside both windows. The Gold breakdown explicitly identifies Grain Trade. Inspecting the first city capture exposed the inherited Market +3 summary; the corrected screenshot shows the Cloth Hall’s +5 and a regression now checks it.

The [art contact sheets](art/) compare the Polish portrait, heraldry, Hussar, Cloth Hall and Muster with neighboring set members in colour and greyscale. The wing gives the cavalry miniature a distinct silhouette; the cream base, palette and painted lighting match its set. The paired portrait and trading hall have distinct subjects. No game assets were edited during this review; the portrait comparison sheet is compressed WebP to meet the evidence file-size limit. Folder inventories were updated for Poland. The image source archive limitation remains disclosed in `app/src/assets/PROVENANCE.md`.

Terrain captures additionally cover grassland, desert and forest at normal and far zoom. Author inspection found no new Polish asset blocker. This is not an independent art/UI verdict; exact-head specialist approval remains for the repository reviewers. The same-family advisor review found the new desktop targets reachable; design review found the teammate-garrison case, which is now fixed. No provisional review is represented as a signed final-head PASS.

## Merge boundary

This is an outside-fork PR. The authenticated fork owner can publish its branch, but upstream fork workflow approval and the maintainer’s human/specialist review gate are separate. No review requirement is bypassed, and local tests are not reported as hosted CI. The original historical balance reports and their missing source revision are disclosed in the main report rather than relabeled as exact-head evidence.
