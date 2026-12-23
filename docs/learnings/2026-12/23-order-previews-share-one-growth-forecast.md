# 2026-12-23: every screen reads growth from `plannedGrowth`

The city panel worked out growth on its own, and the map banner read only the engine's forecast. So a Royal Tomb order, a Raze or a
build given this turn could show one growth number on the panel, another in the Cities overview and a third on the map.

- `plannedGrowth` (`app/src/citiesOverview.ts`) is the one forecast after this turn's orders. The panel, the overview, the phone's
  tray and city page, and the map banner (`cityGrowthFor`) all read it. Add a new order that changes growth there, nowhere else.
- The engine's yields describe the tomb work as it stands, not as ordered. A Pause ordered now adds back what the "The Royal Tomb:"
  line took (`withoutTomb`); a Build ordered now takes the surplus.
- The banner gets a planned number only for a city whose orders change it. While a turn plays, the drawn view is older than the
  latest one, so a number for every city would jump ahead of the picture.
