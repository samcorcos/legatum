# Selecting a city glides the map, with no spare room past its banner

Date: 2026-12-24
Issue: #2535.

- **Fault:** the map jumped at once when a selection needed room, while Show on map glides. It could also move a city whose wide banner was already clear by less than 10 px, because `bannerRoom` adds 10 px for a turn report that is still sliding in, and selecting is measured after everything has settled.
- **Fix:** selecting passes no extra room, and the move is a 300 ms glide. A press, a wheel turn, a key on the focused map or a mouse on its way to the next click stops it part way. So does any other camera move: each frame adds its share, so a minimap click during the glide would otherwise land off by what was left.
- **Also:** an aircraft range label could stand 2 px below a panel and read as part of it. It now keeps 6 px from every panel.
- **Watch for:** the move now ends about 720 ms after the selection, not 420. A browser test that selects something and then reads or sets the camera must wait for that.
