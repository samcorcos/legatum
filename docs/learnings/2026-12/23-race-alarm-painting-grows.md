# A phone race alarm was half empty

Date: 2026-12-23
Issue: #2806.

- **Fault:** the alarm plate's painting has a short fixed height so that a war's facts fit a 320 px phone. A race alarm has
  two or three rows, so on a taller phone the lower half of the page was blank.
- **Fix:** on race alarms the body is a column and the painting grows into the room that is left, up to 56% of the screen
  height. It never goes below the old short height, so the rows still fit a 320 px phone. An unmet empire has no
  painting; its "?" disc takes that place (2026-12-24): the same space grows, with a disc of up to 96 px in the middle
  of the room above the headline.
- **Counts:** `keepTurns` (report lines, the advisor, the end-turn list and the seat bar) keeps "8 of 10" on one line, as `keepWhole` does in headlines. A
  Playwright `hasText` regex sees the no-break space, so write `6\sof\s10`; a plain string is matched either way.
- **Tall phones:** the 56% cap still leaves about a quarter of a 430x932 screen blank. The painting is 512 px wide, so a
  larger crop would look soft.
