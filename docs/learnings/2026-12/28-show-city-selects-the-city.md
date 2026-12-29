# 2026-12-28: A button that shows a city must also select it

A player pressed Show city on a mission under way and spent about 20 turns building in another city (#4029). The button
only moved the camera. A city panel that was already open stayed open beside the new view, so its builds went to the
other city, and nothing on the map marked the one she was sent to.

`showMissionCity` now selects the city, so its own panel opens with the mission named at the top, and passes `shimmer` to
`jumpTo`. The map then picks the city out once, in gold (`map/cityShimmer.ts`), or with a still ring when motion is off.
A camera jump alone is not enough whenever the player is meant to act on what it shows.
