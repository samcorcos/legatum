# A phone race alarm was half empty

Date: 2026-12-23
Issue: #2806.

- **Fault:** the alarm plate's painting has a short fixed height so that a war's facts fit a 320 px phone. A race alarm has
  two or three rows, so on a taller phone the lower half of the page was blank.
- **Fix:** on race alarms the body is a column and the painting grows into the room that is left, up to 56% of the screen
  height. It never goes below the old short height, so the rows still fit a 320 px phone. An unmet empire has no
  painting, so nothing grows there and its page keeps its empty half.
- **Counts:** `keepTurns` (report lines, web and phone) keeps "8 of 10" on one line, as `keepWhole` does in headlines. A
  Playwright `hasText` regex sees the no-break space, so write `6\sof\s10`; a plain string is matched either way.
