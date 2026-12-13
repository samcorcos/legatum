## 2026-12-06: Where the AI's removable code is (simplification campaign, #961)

- **Cause.** Experiments land behind decision genes; when a measurement leaves a gene at 0 its
  code stays, untested in real games, and keeps costing readers and reviewers.
- **Evidence.** The compiler already flags dead private code: demoting every externally unused
  `pub` item in `crates/ai` to `pub(crate)` surfaced only a dozen unused items. The removable
  bulk sits behind genes that are 0 for every faction: 98 of 457 genes (defaults plus
  `BUILTIN_FACTION_DECISIONS`). A coverage build (`RUSTFLAGS="-C instrument-coverage"`) over 88
  eight-player all-faction games at every difficulty left about 22,000 of 55,000 instrumented
  AI lines unrun; coverage builds play about ten times slower, so use them for discovery only.
- **Gotcha.** A gene at 0 is not proof its code is off: accessors OR genes together (operations
  run through `runaway_coalition` bits even with `operations` 0), and per-faction defaults can
  switch a gene on. Check the accessor and `BUILTIN_FACTION_DECISIONS`, then prove it.
- **Proof of a behaviour-identical cut.** `tools/ai-prune/identity.sh BASE CAND 88`
  played 352 eight-player games on both eleven-faction builds, covering Easy/Normal/Hard by
  seat rotation plus Hard (experimental) search seats. It compared every per-turn state hash
  in the tapes. The default now covers one 104-game cycle per arm for thirteen factions.
