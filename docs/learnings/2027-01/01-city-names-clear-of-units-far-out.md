# City names and units on the two far maps

2027-01-01, #5048. Zoomed out, a city's name now takes a side clear of every resting unit, its rank and its group's number. Before, the flat 2D map looked only at units inside cities, and the Empire map always set the name under the city. There it may also go over or under the city and to one side.

- **Avoiding more things makes names hop unless each remembers its side.** The flat map chose sides anew in every frame. Zooming out, in and out again on a late game (turn 276), names changed sides 138 times. They now keep their side until something covers it, as on the 3D map, and changed 35 times. On the turn 203 game it was 21 times before and 10 after.
- **A remembered side can push another city's name off the map.** When a name finds no room, only the names in its way are placed again. Placing them all again made names far away switch sides and back within three frames.
- **Use the units at rest, with nobody selected.** A selected unit leaves its group, and names would move on every click.
- **Measure a function with the browser's profiler when the computer is busy.** Whole-frame times differed by more than 1 ms between runs of the same code. The profiler gave about 0.17 ms more per frame while the map moves, out of about 3 ms.
