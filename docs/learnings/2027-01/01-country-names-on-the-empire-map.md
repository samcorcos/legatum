## 2027-01-01: Country names on the Empire map run out of room because of the cities' discs

On the Empire map (#4798) at 1000x600 most countries had no name, and in God view none did. Units were not the reason. A city's disc keeps
its size in px while the land shrinks, so the discs alone left no row of hexes wide enough for a name.

What gave the names room again, in `planOf` (`app/src/map/empireMap.ts`):

- The real width of each capital of the typeface. The average used before was too wide for INDIA and too narrow for MONGOLS.
- A disc is tested as a circle. Its square took the corners too.
- A small city's name makes way for its country's. Capitals and your own cities keep theirs.
- At the very last a small name may lie partly over open country or sea, never over a rival's land.

To keep it as fast as before, test the smallest size first: where that has no room, no larger one has. Measure the old and the new plan
in turns in one process. Two runs one after the other differed by more than the change did, because other agents load the computer.

Check a name's tops and feet against the border as well as its middle: letters are taller than the gap between two zigzags of hexes.
