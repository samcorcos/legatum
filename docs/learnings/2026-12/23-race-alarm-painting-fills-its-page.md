# A phone race alarm was half empty

Date: 2026-12-23
Issue: #2806.

- **Fault:** the alarm plate's painting has a short fixed height so that a war's facts fit a 320 px phone. A race alarm has
  two or three rows, so on a taller phone the lower half of the page was blank.
- **Fix:** on race alarms the body is a column and the painting grows into the room that is left, up to 56% of the screen
  height. It starts from the same short height, so a 320 px phone looks as before. An unmet empire has no painting, so
  nothing grows there.
- **Counts:** `keepTurns` (report lines, web and phone) keeps "8 of 10" on one line, as `keepWhole` does in headlines. A
  test that reads such a line's raw text needs the no-break space.
