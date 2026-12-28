# A clearer German border still leaves two grey interiors (2026-12-28, #3616)

On the 3D map, changing Germany’s grey from `#727272` to `#656565` moved the average colour
inside two grass tiles by about two steps per RGB channel out of 255. The other two steels
changed only one or two channels by that much or less. All three made the solid line easier
to distinguish from the grey of an empire the player has yet to meet.

We swapped ownership on the same tiles in the running web game, keeping the light, camera
and terrain fixed. A blinded AI reviewer saw a labelled open tile beside eight shuffled
interiors. It picked out open land in 159 of 160 3D rows across terrain, fog, zoom, window
size and simulated colour vision. It guessed which grey meant an unmet empire and missed
every time. The reviewer tended to pick the darkest grey. These are repeated judgements
on the same ground, not a measure of how often players make mistakes.

With the border hidden, the reviewer called each visible grass tile German this many times
out of 16 (two sizes, two zooms, ordinary vision and three simulations).

| German border | First site | Second site |
| --- | ---: | ---: |
| Current `#727272` | 14 | 13 |
| `#656565` | 7 | 6 |
| `#6c727f` | 12 | 14 |
| `#647077` | 14 | 15 |

No steel improved both sites. Keep the current grey. If we revisit this, test how the map
shows land held by an unmet empire. Show the interiors before the full map, where the dashed
line gives the answer away.
