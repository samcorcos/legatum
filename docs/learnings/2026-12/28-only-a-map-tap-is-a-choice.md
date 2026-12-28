# A picker that listens to the selection takes every "Show me" as a choice (2026-12-28, #3522)

Choosing a mission's city worked by watching the store's `selection`: any city selected while the list was open began
the mission there. That was safe while only the map could select a city. The command bar (#3671) then added "Show me
Bern" and a city search, which select a city too, so asking a question while choosing would have begun a mission. No
conflict or test showed it: the two changes touch different files. The design reviewer raised it by asking what
happens when both are open.

**Do this:** a tool that takes its answer from the map gets it from the map's own click (`pickerClick`
in `app/src/map/tilePickers.ts`), never from `selection`. A selection made elsewhere closes the tool and opens what was
asked for. The map listens only while the tool is on screen (`live` in `app/src/missions/state.ts`): the first fix
checked a flag that outlived the game, and would have swallowed every map click in the next one. A small store of its
own must clear on `sessionResets`, which grows each time a game starts or loads or an online game is left, and when the seat changes. When merging a feature that can select, open or order things from anywhere, try it with each picker open.
