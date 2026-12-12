# Phone: a tap is also a mouse move, and a primary that ends the turn invites accidents (2026-12-11)

- WebKit and Chromium send a compatibility `mousemove` after a touch tap. The map's Safari fallback (`onMouseMove`
  in `map/MapCanvas.tsx`) turned it into a hover, so a tap on a phone opened the desktop hover tile card over the
  tapped tile's own card. Hover now needs `lastPointerType === 'mouse'`.
- Headless Playwright taps leave the emulated mouse where the tap landed; scrolling a sheet under it then fires
  `pointerenter` with `pointerType: 'mouse'` and opens desktop tooltips in screenshots. Move the mouse off the page
  before a shot; a real phone does not do this.
- The tapped tile's card used to flip between the top and bottom of the screen by the tile's half, so Confirm moved
  between taps and was clipped at the top. On a phone it now always sits at the foot and the map glides the tile
  clear of it (the same `visibleTilePoint` reveal used for moments).
- A turn bar with End turn always beside Next made skipping a turn by accident easy. One primary that walks the
  decisions and becomes End turn only when none are left, with "End turn anyway" in This Turn, keeps the override.
