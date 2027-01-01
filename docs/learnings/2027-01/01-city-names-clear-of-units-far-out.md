# City names and units on the two far maps

2027-01-01, #5048. Zoomed out, a city's name now takes a side clear of the resting units, their ranks, their groups' numbers and the badges of explored natural wonders, if there is one. When every available side is covered, the flat map keeps the previous side if it can. Otherwise it chooses the side with the least overlap. Before, the flat 2D map looked only at units inside cities, and the Empire map always set the name under the city. There it may also go over or under the city and to one side.

- **Avoiding more things makes names hop unless each remembers its side.** The flat map chose sides anew in every frame. They now keep their side until something covers it, as on the 3D map. How much that helps depends on how you zoom. Zooming out, in and out again, two runs with different zoom steps counted these changes of side:

  | Game | First run, before and after | Second run, before and after |
  | --- | --- | --- |
  | Turn 276 | 138 and 35 | 180 and 83 |
  | Turn 203 | 21 and 10 | 24 and 31 |

  In the second run on turn 203, 23 of the 31 came in the first zoom out, against 8 before. Going back in and out again then changed 4 each, against 8 each before. Compare versions on the same zoom path, and count each pass by itself.
- **A remembered side can push another city's name off the map.** When a name finds no room, all the names are placed once more, and only those in its way forget their side. Letting them all forget it made names far away switch sides and back within three frames.
- **A remembered side can show what a player may not see.** A side chosen because of units that only the whole-map view shows stayed after going back to the player's own view. The sides are forgotten when the game, seat, view or 3D map changes, and when the turn goes back.
- **Use the units at rest, with nobody selected.** A selected unit leaves its group, and names would move on every click.
- **Measure a function with the browser's profiler when the computer is busy.** Whole-frame times differed by more than 1 ms between runs of the same code. The profiler gave about 0.17 ms more per frame while the map moves, out of about 3 ms.
