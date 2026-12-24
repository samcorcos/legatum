# Selecting a city glides the map, with no spare room past its banner

Date: 2026-12-24
Issue: #2535.

- **Fault:** the map jumped at once when a selection needed room, while Show on map glides. It could also move a city whose wide banner was already clear by less than 10 px, because `bannerRoom` adds 10 px for a turn report that is still sliding in, and selecting is measured after everything has settled.
- **Fix:** selecting passes no extra room, and the move is a 300 ms glide. A press, a wheel turn, a key on the focused map or a mouse on its way to the next click stops it part way. So does a Go to, minimap, zoom or fit-world move: each frame adds its share, so a minimap click during the glide would otherwise land off by what was left.
- **Also:** an aircraft range label could stand 2 px below a panel and read as part of it. It now keeps 6 px from every panel.
- **Watch for:** the move now ends about 720 ms after the selection, not 420. A browser test that selects something and then reads or sets the camera must wait for that.
- **Watch for:** when the player has already sent the map elsewhere, drop the glide. A first version postponed it, and it then pulled the map off the place they had asked for (`air-defence-strikes.spec.ts`, which only the nightly suite runs).
- **Also:** the first animation frame can carry a time from before the move began. Without a floor of 0, Show on map jerked backwards on it.
