# Raze an occupied city

Only in Limited Wars (Beta), an army can raze a city it occupies, one population a turn from the turn after capture (#4196). Destroying it counts as a conquest and gives no land. Peace or losing the city stops the raze. A campaign for a city that is destroyed ends, as does your own campaign to defend a city you raze.

`Event::CityRazed` gains `occupied` and `ConquestView` gains `fades`, both omitted when empty. The save shape does not change. A game without the beta plays as before.
