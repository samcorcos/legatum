## 2026-12-31: a price change breaks browser tests that pull request CI doesn't run

- **What happened (#4773):** #4731 changed material costs and what deposits pay. Eleven tests in four specs (`production-picker`, `research-finished`, `resources`, `tour/turn-one`) failed on master afterwards. #4645 did the same to two in `tour/advisor-tips`, by hiding what the player can't know about empires they have not met.
- **Why nobody saw it:** on a pull request, `e2e-smoke` runs four of the `app/e2e` specs, and none of these. The nightly runs the full suite, but that morning's run started before either change merged.
- **What to do:** a pull request that changes a price or a yield runs every spec that names a material: `grep -lE "Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips|stock" -r app/e2e --include=*.spec.ts`.
- **Writing the test:** read a price from the rules (`buildingIndustryCosts`, `RULES.industry`) instead of repeating it, so the next change doesn't break the test.
