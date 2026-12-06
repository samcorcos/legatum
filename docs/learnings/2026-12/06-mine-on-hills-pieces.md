# Mine on Hills: loose pieces, sized to the towns as drawn

- A mine drawn as one composed scene on its own patch of ground reads as a token, the same as a disc, however well painted. Single pieces standing loose on the hill's relief blend in; the hill does the work.
- Sprites drawn before the territory tint pick up the owner's colour and look pasted on. Drawing them after the tint, like towns, keeps their painted colour.
- Sizing from `worldScale.json`'s door measure (1.5 world units) made the ore house about 1.7x smaller on screen than the houses in an ancient town at the same zoom. Match a new building to the towns as they are drawn (measure a house in a screenshot at the same zoom), not only to the nominal door.
- Generated sheets can paint tall pieces across the even grid line; `mill_assets.py::banded_subjects` splits rows at the sheet's empty bands instead.
