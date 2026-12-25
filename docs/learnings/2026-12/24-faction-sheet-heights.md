# A faction sheet can't start every section at one height

2026-12-24, issue 2462. Measured on all 13 sheets; adds the totals to `22-hints-and-short-windows.md`.

- Starting the traits, the unique pieces and the goal at one height on every sheet needs 605 px of 555 at 1000x600 and
  874 of 845 at 1440x900. The tallest sections come from different peoples (Mongols, Inca, Aztecs, Rome).
- `layout.spec.ts` therefore checks one height for the name and the traits, and equal gaps between the sections below.
