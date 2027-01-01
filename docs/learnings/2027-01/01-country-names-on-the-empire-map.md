## 2027-01-01: Country names on the Empire map run out of room because of the cities' discs

On the Empire map (#4798) at 1000x600 most countries had no name, and in God view none did. Units were not the reason. A city's disc keeps
its size in px while the land shrinks, so the discs alone left no row of hexes wide enough for a name.

What gave the names room again, in `planOf` (`app/src/map/empireMap.ts`):

- The real width of each capital of the typeface. The old average overestimated the width of both INDIA and MONGOLS.
- A disc is tested as a circle. Its square took the corners too.
- A small city's name makes way for its country's. Capitals and your own cities keep theirs.
- At the very last a small name may lie partly over open country or sea, with at least half of it on its own land, and never over a
  rival's. With only a third inside, one of two Switzerlands had its name beside the other's city. No name is better than that one.

Some countries still have no name in a small window, most of all in God view.

To keep it as fast as before, test the smallest size first: where that has no room, no larger one has. Measure the old and the new plan
in turns in one process. Two runs one after the other differed by more than the change did, because other agents load the computer.

Test a name's box against each hex round its land, not at points along the letters. Points missed the corner of a rival's hex that
reached in between two of them. Only the hexes round the land need the test: the name's middle is on the land, so it cannot leave
without crossing one of them.

Work out how much of a name lies on its own land in the same way: cut each hex along the sides of each line's box and add up the areas.
Counting points along the name passed one with 47% of its letters on its own land as more than half, and counted the empty space beside
the shorter of two lines. Done without making a list for each cut, the exact sum added at most about 6 ms
to a plan in paired measurements.
