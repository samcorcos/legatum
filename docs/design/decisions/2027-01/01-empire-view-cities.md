# The Cities section of the Empire view

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 4. Behind `?empirezoom=1`, off by default. Agreed in the prototype (Sam, 2026-12-31: "overall this is great!"); the details below are Claude's choices where the real game differs from it.

- **One table.** Cities that build nothing, lack a material, can't start their build or have a governor's question stand first, marked in red, whatever the table is sorted by. The number on the Cities button counts exactly those rows. The rest keep the groups of the Cities window: the cities you run, then each province with what its governor puts first.
- **A row opens the city's own panel beside the flat map.** The prototype had a short list of builds under the table. The real city panel already has every build, the queue, buying, joining a province, taking a city back and undoing both, so the section adds no second way to an order.
- **After a build, the next city that needs one opens.** Nothing else takes the player out of the list: a unit that waits stays on the turn button and on Return.
- **Five columns, or all eight.** The panel is 352 px wide and shows People, Production, Gold and the build. The column the table is sorted by always shows. "All columns" adds Food, Science and Strength and makes the panel 560 px wide. The map refits beside it. In a window narrower than 1280 px the panel goes back to 352 px while a city is open, because both would hide the map.
- **C and "Compare cities" open this section in the Empire view**, and the Cities window on the close map.
