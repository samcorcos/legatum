## 2027-01-01: a building's details show only what the building changes (#5015)

- **Problem:** the details that open from a building's ⓘ listed every source of each yield that changes, the yields that stay
  the same, and general notes. At 1000x600 more than half of the building cards measured were taller than the window allows,
  and the link to the building's history was often out of view.
- **Decision:** the table "After completion" has a row for each yield that changes ("Science 5 → 9"), with only the sources
  that change it beneath ("Library +3", "Printing Press +1"). A source the building ends is
  listed too. They add up to the change, which is the engine's number
  (`01-build-rows-show-real-gains.md`). Every one of those numbers stays.
- **Left out, and where it is:**
  - Yields that stay the same, and sources the building doesn't touch: select a yield at the top of the city panel.
  - Which tile the city claims next: the same yield details, and the Guide.
  - "Build time if started now, at current yields": it was the same sentence on every card. The Guide says it once.
  - Food left over after feeding the population: shown only when the building changes Food.
  - "before Food is shared" in the table's note: the first line already says it beside the Food.
- **How we know the sources are right:** `app/src/ui/buildRows.wasm.test.tsx` opens every building row for every people, and
  in small Indian cities with and without a project running, and checks that the sources add up to the engine's change.
