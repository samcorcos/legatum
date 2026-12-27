## 2026-12-27: The gap between neighbouring woods on the 3D map was the border

- **Cause, tested:** two forest hexes with no border between them already read as one wood, because the trees come from one grid over the whole map. The strip appears only along a border: `trees()` in `crates/render/src/board/scatter.rs` removed every tree that would hide the line, which cleared the ground beside it as well.
- **Full trees cannot fill it.** Letting them stand closer until the strip closed left only 23% of the line in view, averaged over twelve sides. Undergrowth a fifth to a third as high fills the ground and keeps more than 95% in view (`a_border_through_a_wood_shows_from_every_side`).
- The undergrowth grows about the 2D map's own trees, so glades, felled woods and the kinds of tree carry over without touching `forest.rs`, which the 2D map shares.
