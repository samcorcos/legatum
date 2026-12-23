# 2026-12-23: the Rust map draws some marks over its pieces, and places ring labels each frame

PR for issue 2671, the map drawn by Rust behind `?rustmap=1`.

- The GPU map drew its overlay in one layer under the units and banners, so a price or a reticle on an occupied tile
  could vanish. The ordinary map draws a picker's pointed tile, the prices, the confirm mark, queued purchases, the
  air targets and the reticles after the pieces. `Overlay::build` now fills two meshes: the under one it returns, the
  over one waiting in `Overlay::top()`, which `MapRenderer` draws after the sprites and before the fights. Take
  `top()` only when `frame()` rebuilt; it is `None` otherwise.
- The iPhone's air aim draws its candidates under its units, and its look was not to change, so `AirMarks::raised`
  moves them over only on the web.
- Ring labels have to dodge banners, and banners move on screen with every pan. Built with the overlay (once per zoom),
  they could not. `Overlay::ring_labels` places them in screen space each frame against `Pieces::banner_covers()` (the
  covers of the frame just laid out), so call `Pieces::visible` first. The page's panels come by their own worker message (`avoid`), sent whenever the HUD changes, so a label does not sit behind the unit card. `SpriteLayer::set` keeps textures by pixmap
  pointer, so sending the same painted quads every frame costs no upload.
- The wing badge's answer needs the held planes (`airHeld`) and the order errors, which only the page has. As with the
  pickers, the page works it out (`wingMarksFor`) and sends each city's icon name. The worker paints it.
- Painting the selected aircraft on its base needs it among `view.units` for the layout. `Pieces::set_air` keeps a
  copy of the view with the aircraft pushed in, made when the selection, a wing's answer or the view changes, never once per frame.
- A canvas `letterSpacing` puts the gap after every letter, the last one included. The campaign arrow's name is set
  letter by letter to match.
- Moving to the next bearing when a label meets a banner is not enough: next to a screen edge, every bearing can be
  off screen. The fallback is `clearSpot`: clamp the label onto the screen, then try beside each thing in the way.
