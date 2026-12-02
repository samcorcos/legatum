# Tech Tree Prerequisite Branches & Rolling Two-Era Foundation (Rules 78, #441)

- **Date:** 2026-12-01
- **PR / Issue:** #642 / #441 (`RULES_VERSION = 78`)

## What landed
- Replaced the strict era gate in `crates/core/src/eras.rs` with direct technology prerequisites (`eras::TECHS`) plus a rolling two-era foundation (`E - 2` and earlier must be complete; `E - 1` may remain incomplete).
- Exported `prerequisites`, `missing_prerequisites`, `foundation_era`, and `missing_foundations` on `TechOption` and static `techs[TechId].prerequisites` in `app/src/rules.generated.json`.
- Updated the Tech Tree, Tech Panel, Free Tech Picker, queue helpers (`app/src/ui/eraResearch.ts`), Guide, and Advisor to read `option.researchable` and the new prerequisite/foundation fields instead of deriving legality from `pos.era === r.era`.

## Key learnings
1. **Opening AI foundation vs. early Classical reveal:** Once Classical `IronWorking` becomes researchable directly after Ancient `BronzeWorking`, its Iron-reveal bonus outscored `Writing` at the old `FOUNDATION_VALUE = 100`. Raising `FOUNDATION_VALUE` to `175` (while keeping `SWISS_MASONRY_VALUE = 100`) keeps the opening Library (`Writing`) ahead of `IronWorking` when no strategy is committed.
2. **Core rule changes must ship with matching UI queue legality:** Leaving `eraResearch.ts` on the old strict-era `queueGap` / `missingBefore` causes the UI to queue bogus era gaps for researchable next-era techs and lets the UI build queues that core `queue_blocker` rejects. Mirroring `researchable_with` / `research_path` in `eraResearch.ts` and deriving node state from `option.researchable` keeps the tree, queue, and advisor aligned with core.
3. **Graph pacing note:** Under the prerequisite graph, `Flight` becomes reachable about two technologies earlier than under the strict era gate; this is a graph side effect rather than an intentional pacing change and should be watched in the post-merge Rules 78 census.
