# 2026-12-23: every screen reads growth from `plannedGrowth`

The city panel worked out growth on its own, and the map banner read only the engine's forecast. So a Royal Tomb order, a Raze or a
build given this turn could show one growth number on the panel, another in the Cities overview and a third on the map.

- `plannedGrowth` (`app/src/citiesOverview.ts`) is the one forecast after this turn's orders. The panel, the overview, the phone's
  tray and city page, and the map banner (`cityPlansFor`) all read it. Add a new order that changes growth there, nowhere else.
- The engine's forecasts describe the tomb work as it stands, not as ordered. `cityAfterTombOrder` (`app/src/tombForecast.ts`) restates
  the whole city, build options included, for a Build or Pause ordered now. Correcting only the growth number left the Grow card, the
  phone's Food slip and a paused Settler wrong. Its test compares every yield, build time and growth number with the engine's, with the work on and off.
- The banner gets a planned city (`cityPlansFor`) only where orders change it. While a turn plays, the drawn view is older than the
  latest one, so a plan for every city would jump ahead of the picture.
