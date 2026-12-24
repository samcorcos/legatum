# Selecting a city glides the map, and only when its banner is covered

Date: 2026-12-24
Issue: #2535.

- **Fault:** the map jumped at once when a selection needed room, while Show on map glides. It could also move a city whose banner was already clear, because `bannerRoom` adds 10 px for a turn report that is still sliding in, and selecting is measured after everything has settled.
- **Fix:** selecting passes no extra room, and the move is a 300 ms glide. A press, a wheel turn, a key or a mouse on its way to the next click stops it part way.
- **Also:** an aircraft range label could stand 2 px below a panel and read as part of it. It now keeps 6 px from every panel.
- **Watch for:** the move now ends about 720 ms after the selection, not 420. A browser test that selects something and then reads or sets the camera must wait for that.
