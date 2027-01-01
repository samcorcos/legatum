# Zooming out turns the 3D map into the Empire map, as one map that changes shape (2027-01-01)

Step 3 of #4798. It carries out [zoom out to run the empire](../2026-12/31-zoom-out-to-the-empire-view.md).

**Decided by the maintainer:** the motion between the two views. He asked for it on 2026-12-31: "we just need to figure out how to make a smooth transition between the views. it needs to feel smooth and high quality, not jarring". He saw the film of it on 2027-01-01 and agreed it: "Looks great!"

- **The zoom drives all of it.** How far the player has zoomed gives one number from 0 to 1, and every part of the change follows that number. It can stop or turn back at any point, and it looks the same both ways.
- **The order:** the camera rises to look straight down. Trees, houses and works sink, and units turn into their flags. The land becomes paper with country colours. Country names appear, and the side panel comes last.
- **Let go part way, and it goes on to the nearer end.** One notch of a mouse wheel goes all the way.
- **It fits the window.** The Empire map is complete where the known land fits beside the panel, and the change begins 1.6 times closer in.

**Also agreed on 2027-01-01, one look for the far map and the plain 2D map** (`app/src/map/mapLook.json`):

- A city is a disc in its owner's colour, with a ring for its Walls. Its population is on its disc. The 2D map shows it on the city's sign close in, and on its disc far out.
- Your own land has a thicker border than the others.
- Units of one empire that stand close together when zoomed far out share one symbol with their number.

**Chosen by the agent, open to his correction:**

- **A city out of sight shows a city symbol, not a number.** On the 2D map that is a city symbol close in, and its people's emblem far out. Nowhere else does the game give the population of a city you can't see.
- **Soldiers are counted apart from Settlers and other civilians, and a garrison apart from the units round its city.** Your selected unit, units on the move or in a fight, and units you could attack always stand by themselves.
- **Nothing covers a city's population.** Far out on the 2D map, the mark of a city under attack stands on the red ring round the disc, clear of the number and the name.
- **Turning the map or changing the size of the window never starts the change**, though the land then fits at another zoom. The change begins from where the player is.
- **Pressing the other button during the change** slows the map down and turns it back, without a stop.
- **The bar and legend of a lens that is on stay on the Empire map**, because its colours do. The small map, where that bar usually sits, is hidden there. With the Default lens there is no bar.
- **It stays behind a switch** (`?empirezoom=1`), off for everyone else, until the Empire view has its controls. The 2D map has no such switch, so its part of the look is on now.
