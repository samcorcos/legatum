## 2026-12-31: A click off the map queued a move (#4442)

- A right-click beside the board gave the selected unit a move to a hex off the map. The 3D map returns `NOWHERE` (-9999, -9999) there, and the flat map returns a hex past its edge. Left-clicks and touch checked the hex; right-clicks and path drags did not.
- `unitOrderedTo` in `app/src/commands.ts` now makes that check for every move, route stop and shot, whatever the input. Put a new targeted unit command through it.
- The Last Bridge test in `mapSurface.spec.ts` reached this by clicking where the city had been. Selecting a unit glides the camera, and the 3D map can hold its last picture meanwhile, so `toScreen` gives the same point twice and then jumps. Before clicking a hex in a 3D test, wait until `legatumMap.camera` equals `legatumMap.visibleCamera`.
