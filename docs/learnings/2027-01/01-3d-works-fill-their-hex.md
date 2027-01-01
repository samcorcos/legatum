## 2027-01-01: A Pasture, a Mine and a Quarry are told apart by their ground, not by their buildings (#5051)

- **Seen:** at zoom 1.25 all three were a small brown or grey thing to one side of the hex, and a unit standing there hid most of it. Making the
  buildings 1.5 times as large helped a little. What made each one clear at once was its ground: a fenced meadow over the whole hex, bare
  brown earth, bare pale rock. Two independent judges then chose the new look in all 13 pairs they were shown.
- **Such ground must be made of the land it lies on.** Painted in one set of colours, it was a green disc in the snow and a grey one in the
  desert. `grazed` and `dug` in `ground.wgsl` now start from the hex's own ground, let that ground back in from the rim, and leave snow
  lying in patches. The rock itself follows (`works::stone`, `works::SNOWY`).
- **No outline may follow the hex or a circle.** Any even edge looks stamped, and ten of them in a late game show it at once.
- **A fence is many copies of one short length.** The lengths stand where roads, water and borders leave room, so one fence fits every hex.
  They share one draw call: a late view with five Pastures needs five more calls than before, and fewer triangles.
- **A turned work reaches further than an upright one.** Swung by 15 degrees, a Quarry that kept clear of every border's line lay 2 units
  over it. Measure with the corners of the model, at the turn it stands at, and with the borders of that hex.
- **A border can turn a work, so whatever follows a work must look again.** The page kept the resource icon where the Mine had stood, because it
  asked for the works' places only after new land or units (`moved` in `mapSurface.ts`). A Mine also bends round the middle now: a circle round all
  of it covered the far side too, and the icon shrank. `Board::work_sides` ends that circle at the middle.
- **Units do not all stand on the same ring:** a soldier's is 10.8 units wide, a horseman's 15.6, a chariot's or a tank's 20.
- **A whole herd can stand on a tank's ring.** The cattle of a Pasture stand 16 to 21 units from its middle. Those that a unit's ring would
  cover are not drawn while it stands there: none for a soldier, a few for a horseman, all for a tank.
