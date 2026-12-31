## 2026-12-31: A steadier caliver, and dropped spears that fall beside the hand (#4610)

- **A turn that is too fast can be fixed by pacing alone.** The Arquebusier's caliver turned by up to 28 degrees in a film frame (two rows) going up and 27 coming back. `Arquebusier.PACE` in `units/muskets.py` now says which moment of the old plan he is at. He goes through the same poses at a more even pace, at most 20.1 degrees a frame, so no new pose had to be checked for a gun through his body. The rows from 28 to 78 percent, with the aim and the shot, are as they were.
- **How far a dropped weapon is from the hand:** measure from the middle of the hand to the nearest point between the weapon's butt and tip, in every row of the fall (`shafts.butt_and_tip`; `test_throwers.py` measures the same way). The distance to the place he used to hold says something else, because a hand can lie beside the shaft and far from that place.

  | Largest gap, in map units | Before #4500 | After #4500 | Now |
  | --- | ---: | ---: | ---: |
  | Tagmatic Soldier | 9.4 | 11.9 | 8.1 |
  | Gaesatae | 8.5 | 14.3 | 7.5 |

- **Why the gap was wide:** the spear went along a line of its own while the hand fell away from it. Now it falls beside the hand (`nearer` in `rests/throwers.py`). The wide swing aside had also kept the shaft off the edge of the stone; with less of it, the shaft has to be lifted while it is over the stone.
- **`GROUNDED` in `test_throwers.py` is about the spear, not the feet:** it names the men whose spear stands on the stone at ease and is lifted at least half a unit clear of it to march. Every man's feet are checked in another test. The Barbarian Spearman's spear clears the stone by 0.34 on the march, so he is not in it.
