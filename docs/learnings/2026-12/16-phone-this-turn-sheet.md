# The phone's This turn sheet: rows, not prose

Date: 2026-12-16. Issue 2040.

- The decision labels in `turnFlow.ts` are desktop sentences ("Bern can't start its Castle: choose another build"). The phone builds its rows from the decision's data instead (`mobile/sheets/turnRows.ts::decisionRows`), and splits a label only where the data has no field for the reason (a queued build that cannot start).
- Report lines from `format.ts` can run to five sentences ("Short of Niter: ..."). The phone row keeps the first sentence and opens the rest under it (`turnRows.ts::short`); lines with coloured health changes or a player-given name stay whole, since their marks index into the full text.
- The report's emblem names include reward emblems (`emblem-growth`) and era numerals that the plain `Icon` cannot draw: it rendered an empty ring. `Glyph` moved from `ui/ringMedallion.tsx` to `ui/glyph.tsx` so the phone layer may import it (`mobile/boundary.test.ts`, `SHARED_UI`).
- The advisor pauses while `reportOpen` is set, and other code opens the report by setting it (a notice's details, `toggleLastTurnReport`). The sheet's report view therefore reads and writes `reportOpen` rather than keeping its own tab state, and the shell opens the sheet whenever it turns true.
