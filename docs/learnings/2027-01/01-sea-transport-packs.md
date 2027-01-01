# Adding a 3D transport (#4729)

The pose's home tile, not the unit's destination, selects the water model. Two rows can share an id during boarding. Keep the land row and its gear separate from the water row. The sea pack uses a 20-unit base radius, a rest angle of −0.8 radians, scale 1.25 and draft 1.3. Changing the angle would turn the boat during a handover even if the pose did not change.

The cutter holds its stone on bone zero and its hull on bone one. Reusing just those two tracks leaves the oar stroke behind. The swell, hit reaction and sinking are applied by the renderer. The new models reuse the cutter's helmsman and bind him to the hull. Rebuild them with `python3 tools/art/tabletop/units/transports.py` after changing the cutter's crew, paint or poses. Add `--check` to compare a fresh build with the checked-in bytes.

A board picture cannot check badge clearance. The page paints the badge after the board draws. Check a crossing in the browser as well as the model from several directions.
