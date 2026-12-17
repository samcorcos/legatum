# A phone surface outside the map drops the map's aimed order on its first touch

**Date:** 2026-12-16 (issue 2112, phone combat)

`map/MapCanvas.tsx` clears its tap preview and tile card on any `pointerdown` outside the map's wrapper (a document listener, so that a tap on a panel cancels a half-made order). The old phone forecast lived inside the map's tile card, so it was never "outside". The shell's forecast strip (`mobile/trays/ForecastStrip.tsx`) is a tray in `.m-shell`, outside the wrapper: the first touch on its `Why?`, `Attack` or × cleared the aim before the click landed, and the strip vanished with nothing ordered. A surface that belongs to an order aimed on the map now carries `data-map-aim`, which the listener skips; its `Why?` sheet sits in a `display: contents` host with the same attribute.

A first try kept the `Why?` breakdown as an older `PhoneSheet` inside that host, and it opened under the top row, cut at the right: the shell docks older sheets only through child selectors (`.m-shell > .phone-sheet`, `.m-city-host > .phone-sheet` in `mobile/legacy.css`, and the same list in `MobileShell.tsx`'s surface measure), so a sheet one wrapper deeper falls back to the old layout's placement. The breakdown is now a kit sheet (`.m-dim` + `.m-fl.m-sheet`) with the desktop card in its body. Any other older sheet put in a new host joins both selector lists.

Measuring map frame time in an e2e: `select(…, true)` glides the camera, and the first frames after a glide build terrain chunks, so "selected" against "not selected" measured chunk builds, not the feature (83 ms against 47 ms). Compare two selections on the same camera after a warm-up, alternating, best of three.
