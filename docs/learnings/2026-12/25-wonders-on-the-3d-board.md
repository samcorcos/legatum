## 2026-12-25: Wonders on the 3D board: edges, and who is told

- **Everyone is told where a finished built wonder stands, also on land he hasn't explored,** with its owner. The note on `TileView::landmark` in `crates/core/src/view.rs` says "on explored land", but the code sends it for every hex. The board puts such a wonder on a plain plot at a fixed height, so nothing under it or beside it shows.
- **Paint that fades out shows what it used to hide.** The ground under a natural wonder was marked as rock up to a hard line, which showed once the paint was made to fade. End the mark where the paint still covers everything.
- **Clear paint turns black when Pillow resizes it,** because it multiplies the colour by the cover first. Resize each channel by itself.
- **To test that fog reaches every part of a thing,** draw it in sight and remembered and count the pixels that are equal. One forgotten part shows up at once.
