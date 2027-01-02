# Remembered land on the 3D map uses rolling valley fog (2027-01-02)

**Decision (maintainer, #5348).** On the 3D map, explored land outside live vision sits under translucent white rolling valley fog that hugs flat ground, curls softly along the live-vision border, and lets hills, trees, and towns rise clearer through the mist. Diagonal hatching on remembered 3D terrain is removed.

**Why.** During a multiplayer playtest, remembered Plains blended into live sunlit Plains because the warm parchment wash (`0.76, 0.75, 0.68`) matched Plains luminance and hue while the thin hatching was too faint at play zoom. Four tint-and-border variants were rendered first, and a playtester noted that shifting terrain color or brightness alone can read to a newer player as a different biome (such as desert vs. soil) rather than fog of war. Five cloud-and-mist variants viewed from above were then compared, and the maintainer chose **Rolling Valley Fog** because it looks natural and makes obscured visibility obvious at a glance without darkening the map or turning Plains white like snow.

**What changes.**
- Remembered land keeps its biome hue under a lighter cool-mist `washed()` base (`crates/render/src/board/light.wgsl`), and a live atmospheric mist pass (`valley_fog` / `valley_fog_model` in `crates/render/src/board/ground_shared.wgsl`) floats over remembered ground and models before unexplored fog.
- `SIGHT_EDGE` in `crates/render/src/board.rs` skips interior live-vision hexes completely and skips the 9-hex border kernel on interior remembered hexes. Models skip valley fog when in live sight or when their own hex is unexplored (such as publicly visible wonders on unknown land).
- Diagonal hatching (`hatched` in `crates/render/src/board/ground.wgsl`) is deleted.
- The mist fades out on the flat Empire map (`board.empire.z`). The 2D map does not change.

**Supersedes** the hatching and stripe rules in [27-3d-remembered-land-keeps-its-colour.md](../2026-12/27-3d-remembered-land-keeps-its-colour.md) and [31-3d-soft-edges.md](../2026-12/31-3d-soft-edges.md).
