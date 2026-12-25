# The Hard plan can pick a wonder's tile that isn't the one holding its progress (2026-12-25)

A world wonder's progress belongs to one tile. When the Hard plan ranks a wonder's tiles, that progress counts only
through the time discount on turns (`crates/ai/src/production.rs`), and `wonder_tile_penalty` (yield lost, open edges,
nearby rivals) can outweigh it. The two purchase paths that use the penalty alone don't count progress at all. So after a
city switched away from a wonder, the advisor, which reads that plan, could mark a tile that starts over while the map's
chip marked the one at 60/360. On the iPhone the build card moved to that tile too. Both
advisors now name the tile that holds the progress (`onHeldTile` in `app/src/ui/advisorModel.ts`, `on_held_tile` in
`crates/client/src/pickers.rs`). The AI's own choice is unchanged: changing it needs a paired benchmark first. Found by
reading the code; not seen in a game.
