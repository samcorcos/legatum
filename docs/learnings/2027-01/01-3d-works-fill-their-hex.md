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
