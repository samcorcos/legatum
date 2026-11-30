# Cinematic delivery and integration verification — November 29, 2026

This work continues integration PR #501 from `df8f8d2c`, using the producer's
84-entry manifest from #492 at `d44c118d`. No gameplay rules changed. All tests
below use the actual immutable R2 URLs; no successful media response is mocked.
The approved nine-wonder gameplay roster remains the separate core task #499.

## Delivery integrity

All 84 current entries passed full HTTP GET, exact SHA-256 and byte length,
`video/mp4`, immutable caching, CORS `*`, byte-range support, and a 1,024-byte
HTTP 206 request with correct Content-Range. Total current bytes: 110,366,533.
All eleven retained source MP4s also matched accessible immutable objects,
including the original Classical cut (the selected Classical film has changed).
Those originals total 27,179,230 bytes. No R2 objects or Git history are removed.

## Bugs found with real playback

The second queued film's Escape could reach the parent's capture handler before
the film's later-mounted listener, dismissing its held card. The parent now
explicitly defers to the film and settling guards. Repeated keys cannot drain the
queue; pointer Continue is immediately available. A deliberately late-mounted
film regression pins the listener-order case.

The corrected Drone naturally ended, handed off to its focused card, then the
queued Archer decoded and skipped to its own focused card at 1440×900,
1000×600 and 390×844. Wonder natural completion and historical reading/reopening
also passed at all three viewports during focused checks.

## Historical reading

The current seven wonders display sourced historical passages separately from
rewards. Clicking or selecting that prose does not dismiss the reveal. Continue
stays outside the scrollable reading area. The same text is available in How to
Play → Victory → World wonders in history, including after the reveal is skipped.
Sources open as labelled links; see `wonder-history.md` for research limits.

Eight replacement records and their verified films are staged under their actual
subjects, with Alexandria genuinely shared through GreatLibrary. They are not
substituted into unrelated legacy identifiers; Woolwich is not Venice. Costs,
yields, final roster IDs, AI valuation, save version and replacement card art
belong to #499. Uploads and staged prose do not complete that core dependency.

## Scope of evidence

The live event suite drives production builders and UI with resolved fixtures.
It establishes event→film→card behavior, not a full Rust acquisition/save/rejoin
transaction. The hosted test starts a real WASM new game under the shipping CSP.
Byte checks and decoded frames do not establish artistic or listening approval.
Independent whole-set art/listening and model-family peer review remain separate
release gates. Sam's corrected Drone audio approval remains specific to that cut.

## Completed checks

- Initial real-media matrix: 28 passed, three opening failures. The store now
  clears pending introductions on load/exit, not component effect cleanup.
- Affected opening/outcome and wonder/history rerun: nine passed across all three
  viewports. The replacement-only case directly decoded eight films; all other
  selected films use their production event/card path.
- Focused UI/model/copy tests: 156 passed; opening/store lifecycle: 23 passed.
- Shipping build: all 1,134 references resolve, optimized matching rules-69 WASM.
- Dedicated shipping-CSP test: real new game → opening decode → natural end →
  focused Begin → turn one passed, with no CSP violations.
- Same-family UI review inspected 21 settled wonder cards and three Guide views:
  no blockers. The repeated same-name historical heading is an optional minor
  simplification. This is a bounded changed-screen review, not a full release tour.

The eleven legacy source MP4s are removed after delivery and runtime verification;
the existing binary prohibition remains intact. This does not rewrite history or
remove R2 objects. Parent #477 receives the shared playback/lifecycle repair and
source cleanup; these integration results do not claim a full parent-engine build
or independent art/listening review. Published heads and CI belong in the PR record.
