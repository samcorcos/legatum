# One caravan model for all inter-city road traffic on the 3D map

2027-01-01, #5353 (supersedes the separate scholar model in [`01-3d-travelling-scholars.md`](01-3d-travelling-scholars.md) and #4931).

Sam, 2027-01-01: "having a separate thing that is not a caravan, that's like a scholar, is not necessary. I think right now we really just want to feel the arteries of movement of stuff. So I don't think we need a separate thing for the caravans. I think you can just be one type of caravan. So that would mean that even the science movement, the production movement that we have of production from cities to the capital would be the same caravan imagery... Anytime you have movement of a thing between cities, it could just be the same caravan model."

**Decided.**

- Every inter-city flow along open roads on the 3D map uses the single era caravan pack (`assets/tabletop/caravans`: packhorse, wagon, lorry, semi): Food sharing and Food deals, Production sent to Byzantium's capital (#5298), active Factory road corridors (`crates/core/src/industry.rs`), and technology diffusion (`PlayerView::scholars`).
- Flows with the same path, direction and era merge into one stream; routes that share only part of a road stay separate (`crates/core/src/caravans.rs`, `app/src/map/improvementPacket.ts`).
- The separate `scholars` donkey-cart pack, generator script (`tools/art/caravans/scholar.py`), and scholar-specific renderer branches (`crates/render/src/board/caravans.rs`) are deleted.
- Technology-diffusion routes now show in every era (the Machine Age cutoff in `app/src/scholars.ts` is removed), keep the same known-map privacy rules (`caravans::scholars`), and keep their tile-card hover line (`app/src/ui/TileCard.tsx`).
